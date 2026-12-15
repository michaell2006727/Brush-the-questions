use axum::{
    body::Body,
    extract::ConnectInfo,
    http::{Request, StatusCode},
    Router,
};
use brush_server::{
    auth::{AuthError, AuthStore, AuthenticatedAccount},
    authenticated_app,
};
use http_body_util::BodyExt;
use rusqlite::Connection;
use serde_json::{json, Value};
use std::{
    net::SocketAddr,
    sync::{
        atomic::{AtomicI64, Ordering},
        Arc,
    },
};
use tower::ServiceExt;

fn fixture() -> (Router, Arc<AtomicI64>) {
    let clock = Arc::new(AtomicI64::new(100000));
    let time = clock.clone();
    let store = AuthStore::with_clock(
        Connection::open_in_memory().unwrap(),
        Arc::new(move || time.load(Ordering::SeqCst)),
    )
    .unwrap();
    (authenticated_app(store), clock)
}
async fn call(
    app: &Router,
    method: &str,
    path: &str,
    body: Option<Value>,
    token: Option<&str>,
) -> (StatusCode, Value) {
    let mut builder = Request::builder()
        .method(method)
        .uri(if path.starts_with('/') {
            path.to_owned()
        } else {
            format!("/api/v1/auth/{path}")
        })
        .header("content-type", "application/json");
    if let Some(token) = token {
        builder = builder.header("authorization", format!("Bearer {token}"));
    }
    let mut request = builder
        .body(
            body.map(|v| Body::from(v.to_string()))
                .unwrap_or(Body::empty()),
        )
        .unwrap();
    request.extensions_mut().insert(ConnectInfo(
        "127.0.0.1:41000".parse::<SocketAddr>().unwrap(),
    ));
    let response = app.clone().oneshot(request).await.unwrap();
    assert_eq!(response.headers()["cache-control"], "no-store");
    assert!(response
        .headers()
        .get("access-control-allow-origin")
        .is_none());
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}
async fn register(app: &Router, name: &str) -> Value {
    let (status, body) = call(app,"POST","register",Some(json!({"username":name,"password":"testing-pass-123","confirmation":"testing-pass-123"})),None).await;
    assert_eq!(status, 201, "{body}");
    body
}
async fn login(app: &Router, name: &str) -> Value {
    let (status, body) = call(
        app,
        "POST",
        "login",
        Some(json!({"username":name,"password":"testing-pass-123"})),
        None,
    )
    .await;
    assert_eq!(status, 200, "{body}");
    body
}

