use crate::auth::{random_id, AuthError, AuthStore, AuthenticatedAccount};
use axum::{
    extract::{Path, State},
    Json,
};
use base64::{engine::general_purpose::STANDARD, Engine};
use rusqlite::{params, OptionalExtension, Row};
use serde::{Deserialize, Serialize};
use std::io::{self, Cursor, Read};

const MAX_FILE: usize = 10 * 1024 * 1024;
const MAX_EXPANDED_OFFICE: u64 = 64 * 1024 * 1024;
const ENCRYPTED_OFFICE: [u8; 8] = [0xd0, 0xcf, 0x11, 0xe0, 0xa1, 0xb1, 0x1a, 0xe1];

fn verify_document(filename: &str, bytes: &[u8]) -> Result<(), AuthError> {
    let name = filename.to_ascii_lowercase();
    if name.ends_with(".pdf") {
        let pdf = lopdf::Document::load_mem(bytes).map_err(|_| AuthError::InvalidImport)?;
        if pdf.is_encrypted() {
            return Err(AuthError::EncryptedImport);
        }
        return if pdf.get_pages().is_empty() {
            Err(AuthError::InvalidImport)
        } else {
            Ok(())
        };
    }
    let main_part = if name.ends_with(".docx") {
        "word/document.xml"
    } else if name.ends_with(".xlsx") {
        "xl/workbook.xml"
    } else {
        return Err(AuthError::InvalidImport);
    };

    if bytes.starts_with(&ENCRYPTED_OFFICE) {
        let marker: Vec<_> = "EncryptedPackage"
            .encode_utf16()
            .flat_map(u16::to_le_bytes)
            .collect();
        if bytes.windows(marker.len()).any(|window| window == marker) {
            return Err(AuthError::EncryptedImport);
        }
    }
    let mut archive =
        zip::ZipArchive::new(Cursor::new(bytes)).map_err(|_| AuthError::InvalidImport)?;
    if archive.len() > 2048
        || archive.index_for_name(main_part).is_none()
        || archive.index_for_name("[Content_Types].xml").is_none()
    {
        return Err(AuthError::InvalidImport);
    }
    let mut expanded = 0;
    for index in 0..archive.len() {
        let entry = archive.by_index(index).map_err(|error| match error {
            zip::result::ZipError::UnsupportedArchive(zip::result::ZipError::PASSWORD_REQUIRED) => {
                AuthError::EncryptedImport
            }
            _ => AuthError::InvalidImport,
        })?;
        if entry.size() > MAX_EXPANDED_OFFICE - expanded {
            return Err(AuthError::InvalidImport);
        }
        expanded += io::copy(
            &mut entry.take(MAX_EXPANDED_OFFICE - expanded + 1),
            &mut io::sink(),
        )
        .map_err(|_| AuthError::InvalidImport)?;
        if expanded > MAX_EXPANDED_OFFICE {
            return Err(AuthError::InvalidImport);
        }
    }
    Ok(())
}

#[derive(Serialize)]
pub(crate) struct ImportJob {
    id: String,
    filename: String,
    mode: String,
    status: String,
}

