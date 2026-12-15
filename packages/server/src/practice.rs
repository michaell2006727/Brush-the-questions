use crate::auth::{random_id, AuthError, AuthStore, AuthenticatedAccount};
use axum::{
    extract::{Path, State},
    Json,
};
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Start {
    request_id: String,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Progress {
    position: usize,
    responses: HashMap<String, Vec<String>>,
    submitted: Vec<String>,
    #[serde(default)]
    self_judgments: HashMap<String, String>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Save {
    request_id: String,
    version: i64,
    progress: Progress,
}

fn valid_id(id: &str) -> bool {
    id.len() == 32 && id.bytes().all(|b| b.is_ascii_hexdigit())
}
fn session(
    id: &str,
    bank: &str,
    snapshot: &str,
    state: &str,
    version: i64,
) -> Result<Value, AuthError> {
    Ok(
        json!({"id":id,"bank_id":bank,"questions":serde_json::from_str::<Value>(snapshot).map_err(|_|AuthError::Internal)?,"progress":serde_json::from_str::<Value>(state).map_err(|_|AuthError::Internal)?,"version":version}),
    )
}

pub(crate) async fn start(
    State(store): State<AuthStore>,
    account: AuthenticatedAccount,
    Path(bank): Path<String>,
    Json(input): Json<Start>,
) -> Result<Json<Value>, AuthError> {
    if !valid_id(&bank) || !valid_id(&input.request_id) {
        return Err(AuthError::Invalid);
    }
    let owner = account.id().to_owned();
    tokio::task::spawn_blocking(move || {
        let mut db=store.db.lock().map_err(|_|AuthError::Internal)?;
        let tx=db.transaction().map_err(|_|AuthError::Internal)?;
        let existing:Option<(String,String,String,String,i64)>=tx.query_row("SELECT id,bank_id,questions,state,version FROM practice_sessions WHERE owner_id=?1 AND request_id=?2",params![owner,input.request_id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?))).optional().map_err(|_|AuthError::Internal)?;
        if let Some((id,old_bank,snapshot,state,version))=existing {
            if old_bank!=bank { return Err(AuthError::Conflict); }
            return Ok(Json(session(&id,&old_bank,&snapshot,&state,version)?));
        }
        let exists:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM banks WHERE id=?1 AND owner_id=?2)",params![bank,owner],|r|r.get(0)).map_err(|_|AuthError::Internal)?;
        if !exists { return Err(AuthError::NotFound); }
        let questions={
            let mut stmt=tx.prepare("SELECT r.original_payload FROM bank_question_revisions r WHERE r.bank_id=?1 AND r.owner_id=?2 AND r.revision=(SELECT max(t.revision) FROM bank_question_revisions t WHERE t.bank_id=r.bank_id AND t.question_id=r.question_id) ORDER BY r.rowid").map_err(|_|AuthError::Internal)?;
            let rows=stmt.query_map(params![bank,owner],|r|r.get::<_,String>(0)).map_err(|_|AuthError::Internal)?;
            let mut questions=Vec::new(); for row in rows { questions.push(serde_json::from_str::<Value>(&row.map_err(|_|AuthError::Internal)?).map_err(|_|AuthError::Internal)?); } questions
        };
        if questions.is_empty() || questions.len()>2000 { return Err(AuthError::Invalid); }
        let id=random_id(16); let snapshot=serde_json::to_string(&questions).map_err(|_|AuthError::Internal)?;
        let state=serde_json::to_string(&Progress{position:0,responses:HashMap::new(),submitted:Vec::new(),self_judgments:HashMap::new()}).map_err(|_|AuthError::Internal)?;
        tx.execute("INSERT INTO practice_sessions(id,owner_id,bank_id,request_id,questions,state) VALUES(?1,?2,?3,?4,?5,?6)",params![id,owner,bank,input.request_id,snapshot,state]).map_err(|_|AuthError::Internal)?;
        tx.commit().map_err(|_|AuthError::Internal)?;
        Ok(Json(session(&id,&bank,&snapshot,&state,0)?))
    }).await.map_err(|_|AuthError::Internal)?
}

pub(crate) async fn latest(
    State(store): State<AuthStore>,
    account: AuthenticatedAccount,
    Path(bank): Path<String>,
) -> Result<Json<Value>, AuthError> {
    if !valid_id(&bank) {
        return Err(AuthError::Invalid);
    }
    let owner = account.id().to_owned();
    tokio::task::spawn_blocking(move || {
        let db=store.db.lock().map_err(|_|AuthError::Internal)?;
        let row:Option<(String,String,String,i64)>=db.query_row("SELECT id,questions,state,version FROM practice_sessions WHERE owner_id=?1 AND bank_id=?2 ORDER BY updated_at DESC,rowid DESC LIMIT 1",params![owner,bank],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?))).optional().map_err(|_|AuthError::Internal)?;
        let (id,snapshot,state,version)=row.ok_or(AuthError::NotFound)?;
        Ok(Json(session(&id,&bank,&snapshot,&state,version)?))
    }).await.map_err(|_|AuthError::Internal)?
}

