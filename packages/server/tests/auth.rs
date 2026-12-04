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
    assert_eq!(job["status"], "uploaded");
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
        4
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
