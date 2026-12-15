//! Single bounded subprocess worker. No document parsing holds the SQLite mutex.
use crate::auth::{random_id, AuthError, AuthStore, AuthenticatedAccount};
use axum::{
    extract::{Path, Query, State},
    Json,
};
use base64::{engine::general_purpose::STANDARD, Engine};
use rusqlite::{params, OptionalExtension};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{
    path::PathBuf,
    process::{Command, Stdio},
    time::{Duration, Instant},
};

#[cfg(target_os = "macos")]
fn macos_memory_exceeded(pid: u32) -> Result<bool, ()> {
    // The worker starts its own process group, including converter children.
    let result = Command::new("/bin/ps")
        .args(["-o", "rss=", "-g", &pid.to_string()])
        .output()
        .map_err(|_| ())?;
    let rss = std::str::from_utf8(&result.stdout).map_err(|_| ())?;
    if !result.status.success() && !rss.trim().is_empty() {
        return Err(());
    }
    memory_rows_exceeded(rss)
}

#[cfg(target_os = "macos")]
fn memory_rows_exceeded(rss: &str) -> Result<bool, ()> {
    let mut total = 0_u64;
    for row in rss.split_whitespace() {
        total = total
            .checked_add(row.parse::<u64>().map_err(|_| ())?)
            .ok_or(())?;
    }
    Ok(total > 1536 * 1024)
}

#[cfg(all(test, target_os = "macos"))]
mod memory_checks {
    use super::*;
    #[test]
    fn counts_converter_children_and_rejects_invalid_memory_data() {
        assert!(!memory_rows_exceeded("1024\n 2048").unwrap());
        assert!(!memory_rows_exceeded("1572864").unwrap());
        assert!(memory_rows_exceeded("1572864\n1").unwrap());
        assert!(memory_rows_exceeded("invalid").is_err());
        assert!(!macos_memory_exceeded(std::process::id()).unwrap());
    }
}

pub fn start(store: AuthStore) {
    // One service process per database; the executable is configured by the operator.
    if std::env::var_os("BRUSH_DOCUMENT_PYTHON").is_none() {
        return;
    }
    std::thread::spawn(move || {
        let lock_path = std::env::var_os("BRUSH_DOCUMENT_LOCK")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("build/document-worker.lock"));
        if let Some(parent) = lock_path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let Ok(lock) = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(lock_path)
        else {
            eprintln!("Document worker lock unavailable");
            return;
        };
        if lock.try_lock().is_err() {
            eprintln!("Another document worker is active");
            return;
        }
        if let Ok(db) = store.db.lock() {
            let _ = db.execute("UPDATE import_processing SET state='queued',generation=generation+1 WHERE state='processing'", []);
        }
        loop {
            if process_next(&store).is_err() {
                eprintln!("Document worker operation failed");
            }
            std::thread::sleep(Duration::from_millis(500));
        }
    });
}