pub(crate) async fn save(
    State(store): State<AuthStore>,
    account: AuthenticatedAccount,
    Path(id): Path<String>,
    Json(input): Json<Save>,
) -> Result<Json<Value>, AuthError> {
    if !valid_id(&id) || !valid_id(&input.request_id) || input.version < 0 {
        return Err(AuthError::Invalid);
    }
    let owner = account.id().to_owned();
    tokio::task::spawn_blocking(move || {
        let mut db=store.db.lock().map_err(|_|AuthError::Internal)?;
        let tx=db.transaction().map_err(|_|AuthError::Internal)?;
        let row:Option<(String,String,String,i64)>=tx.query_row("SELECT bank_id,questions,state,version FROM practice_sessions WHERE id=?1 AND owner_id=?2",params![id,owner],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?))).optional().map_err(|_|AuthError::Internal)?;
        let (bank,snapshot,old_state,version)=row.ok_or(AuthError::NotFound)?;
        let payload=serde_json::to_vec(&json!({"version":input.version,"progress":input.progress})).map_err(|_|AuthError::Internal)?;
        let hash=format!("{:x}",Sha256::digest(&payload));
        let prior:Option<(String,i64)>=tx.query_row("SELECT payload_hash,result_version FROM practice_saves WHERE session_id=?1 AND request_id=?2",params![id,input.request_id],|r|Ok((r.get(0)?,r.get(1)?))).optional().map_err(|_|AuthError::Internal)?;
        if let Some((prior_hash,result_version))=prior {
            if prior_hash!=hash { return Err(AuthError::Conflict); }
            // A retry acknowledges the original result without replacing newer state.
            return Ok(Json(json!({"version":result_version,"current_version":version}))); 
        }
        if input.version!=version { return Err(AuthError::Conflict); }
        let questions:Vec<Value>=serde_json::from_str(&snapshot).map_err(|_|AuthError::Internal)?;
        let ids:HashSet<&str>=questions.iter().filter_map(|q|q["id"].as_str()).collect();
        let old:Progress=serde_json::from_str(&old_state).map_err(|_|AuthError::Internal)?;
        let progress=&input.progress;
        if progress.position>=questions.len() || ids.len()!=questions.len() || progress.responses.len()>questions.len() || progress.submitted.len()>questions.len() { return Err(AuthError::Invalid); }
        let submitted:HashSet<&str>=progress.submitted.iter().map(String::as_str).collect();
        if submitted.len()!=progress.submitted.len() || submitted.iter().any(|id|!ids.contains(id) || !progress.responses.contains_key(*id)) || progress.responses.iter().any(|(id,values)|!ids.contains(id.as_str()) || values.len()>100 || values.iter().any(|v|v.len()>8000)) { return Err(AuthError::Invalid); }
        let informational = ["题内填写的答案需核对", "无题号拆分待核对", "PDF 阅读顺序待核对", "逐空提取的题内答案需核对"];
        if progress.self_judgments.iter().any(|(id,value)| !submitted.contains(id.as_str()) || !matches!(value.as_str(), "self-correct" | "self-incorrect") || !questions.iter().any(|q| q["id"].as_str()==Some(id.as_str()) && q["type"].as_str()==Some("short_answer") && q["answer"].as_str().is_some_and(|a| !a.trim().is_empty()) && q["issues"].as_array().is_some_and(|issues| issues.iter().all(|issue| issue.as_str().is_some_and(|v| informational.contains(&v)))))) { return Err(AuthError::Invalid); }
        for (id,value) in &old.self_judgments { if progress.self_judgments.get(id)!=Some(value) { return Err(AuthError::Conflict); } }
        for old_id in &old.submitted {
            if !submitted.contains(old_id.as_str()) || old.responses.get(old_id)!=progress.responses.get(old_id) { return Err(AuthError::Conflict); }
        }
        let state=serde_json::to_string(progress).map_err(|_|AuthError::Internal)?;
        tx.execute("UPDATE practice_sessions SET state=?1,version=version+1,updated_at=unixepoch() WHERE id=?2 AND owner_id=?3 AND version=?4",params![state,id,owner,version]).map_err(|_|AuthError::Internal)?;
        tx.execute("INSERT INTO practice_saves(session_id,request_id,payload_hash,result_version) VALUES(?1,?2,?3,?4)",params![id,input.request_id,hash,version+1]).map_err(|_|AuthError::Internal)?;
        tx.commit().map_err(|_|AuthError::Internal)?;
        Ok(Json(json!({"version":version+1,"current_version":version+1,"bank_id":bank})))
    }).await.map_err(|_|AuthError::Internal)?
}
