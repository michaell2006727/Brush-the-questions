use argon2::{
    password_hash::{PasswordHash, SaltString},
    Argon2, PasswordHasher, PasswordVerifier,
};
use axum::{
    extract::{ConnectInfo, FromRequestParts, State},
    http::{request::Parts, HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use rand::{rngs::OsRng, RngCore};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    net::SocketAddr,
    path::Path,
    sync::{Arc, Mutex},
    time::{Instant, SystemTime, UNIX_EPOCH},
};
use tokio::sync::Semaphore;

pub type Clock = Arc<dyn Fn() -> i64 + Send + Sync>;
const SESSION_SECONDS: i64 = 7 * 24 * 60 * 60;
type LimitBuckets = HashMap<String, (Instant, u32)>;

#[derive(Clone)]
pub struct AuthStore {
    pub(crate) db: Arc<Mutex<Connection>>,
    clock: Clock,
    limits: Arc<Mutex<LimitBuckets>>,
    workers: Arc<Semaphore>,
    dummy_hash: Arc<String>,
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Account {
    pub id: String,
    pub username: String,
}

#[derive(Serialize)]
pub struct Session {
    account: Account,
    token: String,
    expires_at: i64,
}

#[derive(Serialize)]
pub struct CurrentSession {
    account: Account,
    expires_at: i64,
}

/// Identity established by the server from a live device session.
/// Private handlers should take this extractor before other inputs.
pub struct AuthenticatedAccount(CurrentSession, String);

impl AuthenticatedAccount {
    pub fn id(&self) -> &str {
        &self.0.account.id
    }

    pub(crate) fn device_hash(&self) -> &str {
        &self.1
    }

    pub fn require_owner(&self, owner_id: &str) -> Result<(), AuthError> {
        if self.id() == owner_id {
            Ok(())
        } else {
            Err(AuthError::NotFound)
        }
    }
}

impl FromRequestParts<AuthStore> for AuthenticatedAccount {
    type Rejection = AuthError;

    async fn from_request_parts(parts: &mut Parts, store: &AuthStore) -> Result<Self, AuthError> {
        let token = token(&parts.headers)?.to_owned();
        let store = store.clone();
        tokio::task::spawn_blocking(move || {
            store
                .current(&token)
                .map(|current| Self(current, digest(&token)))
        })
        .await
        .map_err(|_| AuthError::Internal)?
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Credentials {
    username: String,
    password: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Registration {
    username: String,
    password: String,
    confirmation: String,
}

#[derive(Debug)]
pub enum AuthError {
    Invalid,
    InvalidImport,
    UnsupportedMode,
    EncryptedImport,
    Credentials,
    Duplicate,
    Conflict,
    Unauthorized,
    NotFound,
    Limited,
    Internal,
}

impl IntoResponse for AuthError {
    fn into_response(self) -> Response {
        let (status, code) = match self {
            Self::Invalid => (StatusCode::BAD_REQUEST, "INVALID_INPUT"),
            Self::UnsupportedMode => (StatusCode::CONFLICT, "AI_NOT_AVAILABLE"),
            Self::InvalidImport => (StatusCode::UNPROCESSABLE_ENTITY, "INVALID_IMPORT_FILE"),
            Self::EncryptedImport => (StatusCode::UNPROCESSABLE_ENTITY, "ENCRYPTED_IMPORT_FILE"),
            Self::Credentials => (StatusCode::UNAUTHORIZED, "INVALID_CREDENTIALS"),
            Self::Duplicate => (StatusCode::CONFLICT, "ACCOUNT_EXISTS"),
            Self::Conflict => (StatusCode::CONFLICT, "VERSION_CONFLICT"),
            Self::Unauthorized => (StatusCode::UNAUTHORIZED, "UNAUTHORIZED"),
            Self::NotFound => (StatusCode::NOT_FOUND, "NOT_FOUND"),
            Self::Limited => (StatusCode::TOO_MANY_REQUESTS, "RATE_LIMITED"),
            Self::Internal => (StatusCode::INTERNAL_SERVER_ERROR, "UNAVAILABLE"),
        };
        let mut response = (status, Json(serde_json::json!({"code": code}))).into_response();
        if status == StatusCode::TOO_MANY_REQUESTS {
            response
                .headers_mut()
                .insert("retry-after", "60".parse().unwrap());
        }
        response
    }
}

fn digest(token: &str) -> String {
    format!("{:x}", Sha256::digest(token.as_bytes()))
}
pub(crate) fn random_id(bytes: usize) -> String {
    let mut buffer = vec![0; bytes];
    OsRng.fill_bytes(&mut buffer);
    buffer.iter().map(|byte| format!("{byte:02x}")).collect()
}
fn key(username: &str) -> String {
    username.trim().to_lowercase()
}
fn valid_username(username: &str) -> bool {
    (3..=16).contains(&username.chars().count())
        && username
            .chars()
            .all(|c| c.is_alphanumeric() || "_.-".contains(c))
}
fn password_hash(password: &str) -> Result<String, AuthError> {
    Argon2::default()
        .hash_password(password.as_bytes(), &SaltString::generate(&mut OsRng))
        .map(|hash| hash.to_string())
        .map_err(|_| AuthError::Internal)
}
fn verify(password: &str, hash: &str) -> bool {
    PasswordHash::new(hash).is_ok_and(|parsed| {
        Argon2::default()
            .verify_password(password.as_bytes(), &parsed)
            .is_ok()
    })
}

impl AuthStore {
    pub fn open(path: impl AsRef<Path>) -> Result<Self, Box<dyn std::error::Error>> {
        let path = path.as_ref();
        let db = Connection::open(path)?;
        let version: i64 = db.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        if (1..11).contains(&version) {
            let stamp = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
            let backup = path.with_extension(format!("pre-v11-{stamp}.sqlite"));
            db.execute("VACUUM INTO ?1", [backup.to_string_lossy().as_ref()])?;
        }
        Self::with_clock(
            db,
            Arc::new(|| {
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_secs() as i64
            }),
        )
    }

    pub fn with_clock(
        mut db: Connection,
        clock: Clock,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        db.busy_timeout(std::time::Duration::from_secs(5))?;
        db.execute_batch("PRAGMA foreign_keys=ON;")?;
        let version: i64 = db.query_row("PRAGMA user_version", [], |row| row.get(0))?;
        if version > 11 {
            return Err("Unsupported authentication database version".into());
        }
        if version == 0 {
            // Existing unversioned files are not assumed to be empty.
            let count: i64 = db.query_row("SELECT count(*) FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%'", [], |r| r.get(0))?;
            if count != 0 {
                return Err("Refusing to initialize an existing unversioned database".into());
            }
            let transaction = db.transaction()?;
            transaction.execute_batch(include_str!("../migrations/001_accounts.sql"))?;
            transaction.commit()?;
        }
        let migration: i64 = db.query_row(
            "SELECT version FROM schema_migrations WHERE version=1",
            [],
            |r| r.get(0),
        )?;
        if migration != 1 {
            return Err("Invalid authentication migration history".into());
        }
        db.prepare(
            "SELECT id,username,username_key,password_hash,created_at FROM accounts LIMIT 0",
        )?;
        db.prepare(
            "SELECT token_hash,account_id,created_at,expires_at FROM login_sessions LIMIT 0",
        )?;
        if version < 2 {
            let transaction = db.transaction()?;
            transaction.execute_batch(include_str!("../migrations/002_library.sql"))?;
            transaction.commit()?;
        }
        db.query_row(
            "SELECT version FROM schema_migrations WHERE version=2",
            [],
            |row| row.get::<_, u32>(0),
        )?;
        db.prepare("SELECT id,owner_id,title,created_at FROM banks LIMIT 0")?;
        if version < 3 {
            let transaction = db.transaction()?;
            transaction.execute_batch(include_str!("../migrations/003_imports.sql"))?;
            transaction.commit()?;
        }
        db.query_row(
            "SELECT version FROM schema_migrations WHERE version=3",
            [],
            |row| row.get::<_, u32>(0),
        )?;
        if version < 4 {
            let transaction = db.transaction()?;
            transaction.execute_batch(include_str!("../migrations/004_import_visibility.sql"))?;
            transaction.commit()?;
        }
        db.query_row(
            "SELECT version FROM schema_migrations WHERE version=4",
            [],
            |r| r.get::<_, u32>(0),
        )?;
        db.prepare("SELECT hidden FROM import_jobs LIMIT 0")?;
        if version < 5 {
            let transaction = db.transaction()?;
            transaction.execute_batch(include_str!("../migrations/005_document_processing.sql"))?;
            transaction.commit()?;
        }
        db.query_row(
            "SELECT version FROM schema_migrations WHERE version=5",
            [],
            |r| r.get::<_, u32>(0),
        )?;
        if version < 6 {
            let transaction = db.transaction()?;
            transaction.execute_batch(include_str!("../migrations/006_practice.sql"))?;
            transaction.commit()?;
        }
        db.query_row(
            "SELECT version FROM schema_migrations WHERE version=6",
            [],
            |r| r.get::<_, u32>(0),
        )?;
        db.prepare(
            "SELECT id,owner_id,bank_id,questions,state,version FROM practice_sessions LIMIT 0",
        )?;
        if version < 7 {
            let transaction = db.transaction()?;
            transaction.execute_batch(include_str!("../migrations/007_practice_mode.sql"))?;
            transaction.commit()?;
        }
        db.query_row(
            "SELECT version FROM schema_migrations WHERE version=7",
            [],
            |r| r.get::<_, u32>(0),
        )?;
        db.prepare("SELECT mode FROM practice_sessions LIMIT 0")?;
        if version < 8 {
            let transaction = db.transaction()?;
            transaction.execute_batch(include_str!("../migrations/008_practice_scope.sql"))?;
            transaction.commit()?;
        }
        db.query_row(
            "SELECT version FROM schema_migrations WHERE version=8",
            [],
            |r| r.get::<_, u32>(0),
        )?;
        db.prepare("SELECT scope_key FROM practice_sessions LIMIT 0")?;
        if version < 9 {
            let transaction = db.transaction()?;
            transaction.execute_batch(include_str!("../migrations/009_favorites.sql"))?;
            transaction.commit()?;
        }
        db.query_row(
            "SELECT version FROM schema_migrations WHERE version=9",
            [],
            |r| r.get::<_, u32>(0),
        )?;
        db.prepare("SELECT owner_id,bank_id,question_id FROM question_favorites LIMIT 0")?;
        if version < 10 {
            let transaction = db.transaction()?;
            transaction.execute_batch(include_str!("../migrations/010_practice_writer.sql"))?;
            transaction.commit()?;
        }
        db.query_row(
            "SELECT version FROM schema_migrations WHERE version=10",
            [],
            |r| r.get::<_, u32>(0),
        )?;
        db.prepare("SELECT writer_device FROM practice_sessions LIMIT 0")?;
        if version < 11 {
            let transaction = db.transaction()?;
            transaction.execute_batch(include_str!("../migrations/011_bank_deletion.sql"))?;
            transaction.commit()?;
        }
        db.query_row(
            "SELECT version FROM schema_migrations WHERE version=11",
            [],
            |r| r.get::<_, u32>(0),
        )?;
        db.prepare("SELECT deleted_at FROM banks LIMIT 0")?;
        db.execute_batch("PRAGMA journal_mode=WAL;")?;
        let dummy_hash =
            password_hash(&random_id(32)).map_err(|_| "Password hasher unavailable")?;
        Ok(Self {
            db: Arc::new(Mutex::new(db)),
            clock,
            limits: Arc::new(Mutex::new(HashMap::new())),
            workers: Arc::new(Semaphore::new(4)),
            dummy_hash: Arc::new(dummy_hash),
        })
    }

    fn limit(&self, peer: SocketAddr, username: &str) -> Result<(), AuthError> {
        let mut buckets = self.limits.lock().map_err(|_| AuthError::Internal)?;
        buckets.retain(|_, (start, _)| start.elapsed().as_secs() < 60);
        if buckets.len() > 10000 {
            return Err(AuthError::Limited);
        }
        let keys = [
            (format!("ip:{}", peer.ip()), 20),
            (format!("account:{}", key(username)), 8),
        ];
        for (key, max) in &keys {
            if buckets.get(key).is_some_and(|(_, count)| count >= max) {
                return Err(AuthError::Limited);
            }
        }
        for (key, _) in keys {
            buckets.entry(key).or_insert((Instant::now(), 0)).1 += 1;
        }
        Ok(())
    }

    fn register(&self, input: Registration) -> Result<Account, AuthError> {
        let username = input.username.trim();
        if !valid_username(username)
            || !(8..=24).contains(&input.password.chars().count())
            || input.password != input.confirmation
        {
            return Err(AuthError::Invalid);
        }
        let hash = password_hash(&input.password)?;
        let account = Account {
            id: random_id(16),
            username: username.to_owned(),
        };
        let db = self.db.lock().map_err(|_| AuthError::Internal)?;
        let result = db.execute("INSERT INTO accounts (id, username, username_key, password_hash, created_at) VALUES (?1,?2,?3,?4,?5)",
            params![account.id, account.username, key(username), hash, (self.clock)()]);
        match result {
            Ok(_) => Ok(account),
            Err(rusqlite::Error::SqliteFailure(error, _))
                if error.extended_code == rusqlite::ffi::SQLITE_CONSTRAINT_UNIQUE =>
            {
                Err(AuthError::Duplicate)
            }
            Err(_) => Err(AuthError::Internal),
        }
    }

    fn login(&self, input: Credentials) -> Result<Session, AuthError> {
        if input.username.len() > 128 || input.password.len() > 512 {
            return Err(AuthError::Invalid);
        }
        let record = {
            let db = self.db.lock().map_err(|_| AuthError::Internal)?;
            db.query_row(
                "SELECT id, username, password_hash FROM accounts WHERE username_key=?1",
                [key(&input.username)],
                |r| {
                    Ok((
                        Account {
                            id: r.get(0)?,
                            username: r.get(1)?,
                        },
                        r.get::<_, String>(2)?,
                    ))
                },
            )
            .optional()
            .map_err(|_| AuthError::Internal)?
        };
        // Unknown accounts take the same password verification path.
        let hash = record
            .as_ref()
            .map(|(_, hash)| hash.as_str())
            .unwrap_or(&self.dummy_hash);
        let correct = verify(&input.password, hash);
        let account = record
            .filter(|_| correct)
            .map(|(account, _)| account)
            .ok_or(AuthError::Credentials)?;
        let now = (self.clock)();
        let expires_at = now + SESSION_SECONDS;
        let token = random_id(32);
        let mut db = self.db.lock().map_err(|_| AuthError::Internal)?;
        let transaction = db.transaction().map_err(|_| AuthError::Internal)?;
        transaction
            .execute("DELETE FROM login_sessions WHERE expires_at<=?1", [now])
            .map_err(|_| AuthError::Internal)?;
        transaction
            .execute(
                "INSERT INTO login_sessions VALUES (?1,?2,?3,?4)",
                params![digest(&token), account.id, now, expires_at],
            )
            .map_err(|_| AuthError::Internal)?;
        transaction.commit().map_err(|_| AuthError::Internal)?;
        Ok(Session {
            account,
            token,
            expires_at,
        })
    }

    fn current(&self, token: &str) -> Result<CurrentSession, AuthError> {
        let db = self.db.lock().map_err(|_| AuthError::Internal)?;
        db.query_row("SELECT a.id,a.username,s.expires_at FROM login_sessions s JOIN accounts a ON a.id=s.account_id WHERE s.token_hash=?1 AND s.expires_at>?2", params![digest(token), (self.clock)()], |r| Ok(CurrentSession {account:Account{id:r.get(0)?,username:r.get(1)?},expires_at:r.get(2)?}))
            .optional().map_err(|_| AuthError::Internal)?.ok_or(AuthError::Unauthorized)
    }
}

fn token(headers: &HeaderMap) -> Result<&str, AuthError> {
    let token = headers
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .ok_or(AuthError::Unauthorized)?;
    if token.len() != 64 || !token.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(AuthError::Unauthorized);
    }
    Ok(token)
}

pub async fn register(
    State(store): State<AuthStore>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    Json(input): Json<Registration>,
) -> Result<impl IntoResponse, AuthError> {
    if input.username.len() > 128 || input.password.len() > 512 {
        return Err(AuthError::Invalid);
    }
    store.limit(peer, &input.username)?;
    let permit = store
        .workers
        .clone()
        .try_acquire_owned()
        .map_err(|_| AuthError::Limited)?;
    let account = tokio::task::spawn_blocking(move || {
        let _permit = permit;
        store.register(input)
    })
    .await
    .map_err(|_| AuthError::Internal)??;
    Ok((StatusCode::CREATED, Json(account)))
}

pub async fn login(
    State(store): State<AuthStore>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    Json(input): Json<Credentials>,
) -> Result<Json<Session>, AuthError> {
    if input.username.len() > 128 || input.password.len() > 512 {
        return Err(AuthError::Invalid);
    }
    store.limit(peer, &input.username)?;
    let permit = store
        .workers
        .clone()
        .try_acquire_owned()
        .map_err(|_| AuthError::Limited)?;
    tokio::task::spawn_blocking(move || {
        let _permit = permit;
        store.login(input).map(Json)
    })
    .await
    .map_err(|_| AuthError::Internal)?
}

pub async fn current(account: AuthenticatedAccount) -> Json<CurrentSession> {
    Json(account.0)
}

pub async fn logout(
    State(store): State<AuthStore>,
    headers: HeaderMap,
) -> Result<StatusCode, AuthError> {
    let hash = digest(token(&headers)?);
    tokio::task::spawn_blocking(move || {
        store
            .db
            .lock()
            .map_err(|_| AuthError::Internal)?
            .execute("DELETE FROM login_sessions WHERE token_hash=?1", [hash])
            .map_err(|_| AuthError::Internal)?;
        // Repeated logout is harmless, including an already expired token.
        Ok(StatusCode::NO_CONTENT)
    })
    .await
    .map_err(|_| AuthError::Internal)?
}