fn kill_tree(child: &mut std::process::Child) {
    #[cfg(windows)]
    {
        let _ = Command::new("taskkill")
            .args(["/PID", &child.id().to_string(), "/T", "/F"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
    #[cfg(unix)]
    {
        let _ = Command::new("kill")
            .args(["-KILL", "--", &format!("-{}", child.id())])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
    let _ = child.kill();
    let _ = child.wait();
}

pub fn process_next(store: &AuthStore) -> Result<bool, AuthError> {
    let candidate = {
        let mut db = store.db.lock().map_err(|_| AuthError::Internal)?;
        let tx = db.transaction().map_err(|_| AuthError::Internal)?;
        let candidate: Option<(String,String,String,Vec<u8>,i64,String)> = tx.query_row(
            "SELECT j.id,j.owner_id,j.filename,j.content,p.generation,p.mapping FROM import_jobs j JOIN import_processing p ON p.job_id=j.id WHERE p.state='queued' AND j.mode='direct' ORDER BY j.created_at,j.id LIMIT 1", [],
            |r| Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?,r.get(5)?))).optional().map_err(|_| AuthError::Internal)?;
        if let Some((id, _, _, _, _, _)) = &candidate {
            tx.execute(
                "UPDATE import_processing SET state='processing',error='' WHERE job_id=?1",
                [id],
            )
            .map_err(|_| AuthError::Internal)?;
        }
        tx.commit().map_err(|_| AuthError::Internal)?;
        candidate
    };
    let Some((id, owner, filename, bytes, generation, mapping)) = candidate else {
        return Ok(false);
    };
    let result = run(store, &id, generation, &filename, &bytes, &mapping);
    match result {
        Ok(Some(result)) => {
            if finish(store, &id, &owner, &filename, &bytes, generation, result).is_err() {
                let db = store.db.lock().map_err(|_| AuthError::Internal)?;
                db.execute("UPDATE import_processing SET state='failed',error='结果保存失败，请重试。' WHERE job_id=?1 AND generation=?2 AND state='processing'",params![id,generation]).map_err(|_|AuthError::Internal)?;
            }
        }
        Ok(None) => {}
        Err(()) => {
            let db = store.db.lock().map_err(|_| AuthError::Internal)?;
            db.execute("UPDATE import_processing SET state='failed',error='文档处理超时或服务不可用，请重试。' WHERE job_id=?1 AND generation=?2 AND state='processing'",params![id,generation]).map_err(|_| AuthError::Internal)?;
        }
    }
    Ok(true)
}

fn run(
    store: &AuthStore,
    id: &str,
    generation: i64,
    filename: &str,
    bytes: &[u8],
    mapping: &str,
) -> Result<Option<Value>, ()> {
    let root = std::env::var_os("BRUSH_DOCUMENT_TMP")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("build/document-tmp"));
    std::fs::create_dir_all(&root).map_err(|_| ())?;
    let work = tempfile::Builder::new()
        .prefix("task-")
        .tempdir_in(root)
        .map_err(|_| ())?;
    let extension = format!(
        ".{}",
        filename.rsplit('.').next().ok_or(())?.to_ascii_lowercase()
    );
    std::fs::write(work.path().join(format!("input{extension}")), bytes).map_err(|_| ())?;
    let map: Value = serde_json::from_str(mapping).map_err(|_| ())?;
    let request = json!({"extension": extension, "mapping": if map.as_object().is_some_and(|m| !m.is_empty()) { map } else { Value::Null }});
    std::fs::write(
        work.path().join("request.json"),
        serde_json::to_vec(&request).map_err(|_| ())?,
    )
    .map_err(|_| ())?;
    let python = std::env::var_os("BRUSH_DOCUMENT_PYTHON").ok_or(())?;
    let script = std::env::var_os("BRUSH_DOCUMENT_SCRIPT")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("packages/document-worker/worker.py"));
    let mut command = Command::new(python);
    command
        .arg(script)
        .arg(work.path().canonicalize().map_err(|_| ())?)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    let mut child = command.spawn().map_err(|_| ())?;
    let started = Instant::now();
    loop {
        let active:bool = store.db.lock().map_err(|_| ())?.query_row("SELECT state='processing' AND generation=?2 FROM import_processing WHERE job_id=?1",params![id,generation],|r|r.get(0)).map_err(|_| ())?;
        if !active {
            kill_tree(&mut child);
            return Ok(None);
        }
        if started.elapsed() > Duration::from_secs(300) {
            kill_tree(&mut child);
            return Err(());
        }
        if let Some(status) = child.try_wait().map_err(|_| ())? {
            if !status.success() {
                return Err(());
            }
            break;
        }
        #[cfg(target_os = "macos")]
        if macos_memory_exceeded(child.id()).unwrap_or(true) {
            kill_tree(&mut child);
            return Err(());
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    let path = work.path().join("result.json");
    if std::fs::metadata(&path).map_err(|_| ())?.len() > 96 * 1024 * 1024 {
        return Err(());
    }
    Ok(Some(
        serde_json::from_slice(&std::fs::read(path).map_err(|_| ())?).map_err(|_| ())?,
    ))
}

fn finish(
    store: &AuthStore,
    id: &str,
    owner: &str,
    filename: &str,
    bytes: &[u8],
    generation: i64,
    result: Value,
) -> Result<(), AuthError> {
    let mut db = store.db.lock().map_err(|_| AuthError::Internal)?;
    let tx = db.transaction().map_err(|_| AuthError::Internal)?;
    let active: bool = tx
        .query_row(
            "SELECT state='processing' AND generation=?2 FROM import_processing WHERE job_id=?1",
            params![id, generation],
            |r| r.get(0),
        )
        .map_err(|_| AuthError::Internal)?;
    if !active {
        return Ok(());
    }
    let result_json = result.to_string();
    let error = result["error"].as_str().unwrap_or("文档读取失败。");
    if result["ok"] != true {
        tx.execute(
            "UPDATE import_processing SET state='failed',error=?2 WHERE job_id=?1",
            params![id, error],
        )
        .map_err(|_| AuthError::Internal)?;
    } else if result["mapping_preview"]
        .as_array()
        .is_some_and(|a| !a.is_empty())
    {
        tx.execute(
            "UPDATE import_processing SET state='mapping',result=?2 WHERE job_id=?1",
            params![id, result_json],
        )
        .map_err(|_| AuthError::Internal)?;
    } else {
        let questions = result["questions"].as_array().ok_or(AuthError::Internal)?;
        if questions.is_empty() || questions.len() > 2000 {
            return Err(AuthError::Internal);
        }
        let bank = random_id(16);
        let source = random_id(16);
        let title = filename
            .rsplit_once('.')
            .map_or(filename, |(s, _)| s)
            .chars()
            .take(100)
            .collect::<String>();
        tx.execute(
            "INSERT INTO banks(id,owner_id,title,created_at) VALUES(?1,?2,?3,unixepoch())",
            params![bank, owner, title],
        )
        .map_err(|_| AuthError::Internal)?;
        tx.execute("INSERT INTO bank_attachments(id,bank_id,owner_id,kind,media_type,content) VALUES(?1,?2,?3,'original','application/octet-stream',?4)",params![source,bank,owner,bytes]).map_err(|_|AuthError::Internal)?;
        let mut image_ids = std::collections::HashMap::new();
        for image in result["images"].as_array().ok_or(AuthError::Internal)? {
            let image_id = random_id(16);
            let data = STANDARD
                .decode(image["data"].as_str().ok_or(AuthError::Internal)?)
                .map_err(|_| AuthError::Internal)?;
            if data.len() > 64 * 1024 * 1024 {
                return Err(AuthError::Internal);
            }
            tx.execute("INSERT INTO bank_attachments(id,bank_id,owner_id,kind,media_type,content) VALUES(?1,?2,?3,'image','image/png',?4)",params![image_id,bank,owner,data]).map_err(|_|AuthError::Internal)?;
            image_ids.insert(
                image["id"].as_str().ok_or(AuthError::Internal)?.to_owned(),
                image_id,
            );
        }
        let mut issue_count = 0;
        for question in questions {
            let qid = random_id(16);
            let mut payload = question.clone();
            let images: Vec<String> = question["images"]
                .as_array()
                .ok_or(AuthError::Internal)?
                .iter()
                .filter_map(|v| image_ids.get(v.as_str()?).cloned())
                .collect();
            payload["images"] = json!(images);
            payload["id"] = json!(qid);
            payload["source_attachment_id"] = json!(source);
            if question["issues"].as_array().is_some_and(|a| !a.is_empty()) {
                issue_count += 1;
            }
            tx.execute("INSERT INTO bank_question_revisions(bank_id,owner_id,question_id,revision,original_payload,source_attachment_id,source_location) VALUES(?1,?2,?3,1,?4,?5,?6)",params![bank,owner,qid,payload.to_string(),source,question["sources"].to_string()]).map_err(|_|AuthError::Internal)?;
            for image in images {
                tx.execute("INSERT INTO bank_question_images(bank_id,owner_id,question_id,revision,image_id) VALUES(?1,?2,?3,1,?4)",params![bank,owner,qid,image]).map_err(|_|AuthError::Internal)?;
            }
        }
        let state =
            if issue_count > 0 || result["warnings"].as_array().is_some_and(|a| !a.is_empty()) {
                "partial"
            } else {
                "completed"
            };
        // Evidence retains all blocks and unassigned material but not duplicate base64 images.
        let mut evidence = result.clone();
        evidence["images"] = json!(image_ids.values().collect::<Vec<_>>());
        tx.execute("UPDATE import_processing SET state=?2,bank_id=?3,result=?4,question_count=?5,issue_count=?6 WHERE job_id=?1",params![id,state,bank,evidence.to_string(),questions.len(),issue_count]).map_err(|_|AuthError::Internal)?;
    }
    tx.commit().map_err(|_| AuthError::Internal)?;
    Ok(())
}

#[derive(Deserialize)]
pub struct Page {
    #[serde(default)]
    pub offset: u32,
}

pub(crate) async fn asset(
    State(store): State<AuthStore>,
    account: AuthenticatedAccount,
    Path((bank, id)): Path<(String, String)>,
) -> Result<Json<Value>, AuthError> {
    tokio::task::spawn_blocking(move || {
        let db=store.db.lock().map_err(|_|AuthError::Internal)?;
        let row:Option<(String,String,Vec<u8>)>=db.query_row("SELECT kind,media_type,content FROM bank_attachments WHERE bank_id=?1 AND id=?2 AND owner_id=?3",params![bank,id,account.id()],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))).optional().map_err(|_|AuthError::Internal)?;
        let (kind,media_type,data)=row.ok_or(AuthError::NotFound)?;
        Ok(Json(json!({"kind":kind,"media_type":media_type,"data":STANDARD.encode(data)})))
    }).await.map_err(|_|AuthError::Internal)?
}

