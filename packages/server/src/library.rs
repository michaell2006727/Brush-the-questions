use crate::auth::{random_id, AuthError, AuthStore, AuthenticatedAccount};
use axum::{
    body::Bytes,
    extract::{Path, State},
    http::{header, StatusCode},
    response::IntoResponse,
    Json,
};
use rusqlite::{params, OptionalExtension, Row};
use serde::{Deserialize, Serialize};

#[derive(Serialize)]
pub(crate) struct Bank {
    id: String,
    title: String,
    created_at: i64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct NewBank {
    title: String,
}

fn bank(row: &Row<'_>) -> rusqlite::Result<Bank> {
    Ok(Bank {
        id: row.get(0)?,
        title: row.get(1)?,
        created_at: row.get(2)?,
    })
}

pub(crate) async fn save_original(
    State(store): State<AuthStore>,
    account: AuthenticatedAccount,
    Path(bank_id): Path<String>,
    content: Bytes,
) -> Result<impl IntoResponse, AuthError> {
    if content.is_empty() {
        return Err(AuthError::Invalid);
    }
    tokio::task::spawn_blocking(move || {
        let db = store.db.lock().map_err(|_| AuthError::Internal)?;
        let id = random_id(16);
        let count = db
            .execute(
                "INSERT INTO bank_attachments (id,bank_id,owner_id,kind,media_type,content)
             SELECT ?1,id,owner_id,'original','application/octet-stream',?2
             FROM banks WHERE id=?3 AND owner_id=?4 AND deleted_at IS NULL",
                params![id, content.as_ref(), bank_id, account.id()],
            )
            .map_err(|_| AuthError::Internal)?;
        if count == 0 {
            return Err(AuthError::NotFound);
        }
        Ok((StatusCode::CREATED, Json(serde_json::json!({"id": id}))))
    })
    .await
    .map_err(|_| AuthError::Internal)?
}

pub(crate) async fn download(
    State(store): State<AuthStore>,
    account: AuthenticatedAccount,
    Path((bank_id, id)): Path<(String, String)>,
) -> Result<impl IntoResponse, AuthError> {
    tokio::task::spawn_blocking(move || {
        let db = store.db.lock().map_err(|_| AuthError::Internal)?;
        let content: Vec<u8> = db
            .query_row(
                "SELECT content FROM bank_attachments WHERE owner_id=?1 AND bank_id=?2 AND id=?3",
                params![account.id(), bank_id, id],
                |row| row.get(0),
            )
            .optional()
            .map_err(|_| AuthError::Internal)?
            .ok_or(AuthError::NotFound)?;
        Ok((
            [
                (header::CONTENT_TYPE, "application/octet-stream"),
                (header::CONTENT_DISPOSITION, "attachment"),
            ],
            content,
        ))
    })
    .await
    .map_err(|_| AuthError::Internal)?
}

pub(crate) async fn list(
    State(store): State<AuthStore>,
    account: AuthenticatedAccount,
) -> Result<Json<Vec<Bank>>, AuthError> {
    tokio::task::spawn_blocking(move || {
        let db = store.db.lock().map_err(|_| AuthError::Internal)?;
        let mut statement = db.prepare(
            "SELECT id,title,created_at FROM banks WHERE owner_id=?1 AND deleted_at IS NULL ORDER BY created_at DESC,id",
        ).map_err(|_| AuthError::Internal)?;
        let rows = statement
            .query_map([account.id()], bank)
            .map_err(|_| AuthError::Internal)?;
        Ok(Json(
            rows.collect::<rusqlite::Result<Vec<_>>>()
                .map_err(|_| AuthError::Internal)?,
        ))
    })
    .await
    .map_err(|_| AuthError::Internal)?
}

pub(crate) async fn create(
    State(store): State<AuthStore>,
    account: AuthenticatedAccount,
    Json(input): Json<NewBank>,
) -> Result<(StatusCode, Json<Bank>), AuthError> {
    let title = input.title.trim().to_owned();
    if !(1..=100).contains(&title.chars().count()) || title.chars().any(char::is_control) {
        return Err(AuthError::Invalid);
    }
    tokio::task::spawn_blocking(move || {
        let db = store.db.lock().map_err(|_| AuthError::Internal)?;
        let saved = db
            .query_row(
                "INSERT INTO banks (id,owner_id,title,created_at) VALUES (?1,?2,?3,unixepoch())
             RETURNING id,title,created_at",
                params![random_id(16), account.id(), title],
                bank,
            )
            .map_err(|_| AuthError::Internal)?;
        Ok((StatusCode::CREATED, Json(saved)))
    })
    .await
    .map_err(|_| AuthError::Internal)?
}

pub(crate) async fn detail(
    State(store): State<AuthStore>,
    account: AuthenticatedAccount,
    Path(id): Path<String>,
) -> Result<Json<Bank>, AuthError> {
    tokio::task::spawn_blocking(move || {
        let db = store.db.lock().map_err(|_| AuthError::Internal)?;
        db.query_row(
            "SELECT id,title,created_at FROM banks WHERE owner_id=?1 AND id=?2 AND deleted_at IS NULL",
            params![account.id(), id],
            bank,
        )
        .optional()
        .map_err(|_| AuthError::Internal)?
        .map(Json)
        .ok_or(AuthError::NotFound)
    })
    .await
    .map_err(|_| AuthError::Internal)?
}

/// Read impact from authoritative data before asking for confirmation.
pub(crate) async fn deletion_impact(
    State(store): State<AuthStore>,
    account: AuthenticatedAccount,
    Path(id): Path<String>,
) -> Result<Json<serde_json::Value>, AuthError> {
    let owner = account.id().to_owned();
    tokio::task::spawn_blocking(move || {
        let db=store.db.lock().map_err(|_|AuthError::Internal)?;
        let title:Option<String>=db.query_row("SELECT title FROM banks WHERE id=?1 AND owner_id=?2 AND deleted_at IS NULL",params![id,owner],|r|r.get(0)).optional().map_err(|_|AuthError::Internal)?;
        let title=title.ok_or(AuthError::NotFound)?;
        let questions:i64=db.query_row("SELECT count(DISTINCT question_id) FROM bank_question_revisions WHERE bank_id=?1 AND owner_id=?2",params![id,owner],|r|r.get(0)).map_err(|_|AuthError::Internal)?;
        let favorites:i64=db.query_row("SELECT count(*) FROM question_favorites WHERE bank_id=?1 AND owner_id=?2",params![id,owner],|r|r.get(0)).map_err(|_|AuthError::Internal)?;
        let sessions:i64=db.query_row("SELECT count(*) FROM practice_sessions WHERE bank_id=?1 AND owner_id=?2",params![id,owner],|r|r.get(0)).map_err(|_|AuthError::Internal)?;
        Ok(Json(serde_json::json!({"title":title,"questions":questions,"favorites":favorites,"sessions":sessions})))
    }).await.map_err(|_|AuthError::Internal)?
}

pub(crate) async fn delete_bank(
    State(store): State<AuthStore>,
    account: AuthenticatedAccount,
    Path(id): Path<String>,
) -> Result<StatusCode, AuthError> {
    let owner = account.id().to_owned();
    tokio::task::spawn_blocking(move || {
        let db=store.db.lock().map_err(|_|AuthError::Internal)?;
        let changed=db.execute("UPDATE banks SET deleted_at=coalesce(deleted_at,unixepoch()) WHERE id=?1 AND owner_id=?2",params![id,owner]).map_err(|_|AuthError::Internal)?;
        if changed==0 {Err(AuthError::NotFound)} else {Ok(StatusCode::NO_CONTENT)}
    }).await.map_err(|_|AuthError::Internal)?
}