#[tokio::test]
async fn owner_check_uses_session_identity_and_rejects_other_accounts() {
    let clock = Arc::new(AtomicI64::new(100000));
    let time = clock.clone();
    let store = AuthStore::with_clock(
        Connection::open_in_memory().unwrap(),
        Arc::new(move || time.load(Ordering::SeqCst)),
    )
    .unwrap();
    let app = authenticated_app(store.clone());
    let owner = register(&app, "owner-test").await;
    let owner_id = owner["id"].as_str().unwrap().to_owned();
    register(&app, "other-test").await;
    let owner_login = login(&app, "owner-test").await;
    let other_login = login(&app, "other-test").await;
    let owner_token = owner_login["token"].as_str().unwrap();
    let other_token = other_login["token"].as_str().unwrap();

    let resource = Router::new()
        .route(
            "/fixture",
            axum::routing::get(move |account: AuthenticatedAccount| async move {
                account.require_owner(&owner_id)?;
                Ok::<_, AuthError>(StatusCode::NO_CONTENT)
            }),
        )
        .with_state(store);
    let request = |token: Option<&str>| {
        let mut req = Request::get("/fixture").header("x-account-id", "owner-test");
        if let Some(token) = token {
            req = req.header("authorization", format!("Bearer {token}"));
        }
        req.body(Body::empty()).unwrap()
    };
    for (token, expected) in [
        (None, StatusCode::UNAUTHORIZED),
        (Some(owner_token), StatusCode::NO_CONTENT),
        (Some(other_token), StatusCode::NOT_FOUND),
    ] {
        let response = resource.clone().oneshot(request(token)).await.unwrap();
        assert_eq!(response.status(), expected);
    }
    call(&app, "POST", "logout", None, Some(owner_token)).await;
    let response = resource
        .clone()
        .oneshot(request(Some(owner_token)))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    clock.store(100000 + 7 * 86400, Ordering::SeqCst);
    let response = resource.oneshot(request(Some(other_token))).await.unwrap();
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn import_jobs_are_idempotent_and_private() {
    use base64::{engine::general_purpose::STANDARD, Engine};
    use std::io::{Cursor, Write};
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, body) in [
        ("[Content_Types].xml", "<Types/>"),
        ("word/document.xml", "<document/>"),
    ] {
        zip.start_file(name, zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(body.as_bytes()).unwrap();
    }
    let file = STANDARD.encode(zip.finish().unwrap().into_inner());
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("imports.sqlite");
    let app = authenticated_app(AuthStore::open(&path).unwrap());
    register(&app, "import-owner").await;
    register(&app, "import-other").await;
    let first = login(&app, "import-owner").await;
    let second = login(&app, "import-other").await;
    let a = first["token"].as_str();
    let b = second["token"].as_str();
    let upload = json!({
        "request_id": "00000000000000000000000000000000",
        "filename": "fixture.docx",
        "mode": "direct",
        "data": file,
    });
    let (status, job) = call(
        &app,
        "POST",
        "/api/v1/imports/upload",
        Some(upload.clone()),
        a,
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(job["status"], "queued");
    let retry = call(
        &app,
        "POST",
        "/api/v1/imports/upload",
        Some(upload.clone()),
        a,
    )
    .await;
    assert_eq!(retry, (StatusCode::OK, job.clone()));
    for (filename, data, code) in [
        (
            "broken.pdf",
            "JVBERi0xLjcK".to_owned(),
            "INVALID_IMPORT_FILE",
        ),
        ("wrong.xlsx", file.clone(), "INVALID_IMPORT_FILE"),
        (
            "protected.docx",
            STANDARD.encode(
                [
                    vec![0xd0, 0xcf, 0x11, 0xe0, 0xa1, 0xb1, 0x1a, 0xe1],
                    "EncryptedPackage"
                        .encode_utf16()
                        .flat_map(u16::to_le_bytes)
                        .collect(),
                ]
                .concat(),
            ),
            "ENCRYPTED_IMPORT_FILE",
        ),
    ] {
        let result = call(
            &app,
            "POST",
            "/api/v1/imports/upload",
            Some(json!({
                "request_id": "11111111111111111111111111111111",
                "filename": filename,
                "mode": "agent",
                "data": data,
            })),
            a,
        )
        .await;
        assert_eq!(result.0, 422);
        assert_eq!(result.1["code"], code);
    }
    assert_eq!(
        call(&app, "GET", "/api/v1/imports", None, a).await.1,
        json!([job.clone()])
    );
    assert_eq!(
        call(&app, "GET", "/api/v1/imports", None, b).await.1,
        json!([])
    );
    let cancel = format!("/api/v1/imports/{}/cancel", job["id"].as_str().unwrap());
    assert_eq!(call(&app, "POST", &cancel, None, b).await.0, 404);
    assert_eq!(
        call(&app, "POST", &cancel, None, a).await.1["status"],
        "canceled"
    );
    let retry_path = format!("/api/v1/imports/{}/retry", job["id"].as_str().unwrap());
    assert_eq!(call(&app, "POST", &retry_path, None, b).await.0, 404);
    for _ in 0..2 {
        assert_eq!(call(&app, "POST", &retry_path, None, a).await.1, job);
    }
    let hide = format!("/api/v1/imports/{}/hide", job["id"].as_str().unwrap());
    assert_eq!(call(&app, "POST", &hide, None, b).await.0, 404);
    assert_eq!(call(&app, "POST", &hide, None, None).await.0, 401);
    for _ in 0..2 {
        assert_eq!(call(&app, "POST", &hide, None, a).await.0, 204);
    }
    assert_eq!(
        call(&app, "GET", "/api/v1/imports", None, a).await.1,
        json!([])
    );
    assert_eq!(call(&app, "POST", &retry_path, None, a).await.0, 404);
    assert_eq!(
        call(&app, "POST", "/api/v1/imports/upload", Some(upload), a)
            .await
            .0,
        400
    );
    let db = Connection::open(&path).unwrap();
    let (hidden, content): (i64, Vec<u8>) = db
        .query_row(
            "SELECT hidden, content FROM import_jobs WHERE id=?1",
            [job["id"].as_str().unwrap()],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .unwrap();
    assert_eq!(hidden, 1);
    assert_eq!(STANDARD.encode(content), file);
}

#[tokio::test]
async fn registration_login_identity_and_device_scoped_idempotent_logout() {
    let (app, _) = fixture();
    let account = register(&app, "Alice").await;
    assert!(account.get("password_hash").is_none());
    let first = login(&app, "alice").await;
    let second = login(&app, " ALICE ").await;
    assert_ne!(first["token"], second["token"]);
    let token = first["token"].as_str().unwrap();
    let (status, me) = call(&app, "GET", "me", None, Some(token)).await;
    assert_eq!(status, 200);
    assert_eq!(me["account"], account);
    assert!(me.get("token").is_none());
    for _ in 0..2 {
        assert_eq!(
            call(&app, "POST", "logout", Some(json!({})), Some(token))
                .await
                .0,
            204
        );
    }
    assert_eq!(call(&app, "GET", "me", None, Some(token)).await.0, 401);
    assert_eq!(
        call(&app, "GET", "me", None, second["token"].as_str())
            .await
            .0,
        200
    );
}

#[tokio::test]
async fn expiry_is_checked_server_side_and_cannot_be_extended_by_client_clock() {
    let (app, clock) = fixture();
    register(&app, "expiry-user").await;
    let session = login(&app, "expiry-user").await;
    let token = session["token"].as_str().unwrap();
    clock.store(session["expires_at"].as_i64().unwrap(), Ordering::SeqCst);
    assert_eq!(call(&app, "GET", "me", None, Some(token)).await.0, 401);
    assert_eq!(
        call(&app, "POST", "logout", Some(json!({})), Some(token))
            .await
            .0,
        204
    );
}

#[tokio::test]
async fn accounts_are_independent_and_unknown_or_wrong_passwords_match() {
    let (app, _) = fixture();
    let alice = register(&app, "alice-one").await;
    let bob = register(&app, "bob-two").await;
    let a = login(&app, "alice-one").await;
    let b = login(&app, "bob-two").await;
    assert_ne!(alice["id"], bob["id"]);
    assert_eq!(
        call(&app, "GET", "me", None, a["token"].as_str()).await.1["account"],
        alice
    );
    assert_eq!(
        call(&app, "GET", "me", None, b["token"].as_str()).await.1["account"],
        bob
    );
    let wrong = call(
        &app,
        "POST",
        "login",
        Some(json!({"username":"alice-one","password":"wrong"})),
        None,
    )
    .await;
    let missing = call(
        &app,
        "POST",
        "login",
        Some(json!({"username":"no-account","password":"wrong"})),
        None,
    )
    .await;
    assert_eq!(wrong, missing);
    assert_eq!(wrong.0, 401);
    assert_eq!(call(&app, "GET", "me", None, None).await.0, 401);
    assert_eq!(
        call(&app, "GET", "me", None, Some("malformed")).await.0,
        401
    );
}

#[tokio::test]
async fn duplicate_normalized_accounts_and_concurrent_retries_never_create_two_users() {
    let (app, _) = fixture();
    let payload = json!({"username":"duplicate","password":"testing-pass-123","confirmation":"testing-pass-123"});
    let (a, b) = tokio::join!(
        call(&app, "POST", "register", Some(payload.clone()), None),
        call(&app, "POST", "register", Some(payload), None)
    );
    let statuses = [a.0.as_u16(), b.0.as_u16()];
    assert!(statuses.contains(&201) && statuses.contains(&409));
    assert_eq!(call(&app,"POST","register",Some(json!({"username":" DUPLICATE ","password":"testing-pass-123","confirmation":"testing-pass-123"})),None).await.0,409);
}

#[tokio::test]
async fn registration_enforces_new_character_limits() {
    let (app, _) = fixture();
    let cases = [
        ("abc".to_owned(), "x".repeat(8), 201),
        ("题".repeat(16), "密".repeat(24), 201),
        ("ab".to_owned(), "x".repeat(8), 400),
        ("题".repeat(17), "x".repeat(8), 400),
        ("short-pass".to_owned(), "x".repeat(7), 400),
        ("long-pass".to_owned(), "密".repeat(25), 400),
    ];
    for (username, password, expected) in cases {
        let body = json!({
            "username": username,
            "password": password,
            "confirmation": password,
        });
        let (status, _) = call(&app, "POST", "register", Some(body), None).await;
        assert_eq!(status, expected, "{username}");
    }
}

#[tokio::test]
async fn input_validation_and_request_size_limits() {
    let (app, _) = fixture();
    for body in [
        json!({"username":"ab","password":"testing-pass-123","confirmation":"testing-pass-123"}),
        json!({"username":"normal","password":"short","confirmation":"short"}),
        json!({"username":"normal","password":"testing-pass-123","confirmation":"different"}),
        json!({"username":"<script>","password":"testing-pass-123","confirmation":"testing-pass-123"}),
    ] {
        assert_eq!(
            call(&app, "POST", "register", Some(body), None).await.0,
            400
        );
    }
    assert_eq!(call(&app,"POST","register",Some(json!({"username":"normal","password":"testing-pass-123","confirmation":"testing-pass-123","account_id":"victim"})),None).await.0,422);
    assert_eq!(
        call(
            &app,
            "POST",
            "login",
            Some(json!({"username":"normal","password":"x".repeat(5000)})),
            None
        )
        .await
        .0,
        413
    );
}

#[tokio::test]
async fn login_and_registration_are_rate_limited() {
    let (app, _) = fixture();
    for _ in 0..8 {
        assert_eq!(
            call(
                &app,
                "POST",
                "login",
                Some(json!({"username":"missing","password":"bad"})),
                None
            )
            .await
            .0,
            401
        );
    }
    assert_eq!(
        call(
            &app,
            "POST",
            "login",
            Some(json!({"username":"missing","password":"bad"})),
            None
        )
        .await
        .0,
        429
    );
    assert_eq!(call(&app,"POST","register",Some(json!({"username":"missing","password":"testing-pass-123","confirmation":"testing-pass-123"})),None).await.0,429);
}

#[tokio::test]
async fn database_survives_reopen_and_only_stores_password_hash_and_token_digest() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("auth.sqlite");
    let app = authenticated_app(AuthStore::open(&path).unwrap());
    let account = register(&app, "persistent").await;
    let session = login(&app, "persistent").await;
    let token = session["token"].as_str().unwrap().to_owned();
    drop(app);
    let db = Connection::open(&path).unwrap();
    let password: String = db
        .query_row("SELECT password_hash FROM accounts", [], |r| r.get(0))
        .unwrap();
    let stored: String = db
        .query_row("SELECT token_hash FROM login_sessions", [], |r| r.get(0))
        .unwrap();
    assert!(password.starts_with("$argon2id$"));
    assert!(!password.contains("testing-pass-123"));
    assert_ne!(stored, token);
    assert_eq!(
        db.query_row("SELECT count(*) FROM schema_migrations", [], |r| r
            .get::<_, i64>(0))
            .unwrap(),
        11
    );
    drop(db);
    let reopened = authenticated_app(AuthStore::open(&path).unwrap());
    assert_eq!(
        call(&reopened, "GET", "me", None, Some(&token)).await.1["account"],
        account
    );
}

#[test]
fn unknown_migration_or_existing_unversioned_data_is_not_reinitialized() {
    for version in [0, 99] {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("old.sqlite");
        let db = Connection::open(&path).unwrap();
        db.execute_batch(&format!("CREATE TABLE sentinel(value TEXT); INSERT INTO sentinel VALUES('keep'); PRAGMA user_version={version};")).unwrap();
        drop(db);
        assert!(AuthStore::open(&path).is_err());
        let db = Connection::open(&path).unwrap();
        assert_eq!(
            db.query_row("SELECT value FROM sentinel", [], |r| r.get::<_, String>(0))
                .unwrap(),
            "keep"
        );
    }
}

#[tokio::test]
async fn upstream_and_future_private_routes_remain_unmounted_in_the_real_app() {
    let (app, _) = fixture();
    for path in [
        "/api/generate",
        "/api/answer",
        "/api/judge",
        "/api/chat",
        "/api/config/load",
        "/api/exam/publish",
        "/mcp",
        "/uploads/private.pdf",
    ] {
        for method in ["GET", "POST"] {
            let response = app
                .clone()
                .oneshot(
                    Request::builder()
                        .method(method)
                        .uri(path)
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(response.status(), 404);
        }
    }
}

#[tokio::test]
async fn practice_snapshot_resume_conflicts_and_idempotent_saves_are_private() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("practice.sqlite");
    let app = authenticated_app(AuthStore::open(&path).unwrap());
    let owner = register(&app, "practice-owner").await;
    register(&app, "practice-other").await;
    let login_a = login(&app, "practice-owner").await;
    let login_b = login(&app, "practice-other").await;
    let a = login_a["token"].as_str().unwrap();
    let b = login_b["token"].as_str().unwrap();
    let (_, bank) = call(
        &app,
        "POST",
        "/api/v1/banks",
        Some(json!({"title":"练习题库"})),
        Some(a),
    )
    .await;
    let bank_id = bank["id"].as_str().unwrap();
    let owner_id = owner["id"].as_str().unwrap();
    let qid = "11111111111111111111111111111111";
    let attachment = "22222222222222222222222222222222";
    let db = Connection::open(&path).unwrap();
    db.execute("INSERT INTO bank_attachments(id,bank_id,owner_id,kind,media_type,content) VALUES(?1,?2,?3,'original','text/plain',x'41')",rusqlite::params![attachment,bank_id,owner_id]).unwrap();
    db.execute("INSERT INTO bank_question_revisions(bank_id,owner_id,question_id,revision,original_payload,source_attachment_id,source_location) VALUES(?1,?2,?3,1,?4,?5,'{}')",rusqlite::params![bank_id,owner_id,qid,json!({"id":qid,"stem":"原题","answer":"A","chapter":"第一章","type":"single_choice"}).to_string(),attachment]).unwrap();
    let qid2 = "33333333333333333333333333333333";
    db.execute("INSERT INTO bank_question_revisions(bank_id,owner_id,question_id,revision,original_payload,source_attachment_id,source_location) VALUES(?1,?2,?3,1,?4,?5,'{}')",rusqlite::params![bank_id,owner_id,qid2,json!({"id":qid2,"stem":"第二题","answer":"B","chapter":"","type":"multi_choice"}).to_string(),attachment]).unwrap();
    drop(db);
    let path_bank = format!("/api/v1/banks/{bank_id}/practice");
    let request_id = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    assert_eq!(
        call(
            &app,
            "POST",
            &path_bank,
            Some(json!({"request_id":request_id})),
            None
        )
        .await
        .0,
        401
    );
    assert_eq!(
        call(
            &app,
            "POST",
            &path_bank,
            Some(json!({"request_id":request_id})),
            Some(b)
        )
        .await
        .0,
        404
    );
    let (status, created) = call(
        &app,
        "POST",
        &path_bank,
        Some(json!({"request_id":request_id})),
        Some(a),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(created["questions"][0]["stem"], "原题");
    assert_eq!(
        call(
            &app,
            "POST",
            &path_bank,
            Some(json!({"request_id":request_id})),
            Some(a)
        )
        .await
        .1["id"],
        created["id"]
    );
    let random_request = "eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee";
    let (status, random) = call(
        &app,
        "POST",
        &path_bank,
        Some(json!({"request_id":random_request,"mode":"random"})),
        Some(a),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(random["mode"], "random");
    assert_eq!(random["questions"].as_array().unwrap().len(), 2);
    let random_ids: std::collections::HashSet<_> = random["questions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|q| q["id"].as_str().unwrap())
        .collect();
    assert_eq!(random_ids, std::collections::HashSet::from([qid, qid2]));
    let random_path = format!("{path_bank}?mode=random");
    assert_eq!(
        call(&app, "GET", &random_path, None, Some(a)).await.1["questions"],
        random["questions"]
    );
    assert_eq!(
        call(&app, "GET", &path_bank, None, Some(a)).await.1["id"],
        created["id"]
    );
    assert_eq!(
        call(
            &app,
            "POST",
            &path_bank,
            Some(json!({"request_id":random_request,"mode":"sequence"})),
            Some(a)
        )
        .await
        .0,
        409
    );
    assert_eq!(call(&app, "GET", &random_path, None, Some(b)).await.0, 404);
    let scope = json!({"chapters":["第一章"],"types":["single_choice"],"count":1});
    let scoped_request = "ffffffffffffffffffffffffffffffff";
    let (status, scoped) = call(
        &app,
        "POST",
        &path_bank,
        Some(json!({"request_id":scoped_request,"mode":"sequence","scope":scope})),
        Some(a),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(scoped["questions"].as_array().unwrap().len(), 1);
    assert_eq!(scoped["questions"][0]["id"], qid);
    let (_,uncategorized)=call(&app,"POST",&path_bank,Some(json!({"request_id":"88888888888888888888888888888888","mode":"random","scope":{"chapters":[""],"types":["multi_choice"],"count":1}})),Some(a)).await;
    assert_eq!(uncategorized["questions"][0]["id"], qid2);
    let find_path = format!("{path_bank}/find");
    let find = json!({"mode":"sequence","scope":scope});
    assert_eq!(
        call(&app, "POST", &find_path, Some(find.clone()), Some(a))
            .await
            .1["id"],
        scoped["id"]
    );
    assert_eq!(
        call(&app, "POST", &find_path, Some(find.clone()), Some(b))
            .await
            .0,
        404
    );
    assert_eq!(call(&app,"POST",&path_bank,Some(json!({"request_id":"99999999999999999999999999999999","mode":"sequence","scope":{"chapters":["第一章"],"types":["single_choice"],"count":2}})),Some(a)).await.0,400);
    assert_eq!(
        call(&app, "GET", &path_bank, None, Some(a)).await.1["id"],
        created["id"]
    );
    let favorites_path = format!("/api/v1/banks/{bank_id}/favorites");
    let favorite_path = format!("{favorites_path}/{qid}");
    assert_eq!(call(&app, "GET", &favorites_path, None, None).await.0, 401);
    assert_eq!(
        call(&app, "GET", &favorites_path, None, Some(b)).await.0,
        404
    );
    assert_eq!(
        call(
            &app,
            "POST",
            &favorite_path,
            Some(json!({"favorite":true})),
            Some(b)
        )
        .await
        .0,
        404
    );
    for _ in 0..2 {
        assert_eq!(
            call(
                &app,
                "POST",
                &favorite_path,
                Some(json!({"favorite":true})),
                Some(a)
            )
            .await
            .0,
            200
        );
    }
    assert_eq!(
        call(&app, "GET", &favorites_path, None, Some(a)).await.1["items"],
        json!([qid])
    );
    let favorite_scope =
        json!({"chapters":["第一章"],"types":["single_choice"],"count":1,"favorites_only":true});
    let favorite_start = json!({"request_id":"77777777777777777777777777777777","mode":"sequence","scope":favorite_scope});
    let (_, favorite_session) = call(
        &app,
        "POST",
        &path_bank,
        Some(favorite_start.clone()),
        Some(a),
    )
    .await;
    assert_eq!(favorite_session["questions"][0]["id"], qid);
    let favorite_find = json!({"mode":"sequence","scope":favorite_scope});
    assert_eq!(
        call(
            &app,
            "POST",
            &find_path,
            Some(favorite_find.clone()),
            Some(a)
        )
        .await
        .1["id"],
        favorite_session["id"]
    );
    assert_eq!(
        call(
            &app,
            "POST",
            &favorite_path,
            Some(json!({"favorite":false})),
            Some(a)
        )
        .await
        .0,
        200
    );
    assert_eq!(
        call(&app, "POST", &find_path, Some(favorite_find), Some(a))
            .await
            .0,
        404
    );
    assert_eq!(
        call(&app, "POST", &path_bank, Some(favorite_start), Some(a))
            .await
            .1["id"],
        favorite_session["id"]
    );
    assert_eq!(
        call(&app, "GET", &favorites_path, None, Some(a)).await.1["items"],
        json!([])
    );
    let sid = created["id"].as_str().unwrap();
    let save_path = format!("/api/v1/practice/{sid}/save");
    let first = json!({"request_id":"bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb","version":0,"progress":{"position":0,"responses":{qid:["A"]},"submitted":[qid]}});
    assert_eq!(
        call(&app, "POST", &save_path, Some(first.clone()), Some(b))
            .await
            .0,
        404
    );
    assert_eq!(
        call(&app, "POST", &save_path, Some(first.clone()), Some(a))
            .await
            .1["version"],
        1
    );
    assert_eq!(
        call(&app, "POST", &save_path, Some(first.clone()), Some(a))
            .await
            .1["version"],
        1
    );
    let mut stale = first.clone();
    stale["request_id"] = json!("cccccccccccccccccccccccccccccccc");
    assert_eq!(
        call(&app, "POST", &save_path, Some(stale), Some(a)).await.0,
        409
    );
    let altered = json!({"request_id":"dddddddddddddddddddddddddddddddd","version":1,"progress":{"position":0,"responses":{qid:["B"]},"submitted":[qid]}});
    assert_eq!(
        call(&app, "POST", &save_path, Some(altered), Some(a))
            .await
            .0,
        409
    );
    assert_eq!(call(&app, "GET", &path_bank, None, Some(b)).await.0, 404);
    drop(app);
    let app = authenticated_app(AuthStore::open(&path).unwrap());
    let (status, resumed) = call(&app, "GET", &path_bank, None, Some(a)).await;
    assert_eq!(status, 200);
    assert_eq!(resumed["version"], 1);
    assert_eq!(resumed["progress"]["responses"][qid], json!(["A"]));
    assert_eq!(
        call(&app, "POST", &find_path, Some(find), Some(a)).await.1["id"],
        scoped["id"]
    );
    assert_eq!(
        call(&app, "GET", &random_path, None, Some(a)).await.1["questions"],
        random["questions"]
    );
    let second_login = login(&app, "practice-owner").await;
    let second = second_login["token"].as_str().unwrap();
    assert_eq!(
        call(&app, "GET", &path_bank, None, Some(second)).await.1["writable"],
        false
    );
    let takeover_path = format!("/api/v1/practice/{sid}/takeover");
    let takeover = json!({"request_id":"12121212121212121212121212121212","version":1});
    assert_eq!(
        call(
            &app,
            "POST",
            &takeover_path,
            Some(takeover.clone()),
            Some(b)
        )
        .await
        .0,
        404
    );
    let (status, taken) = call(
        &app,
        "POST",
        &takeover_path,
        Some(takeover.clone()),
        Some(second),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(taken["version"], 2);
    assert_eq!(
        call(
            &app,
            "POST",
            &takeover_path,
            Some(takeover.clone()),
            Some(second)
        )
        .await
        .1,
        taken
    );
    assert_eq!(
        call(&app, "POST", &takeover_path, Some(takeover), Some(a))
            .await
            .0,
        409
    );
    assert_eq!(
        call(&app, "GET", &path_bank, None, Some(a)).await.1["writable"],
        false
    );
    let next = json!({"request_id":"34343434343434343434343434343434","version":2,"progress":{"position":1,"responses":{qid:["A"]},"submitted":[qid]}});
    assert_eq!(
        call(&app, "POST", &save_path, Some(next.clone()), Some(a))
            .await
            .0,
        409
    );
    assert_eq!(
        call(&app, "POST", &save_path, Some(next), Some(second))
            .await
            .1["version"],
        3
    );
    assert_eq!(
        call(
            &app,
            "POST",
            &takeover_path,
            Some(json!({"request_id":"12121212121212121212121212121212","version":1})),
            Some(second)
        )
        .await
        .1["current_version"],
        3
    );
    let impact_path = format!("/api/v1/banks/{bank_id}/deletion-impact");
    let delete_path = format!("/api/v1/banks/{bank_id}/delete");
    let history_path = format!("/api/v1/practice/{sid}/history");
    assert_eq!(call(&app, "GET", &impact_path, None, None).await.0, 401);
    assert_eq!(call(&app, "GET", &impact_path, None, Some(b)).await.0, 404);
    assert_eq!(
        call(&app, "POST", &delete_path, Some(json!({})), Some(b))
            .await
            .0,
        404
    );
    let impact = call(&app, "GET", &impact_path, None, Some(a)).await.1;
    assert_eq!(impact["questions"], 2);
    assert_eq!(impact["sessions"], 5);
    assert_eq!(
        call(&app, "POST", &delete_path, Some(json!({})), Some(a))
            .await
            .0,
        204
    );
    assert_eq!(
        call(&app, "POST", &delete_path, Some(json!({})), Some(a))
            .await
            .0,
        204
    );
    assert_eq!(
        call(&app, "GET", "/api/v1/banks", None, Some(a)).await.1,
        json!([])
    );
    assert_eq!(call(&app, "GET", &path_bank, None, Some(a)).await.0, 404);
    assert_eq!(
        call(
            &app,
            "POST",
            &path_bank,
            Some(json!({"request_id":request_id})),
            Some(a)
        )
        .await
        .0,
        404
    );
    assert_eq!(call(&app,"POST",&save_path,Some(json!({"request_id":"56565656565656565656565656565656","version":3,"progress":{"position":1,"responses":{qid:["A"]},"submitted":[qid]}})),Some(second)).await.0,404);
    assert_eq!(
        call(
            &app,
            "POST",
            &takeover_path,
            Some(json!({"request_id":"78787878787878787878787878787878","version":3})),
            Some(second)
        )
        .await
        .0,
        404
    );
    assert_eq!(call(&app, "GET", &history_path, None, Some(b)).await.0, 404);
    let historic = call(&app, "GET", &history_path, None, Some(a)).await.1;
    assert_eq!(historic["progress"]["responses"][qid], json!(["A"]));
    assert_eq!(historic["writable"], false);
    let db = Connection::open(&path).unwrap();
    assert_eq!(
        db.query_row(
            "SELECT count(*) FROM bank_attachments WHERE bank_id=?1",
            [bank_id],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        1
    );
}

#[test]
fn practice_migration_creates_consistent_backup_before_upgrade() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("auth.sqlite");
    let db = Connection::open(&path).unwrap();
    for migration in [
        include_str!("../migrations/001_accounts.sql"),
        include_str!("../migrations/002_library.sql"),
        include_str!("../migrations/003_imports.sql"),
        include_str!("../migrations/004_import_visibility.sql"),
        include_str!("../migrations/005_document_processing.sql"),
    ] {
        db.execute_batch(migration).unwrap();
    }
    db.execute("INSERT INTO accounts(id,username,username_key,password_hash,created_at) VALUES('keep','keep','keep','hash',1)",[]).unwrap();
    drop(db);
    let store = AuthStore::open(&path).unwrap();
    drop(store);
    let backups: Vec<_> = std::fs::read_dir(directory.path())
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| {
            p.file_name()
                .unwrap()
                .to_string_lossy()
                .contains("pre-v11-")
        })
        .collect();
    assert_eq!(backups.len(), 1);
    let backup = Connection::open(&backups[0]).unwrap();
    assert_eq!(
        backup
            .query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        5
    );
    assert_eq!(
        backup
            .query_row("SELECT username FROM accounts WHERE id='keep'", [], |r| {
                r.get::<_, String>(0)
            })
            .unwrap(),
        "keep"
    );
    let upgraded = Connection::open(&path).unwrap();
    assert_eq!(
        upgraded
            .query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        11
    );
}

#[test]
fn random_mode_migration_preserves_sequence_session_and_backup() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("prior.sqlite");
    let db = Connection::open(&path).unwrap();
    for migration in [
        include_str!("../migrations/001_accounts.sql"),
        include_str!("../migrations/002_library.sql"),
        include_str!("../migrations/003_imports.sql"),
        include_str!("../migrations/004_import_visibility.sql"),
        include_str!("../migrations/005_document_processing.sql"),
        include_str!("../migrations/006_practice.sql"),
    ] {
        db.execute_batch(migration).unwrap();
    }
    db.execute("INSERT INTO accounts(id,username,username_key,password_hash,created_at) VALUES('owner','owner','owner','hash',1)",[]).unwrap();
    db.execute(
        "INSERT INTO banks(id,owner_id,title,created_at) VALUES('bank','owner','题库',1)",
        [],
    )
    .unwrap();
    db.execute("INSERT INTO practice_sessions(id,owner_id,bank_id,request_id,questions,state,version) VALUES('session','owner','bank','request','[{\"id\":\"q\"}]','{\"position\":0,\"responses\":{},\"submitted\":[]}',3)",[]).unwrap();
    drop(db);
    let store = AuthStore::open(&path).unwrap();
    drop(store);
    let upgraded = Connection::open(&path).unwrap();
    let row: (String, i64, String) = upgraded
        .query_row(
            "SELECT mode,version,questions FROM practice_sessions WHERE id='session'",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .unwrap();
    assert_eq!(row, ("sequence".into(), 3, "[{\"id\":\"q\"}]".into()));
    let backup = std::fs::read_dir(directory.path())
        .unwrap()
        .map(|e| e.unwrap().path())
        .find(|p| {
            p.file_name()
                .unwrap()
                .to_string_lossy()
                .contains("pre-v11-")
        })
        .unwrap();
    let backup = Connection::open(backup).unwrap();
    assert_eq!(
        backup
            .query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        6
    );
}

#[test]
fn chapter_scope_migration_preserves_existing_random_session() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("prior.sqlite");
    let db = Connection::open(&path).unwrap();
    for migration in [
        include_str!("../migrations/001_accounts.sql"),
        include_str!("../migrations/002_library.sql"),
        include_str!("../migrations/003_imports.sql"),
        include_str!("../migrations/004_import_visibility.sql"),
        include_str!("../migrations/005_document_processing.sql"),
        include_str!("../migrations/006_practice.sql"),
        include_str!("../migrations/007_practice_mode.sql"),
    ] {
        db.execute_batch(migration).unwrap();
    }
    db.execute("INSERT INTO accounts(id,username,username_key,password_hash,created_at) VALUES('owner','owner','owner','hash',1)",[]).unwrap();
    db.execute(
        "INSERT INTO banks(id,owner_id,title,created_at) VALUES('bank','owner','题库',1)",
        [],
    )
    .unwrap();
    db.execute("INSERT INTO practice_sessions(id,owner_id,bank_id,request_id,questions,state,version,mode) VALUES('session','owner','bank','request','[{\"id\":\"q\"}]','{\"position\":0,\"responses\":{},\"submitted\":[]}',3,'random')",[]).unwrap();
    drop(db);
    let store = AuthStore::open(&path).unwrap();
    drop(store);
    let upgraded = Connection::open(&path).unwrap();
    let row: (String, String, i64) = upgraded
        .query_row(
            "SELECT mode,scope_key,version FROM practice_sessions WHERE id='session'",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .unwrap();
    assert_eq!(row, ("random".into(), "".into(), 3));
    let backup = std::fs::read_dir(dir.path())
        .unwrap()
        .map(|e| e.unwrap().path())
        .find(|p| {
            p.file_name()
                .unwrap()
                .to_string_lossy()
                .contains("pre-v11-")
        })
        .unwrap();
    let backup = Connection::open(backup).unwrap();
    assert_eq!(
        backup
            .query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        7
    );
}

#[test]
fn favorites_migration_keeps_prior_scoped_session_and_backup() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("prior.sqlite");
    let db = Connection::open(&path).unwrap();
    for migration in [
        include_str!("../migrations/001_accounts.sql"),
        include_str!("../migrations/002_library.sql"),
        include_str!("../migrations/003_imports.sql"),
        include_str!("../migrations/004_import_visibility.sql"),
        include_str!("../migrations/005_document_processing.sql"),
        include_str!("../migrations/006_practice.sql"),
        include_str!("../migrations/007_practice_mode.sql"),
        include_str!("../migrations/008_practice_scope.sql"),
    ] {
        db.execute_batch(migration).unwrap();
    }
    db.execute("INSERT INTO accounts(id,username,username_key,password_hash,created_at) VALUES('owner','owner','owner','hash',1)",[]).unwrap();
    db.execute(
        "INSERT INTO banks(id,owner_id,title,created_at) VALUES('bank','owner','题库',1)",
        [],
    )
    .unwrap();
    db.execute("INSERT INTO practice_sessions(id,owner_id,bank_id,request_id,questions,state,version,mode,scope_key) VALUES('session','owner','bank','request','[{\"id\":\"q\"}]','{\"position\":0,\"responses\":{},\"submitted\":[]}',3,'random','scope')",[]).unwrap();
    drop(db);
    let store = AuthStore::open(&path).unwrap();
    drop(store);
    let upgraded = Connection::open(&path).unwrap();
    let row: (String, String, i64) = upgraded
        .query_row(
            "SELECT scope_key,request_scope_key,version FROM practice_sessions WHERE id='session'",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .unwrap();
    assert_eq!(row, ("scope".into(), "scope".into(), 3));
    let backup = std::fs::read_dir(dir.path())
        .unwrap()
        .map(|e| e.unwrap().path())
        .find(|p| {
            p.file_name()
                .unwrap()
                .to_string_lossy()
                .contains("pre-v11-")
        })
        .unwrap();
    let backup = Connection::open(backup).unwrap();
    assert_eq!(
        backup
            .query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        8
    );
}

#[test]
fn writer_migration_preserves_v9_and_creates_backup() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("v9.sqlite");
    let db = Connection::open(&path).unwrap();
    for migration in [
        include_str!("../migrations/001_accounts.sql"),
        include_str!("../migrations/002_library.sql"),
        include_str!("../migrations/003_imports.sql"),
        include_str!("../migrations/004_import_visibility.sql"),
        include_str!("../migrations/005_document_processing.sql"),
        include_str!("../migrations/006_practice.sql"),
        include_str!("../migrations/007_practice_mode.sql"),
        include_str!("../migrations/008_practice_scope.sql"),
        include_str!("../migrations/009_favorites.sql"),
    ] {
        db.execute_batch(migration).unwrap();
    }
    db.execute("INSERT INTO accounts(id,username,username_key,password_hash,created_at) VALUES('keep','keep','keep','hash',1)",[]).unwrap();
    drop(db);
    drop(AuthStore::open(&path).unwrap());
    let backup = std::fs::read_dir(dir.path())
        .unwrap()
        .map(|e| e.unwrap().path())
        .find(|p| {
            p.file_name()
                .unwrap()
                .to_string_lossy()
                .contains("pre-v11-")
        })
        .unwrap();
    let backup = Connection::open(backup).unwrap();
    assert_eq!(
        backup
            .query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        9
    );
    let upgraded = Connection::open(path).unwrap();
    assert_eq!(
        upgraded
            .query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        11
    );
    assert_eq!(
        upgraded
            .query_row("SELECT username FROM accounts WHERE id='keep'", [], |r| {
                r.get::<_, String>(0)
            })
            .unwrap(),
        "keep"
    );
}

#[test]
fn deletion_migration_backs_up_v10_and_keeps_banks_visible() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("v10.sqlite");
    let db = Connection::open(&path).unwrap();
    for migration in [
        include_str!("../migrations/001_accounts.sql"),
        include_str!("../migrations/002_library.sql"),
        include_str!("../migrations/003_imports.sql"),
        include_str!("../migrations/004_import_visibility.sql"),
        include_str!("../migrations/005_document_processing.sql"),
        include_str!("../migrations/006_practice.sql"),
        include_str!("../migrations/007_practice_mode.sql"),
        include_str!("../migrations/008_practice_scope.sql"),
        include_str!("../migrations/009_favorites.sql"),
        include_str!("../migrations/010_practice_writer.sql"),
    ] {
        db.execute_batch(migration).unwrap();
    }
    db.execute("INSERT INTO accounts(id,username,username_key,password_hash,created_at) VALUES('owner','owner','owner','hash',1)",[]).unwrap();
    db.execute(
        "INSERT INTO banks(id,owner_id,title,created_at) VALUES('bank','owner','keep',1)",
        [],
    )
    .unwrap();
    drop(db);
    drop(AuthStore::open(&path).unwrap());
    let backup = std::fs::read_dir(dir.path())
        .unwrap()
        .map(|e| e.unwrap().path())
        .find(|p| {
            p.file_name()
                .unwrap()
                .to_string_lossy()
                .contains("pre-v11-")
        })
        .unwrap();
    assert_eq!(
        Connection::open(backup)
            .unwrap()
            .query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        10
    );
    let upgraded = Connection::open(path).unwrap();
    assert_eq!(
        upgraded
            .query_row(
                "SELECT count(*) FROM banks WHERE id='bank' AND deleted_at IS NULL",
                [],
                |r| r.get::<_, i64>(0)
            )
            .unwrap(),
        1
    );
}