pub(crate) async fn questions(
    State(store): State<AuthStore>,
    account: AuthenticatedAccount,
    Path(id): Path<String>,
    Query(page): Query<Page>,
) -> Result<Json<Value>, AuthError> {
    tokio::task::spawn_blocking(move || {
        let db=store.db.lock().map_err(|_|AuthError::Internal)?;
        let exists:bool=db.query_row("SELECT EXISTS(SELECT 1 FROM banks WHERE id=?1 AND owner_id=?2 AND deleted_at IS NULL)",params![id,account.id()],|r|r.get(0)).map_err(|_|AuthError::Internal)?;
        if !exists {return Err(AuthError::NotFound);}
        let total:i64=db.query_row("SELECT count(*) FROM bank_question_revisions WHERE bank_id=?1 AND owner_id=?2",params![id,account.id()],|r|r.get(0)).map_err(|_|AuthError::Internal)?;
        let mut query=db.prepare("SELECT original_payload FROM bank_question_revisions WHERE bank_id=?1 AND owner_id=?2 ORDER BY rowid LIMIT 30 OFFSET ?3").map_err(|_|AuthError::Internal)?;
        let rows=query.query_map(params![id,account.id(),page.offset],|r|r.get::<_,String>(0)).map_err(|_|AuthError::Internal)?;
        let mut items=Vec::new(); for row in rows { items.push(serde_json::from_str::<Value>(&row.map_err(|_|AuthError::Internal)?).map_err(|_|AuthError::Internal)?); }
        Ok(Json(json!({"items":items,"total":total,"offset":page.offset})))
    }).await.map_err(|_|AuthError::Internal)?
}

