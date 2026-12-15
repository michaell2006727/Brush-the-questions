use crate::auth::{AuthError, AuthStore, AuthenticatedAccount};
use axum::{
    extract::{Path, State},
    Json,
};
use rusqlite::params;
use serde::Deserialize;
use serde_json::{json, Value};
fn valid(id: &str) -> bool {
    id.len() == 32 && id.bytes().all(|b| b.is_ascii_hexdigit())
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Favorite {
    favorite: bool,
}
pub(crate) async fn list(
    State(store): State<AuthStore>,
    account: AuthenticatedAccount,
    Path(bank): Path<String>,
) -> Result<Json<Value>, AuthError> {
    if !valid(&bank) {
        return Err(AuthError::Invalid);
    }
    let owner = account.id().to_owned();
    tokio::task::spawn_blocking(move || {
        let db=store.db.lock().map_err(|_|AuthError::Internal)?;
        let exists:bool=db.query_row("SELECT EXISTS(SELECT 1 FROM banks WHERE id=?1 AND owner_id=?2 AND deleted_at IS NULL)",params![bank,owner],|r|r.get(0)).map_err(|_|AuthError::Internal)?;
        if !exists {return Err(AuthError::NotFound)}
        let mut statement=db.prepare("SELECT question_id FROM question_favorites WHERE owner_id=?1 AND bank_id=?2 ORDER BY question_id").map_err(|_|AuthError::Internal)?;
        let rows=statement.query_map(params![owner,bank],|r|r.get::<_,String>(0)).map_err(|_|AuthError::Internal)?;
        let ids=rows.collect::<Result<Vec<_>,_>>().map_err(|_|AuthError::Internal)?;
        Ok(Json(json!({"items":ids})))
    }).await.map_err(|_|AuthError::Internal)?
}
pub(crate) async fn set(
    State(store): State<AuthStore>,
    account: AuthenticatedAccount,
    Path((bank, question)): Path<(String, String)>,
    Json(input): Json<Favorite>,
) -> Result<Json<Value>, AuthError> {
    if !valid(&bank) || !valid(&question) {
        return Err(AuthError::Invalid);
    }
    let owner = account.id().to_owned();
    tokio::task::spawn_blocking(move || {
        let mut db=store.db.lock().map_err(|_|AuthError::Internal)?;
        let tx=db.transaction().map_err(|_|AuthError::Internal)?;
        let exists:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM bank_question_revisions WHERE bank_id=?1 AND owner_id=?2 AND question_id=?3 AND EXISTS(SELECT 1 FROM banks WHERE banks.id=bank_question_revisions.bank_id AND banks.owner_id=bank_question_revisions.owner_id AND banks.deleted_at IS NULL))",params![bank,owner,question],|r|r.get(0)).map_err(|_|AuthError::Internal)?;
        if !exists {return Err(AuthError::NotFound)}
        if input.favorite {tx.execute("INSERT OR IGNORE INTO question_favorites(owner_id,bank_id,question_id) VALUES(?1,?2,?3)",params![owner,bank,question])}
        else {tx.execute("DELETE FROM question_favorites WHERE owner_id=?1 AND bank_id=?2 AND question_id=?3",params![owner,bank,question])}.map_err(|_|AuthError::Internal)?;
        tx.commit().map_err(|_|AuthError::Internal)?;
        Ok(Json(json!({"favorite":input.favorite})))
    }).await.map_err(|_|AuthError::Internal)?
}