fn job(row: &Row<'_>) -> rusqlite::Result<ImportJob> {
    Ok(ImportJob {
        id: row.get(0)?,
        filename: row.get(1)?,
        mode: row.get(2)?,
        status: row.get(3)?,
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Upload {
    request_id: String,
    filename: String,
    mode: String,
    data: String,
}

pub(crate) async fn upload(
    State(store): State<AuthStore>,
    account: AuthenticatedAccount,
    Json(input): Json<Upload>,
) -> Result<Json<ImportJob>, AuthError> {
    if !matches!(input.mode.as_str(), "direct" | "agent")
        || !(1..=255).contains(&input.filename.chars().count())
        || input
            .filename
            .chars()
            .any(|c| c.is_control() || matches!(c, '/' | '\\'))
        || input.request_id.len() != 32
        || !input.request_id.bytes().all(|b| b.is_ascii_hexdigit())
    {
        return Err(AuthError::Invalid);
    }
    tokio::task::spawn_blocking(move || {
        let bytes = STANDARD.decode(input.data).map_err(|_| AuthError::Invalid)?;
        if bytes.is_empty() || bytes.len() > MAX_FILE {
            return Err(AuthError::Invalid);
        }
        verify_document(&input.filename, &bytes)?;
        let mut db = store.db.lock().map_err(|_| AuthError::Internal)?;
        let transaction = db.transaction().map_err(|_| AuthError::Internal)?;
        let owner = account.id();
        transaction.execute(
            "INSERT INTO import_jobs (id,owner_id,request_id,filename,mode,status,content,created_at)
             VALUES (?1,?2,?3,?4,?5,'uploaded',?6,unixepoch())
             ON CONFLICT(owner_id,request_id) DO NOTHING",
            params![random_id(16), owner, input.request_id, input.filename, input.mode, bytes],
        ).map_err(|_| AuthError::Internal)?;
        let saved = transaction.query_row(
            "SELECT id,filename,mode,status FROM import_jobs
             WHERE owner_id=?1 AND request_id=?2 AND filename=?3 AND mode=?4 AND content=?5 AND hidden=0",
            params![owner, input.request_id, input.filename, input.mode, bytes],
            job,
        ).optional().map_err(|_| AuthError::Internal)?.ok_or(AuthError::Invalid)?;
        transaction.commit().map_err(|_| AuthError::Internal)?;
        Ok(Json(saved))
    }).await.map_err(|_| AuthError::Internal)?
}

pub(crate) async fn list(
    State(store): State<AuthStore>,
    account: AuthenticatedAccount,
) -> Result<Json<Vec<ImportJob>>, AuthError> {
    tokio::task::spawn_blocking(move || {
        let db = store.db.lock().map_err(|_| AuthError::Internal)?;
        let mut query = db.prepare(
            "SELECT id,filename,mode,status FROM import_jobs WHERE owner_id=?1 AND hidden=0 ORDER BY created_at DESC,id LIMIT 100",
        ).map_err(|_| AuthError::Internal)?;
        let rows = query.query_map([account.id()], job).map_err(|_| AuthError::Internal)?;
        Ok(Json(rows.collect::<rusqlite::Result<Vec<_>>>().map_err(|_| AuthError::Internal)?))
    }).await.map_err(|_| AuthError::Internal)?
}

pub(crate) async fn cancel(
    State(store): State<AuthStore>,
    account: AuthenticatedAccount,
    Path(id): Path<String>,
) -> Result<Json<ImportJob>, AuthError> {
    transition(store, account, id, "canceled").await
}

pub(crate) async fn retry(
    State(store): State<AuthStore>,
    account: AuthenticatedAccount,
    Path(id): Path<String>,
) -> Result<Json<ImportJob>, AuthError> {
    transition(store, account, id, "uploaded").await
}

pub(crate) async fn hide(
    State(store): State<AuthStore>,
    account: AuthenticatedAccount,
    Path(id): Path<String>,
) -> Result<axum::http::StatusCode, AuthError> {
    tokio::task::spawn_blocking(move || {
        let db = store.db.lock().map_err(|_| AuthError::Internal)?;
        let count = db
            .execute(
                "UPDATE import_jobs SET hidden=1 WHERE id=?1 AND owner_id=?2",
                params![id, account.id()],
            )
            .map_err(|_| AuthError::Internal)?;
        if count == 0 {
            Err(AuthError::NotFound)
        } else {
            Ok(axum::http::StatusCode::NO_CONTENT)
        }
    })
    .await
    .map_err(|_| AuthError::Internal)?
}

async fn transition(
    store: AuthStore,
    account: AuthenticatedAccount,
    id: String,
    status: &'static str,
) -> Result<Json<ImportJob>, AuthError> {
    tokio::task::spawn_blocking(move || {
        let db = store.db.lock().map_err(|_| AuthError::Internal)?;
        db.query_row(
            "UPDATE import_jobs SET status=?3 WHERE id=?1 AND owner_id=?2 AND hidden=0
             RETURNING id,filename,mode,status",
            params![id, account.id(), status],
            job,
        )
        .optional()
        .map_err(|_| AuthError::Internal)?
        .map(Json)
        .ok_or(AuthError::NotFound)
    })
    .await
    .map_err(|_| AuthError::Internal)?
}