pub(crate) async fn evidence(
    State(store): State<AuthStore>,
    account: AuthenticatedAccount,
    Path(id): Path<String>,
) -> Result<Json<Value>, AuthError> {
    tokio::task::spawn_blocking(move || {
        let db=store.db.lock().map_err(|_|AuthError::Internal)?;
        let raw:Option<String>=db.query_row("SELECT p.result FROM import_processing p JOIN import_jobs j ON p.job_id=j.id WHERE j.id=?1 AND j.owner_id=?2 AND j.hidden=0",params![id,account.id()],|r|r.get(0)).optional().map_err(|_|AuthError::Internal)?;
        let result:Value=serde_json::from_str(&raw.ok_or(AuthError::NotFound)?).map_err(|_|AuthError::Internal)?;
        Ok(Json(result))
    }).await.map_err(|_|AuthError::Internal)?
}

pub(crate) async fn bank_evidence(
    State(store): State<AuthStore>,
    account: AuthenticatedAccount,
    Path(id): Path<String>,
) -> Result<Json<Value>, AuthError> {
    tokio::task::spawn_blocking(move || {
        let db=store.db.lock().map_err(|_|AuthError::Internal)?;
        let raw:Option<String>=db.query_row("SELECT p.result FROM import_processing p JOIN import_jobs j ON p.job_id=j.id WHERE p.bank_id=?1 AND j.owner_id=?2",params![id,account.id()],|r|r.get(0)).optional().map_err(|_|AuthError::Internal)?;
        Ok(Json(serde_json::from_str::<Value>(&raw.ok_or(AuthError::NotFound)?).map_err(|_|AuthError::Internal)?))
    }).await.map_err(|_|AuthError::Internal)?
}

pub(crate) async fn mapping(
    State(store): State<AuthStore>,
    account: AuthenticatedAccount,
    Path(id): Path<String>,
    Json(fields): Json<std::collections::HashMap<String, u32>>,
) -> Result<axum::http::StatusCode, AuthError> {
    if !fields.contains_key("stem")
        || fields.iter().any(|(k, v)| {
            *v >= 128
                || ![
                    "stem", "answer", "analysis", "chapter", "type", "A", "B", "C", "D", "E", "F",
                    "G", "H", "I", "J", "K", "L", "M", "N", "O", "P", "Q", "R", "S", "T", "U", "V",
                    "W", "X", "Y", "Z",
                ]
                .contains(&k.as_str())
        })
    {
        return Err(AuthError::Invalid);
    }
    let unique: std::collections::HashSet<_> = fields.values().collect();
    if unique.len() != fields.len() {
        return Err(AuthError::Invalid);
    }
    tokio::task::spawn_blocking(move || {
        let db=store.db.lock().map_err(|_|AuthError::Internal)?;
        let n=db.execute("UPDATE import_processing SET mapping=?3,state='queued',generation=generation+1 WHERE job_id=?1 AND state='mapping' AND job_id IN(SELECT id FROM import_jobs WHERE owner_id=?2 AND hidden=0)",params![id,account.id(),json!(fields).to_string()]).map_err(|_|AuthError::Internal)?;
        if n==0 {Err(AuthError::NotFound)}else{Ok(axum::http::StatusCode::NO_CONTENT)}
    }).await.map_err(|_|AuthError::Internal)?
}
