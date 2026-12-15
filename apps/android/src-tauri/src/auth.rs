use reqwest::{Client, Url};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tauri::{AppHandle, Manager};
use tokio::sync::Mutex;

pub struct AuthState {
    endpoint: Option<Url>,
    client: Client,
    // Serializes restore, login and logout so stale requests cannot reinstate a session.
    session: Mutex<Option<Value>>,
}

#[derive(Debug, Serialize)]
pub struct AuthError {
    code: String,
}
impl AuthError {
    fn new(code: &str) -> Self {
        Self { code: code.into() }
    }
}
impl From<reqwest::Error> for AuthError {
    fn from(_: reqwest::Error) -> Self {
        Self::new("UNAVAILABLE")
    }
}

impl AuthState {
    pub fn new() -> Self {
        let endpoint = option_env!("BRUSH_API_BASE_URL").and_then(valid_endpoint);
        Self {
            endpoint,
            client: Client::builder()
                .redirect(reqwest::redirect::Policy::none())
                .timeout(std::time::Duration::from_secs(15))
                .build()
                .expect("could not initialize HTTP client"),
            session: Mutex::new(None),
        }
    }

    async fn request(
        &self,
        route: &str,
        body: Option<Value>,
        token: Option<&str>,
    ) -> Result<Value, AuthError> {
        let url = self
            .endpoint
            .as_ref()
            .ok_or_else(|| AuthError::new("UNAVAILABLE"))?
            .join(route)
            .map_err(|_| AuthError::new("UNAVAILABLE"))?;
        let mut request = if body.is_some() {
            self.client.post(url)
        } else {
            self.client.get(url)
        };
        if let Some(body) = body {
            request = request.json(&body);
        }
        if let Some(token) = token {
            request = request.bearer_auth(token);
        }
        let response = request.send().await?;
        let status = response.status();
        if status.as_u16() == 204 {
            return Ok(Value::Null);
        }
        let body: Value = response
            .json()
            .await
            .map_err(|_| AuthError::new("UNAVAILABLE"))?;
        if !status.is_success() {
            // Only known codes cross IPC; never return URLs, headers or raw errors.
            let code = match body["code"].as_str() {
                Some(
                    code @ ("INVALID_INPUT"
                    | "INVALID_IMPORT_FILE"
                    | "ENCRYPTED_IMPORT_FILE"
                    | "AI_NOT_AVAILABLE"
                    | "INVALID_CREDENTIALS"
                    | "ACCOUNT_EXISTS"
                    | "UNAUTHORIZED"
                    | "NOT_FOUND"
                    | "VERSION_CONFLICT"
                    | "RATE_LIMITED"),
                ) => code,
                _ => "UNAVAILABLE",
            };
            return Err(AuthError::new(code));
        }
        Ok(body)
    }
}

fn valid_endpoint(value: &str) -> Option<Url> {
    let mut url = Url::parse(value).ok()?;
    let loopback = matches!(url.host_str(), Some("127.0.0.1" | "localhost" | "[::1]"));
    if (url.scheme() != "https" && !(cfg!(debug_assertions) && url.scheme() == "http" && loopback))
        || !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
        || url.path() != "/"
    {
        return None;
    }
    url.set_path("/");
    Some(url)
}

#[cfg(any(target_os = "android", target_os = "ios"))]
pub struct NativeCredentials(pub tauri::plugin::PluginHandle<tauri::Wry>);

#[cfg(any(target_os = "android", target_os = "ios"))]
async fn secure(
    app: &AppHandle,
    command: &str,
    value: Option<String>,
) -> Result<Option<String>, AuthError> {
    #[derive(Deserialize)]
    struct Stored {
        value: Option<String>,
    }
    let native = app.state::<NativeCredentials>();
    let stored: Stored = native
        .0
        .run_mobile_plugin_async(command, json!({"value":value}))
        .await
        .map_err(|_| AuthError::new("SECURE_STORAGE"))?;
    Ok(stored.value)
}

#[tauri::command]
pub async fn auth_exit(app: AppHandle) -> Result<(), AuthError> {
    secure(&app, "finish", None).await.map(|_| ())
}
#[cfg(not(any(target_os = "android", target_os = "ios")))]
async fn secure(_: &AppHandle, _: &str, _: Option<String>) -> Result<Option<String>, AuthError> {
    // No plaintext fallback on desktop/unsupported platforms.
    Err(AuthError::new("SECURE_STORAGE"))
}

fn public_session(value: &Value) -> Value {
    json!({"account":value["account"],"expires_at":value["expires_at"]})
}

#[tauri::command]
pub async fn auth_register(
    state: tauri::State<'_, AuthState>,
    username: String,
    password: String,
    confirmation: String,
) -> Result<Value, AuthError> {
    state
        .request(
            "api/v1/auth/register",
            Some(json!({"username":username,"password":password,"confirmation":confirmation})),
            None,
        )
        .await
}

#[tauri::command]
pub async fn auth_login(
    app: AppHandle,
    state: tauri::State<'_, AuthState>,
    username: String,
    password: String,
) -> Result<Value, AuthError> {
    let mut session = state.session.lock().await;
    if session.is_some() {
        return Err(AuthError::new("ALREADY_SIGNED_IN"));
    }
    let result = state
        .request(
            "api/v1/auth/login",
            Some(json!({"username":username,"password":password})),
            None,
        )
        .await?;
    let token = result["token"]
        .as_str()
        .filter(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))
        .ok_or_else(|| AuthError::new("UNAVAILABLE"))?;
    let record =
        json!({"endpoint":state.endpoint.as_ref().unwrap().as_str(),"token":token}).to_string();
    if secure(&app, "write", Some(record)).await.is_err() {
        let _ = state
            .request("api/v1/auth/logout", Some(json!({})), Some(token))
            .await;
        return Err(AuthError::new("SECURE_STORAGE"));
    }
    let public = public_session(&result);
    *session = Some(json!({"token":token}));
    Ok(public)
}

#[tauri::command]
pub async fn auth_restore(
    app: AppHandle,
    state: tauri::State<'_, AuthState>,
) -> Result<Value, AuthError> {
    let mut session = state.session.lock().await;
    if session.is_none() {
        let Some(raw) = secure(&app, "read", None).await? else {
            return Err(AuthError::new("UNAUTHORIZED"));
        };
        let record: Value =
            serde_json::from_str(&raw).map_err(|_| AuthError::new("SECURE_STORAGE"))?;
        if record["endpoint"].as_str() != state.endpoint.as_ref().map(|v| v.as_str()) {
            secure(&app, "clear", None).await?;
            return Err(AuthError::new("UNAUTHORIZED"));
        }
        *session = Some(record);
    }
    let token = session
        .as_ref()
        .and_then(|v| v["token"].as_str())
        .ok_or_else(|| AuthError::new("SECURE_STORAGE"))?;
    let result = state.request("api/v1/auth/me", None, Some(token)).await;
    if result.as_ref().is_err_and(|e| e.code == "UNAUTHORIZED") {
        // Hide private UI immediately even if the OS storage removal fails.
        *session = None;
        secure(&app, "clear", None).await?;
    }
    result
}

#[tauri::command]
pub async fn library_list(state: tauri::State<'_, AuthState>) -> Result<Value, AuthError> {
    private_request(&state, "api/v1/banks", None).await
}

#[tauri::command]
pub async fn document_request(
    state: tauri::State<'_, AuthState>,
    kind: String,
    id: String,
    asset: Option<String>,
    offset: Option<u32>,
    fields: Option<Value>,
    mode: Option<String>,
) -> Result<Value, AuthError> {
    let valid = |s: &str| s.len() == 32 && s.bytes().all(|b| b.is_ascii_hexdigit());
    if !valid(&id) {
        return Err(AuthError::new("INVALID_INPUT"));
    }
    let (route, body) = match kind.as_str() {
        "bank_deletion_impact" => (format!("api/v1/banks/{id}/deletion-impact"), None),
        "bank_delete" => (format!("api/v1/banks/{id}/delete"), Some(json!({}))),
        "practice_latest" => {
            let mode = mode.as_deref().unwrap_or("sequence");
            if !matches!(mode, "sequence" | "random") {
                return Err(AuthError::new("INVALID_INPUT"));
            }
            (format!("api/v1/banks/{id}/practice?mode={mode}"), None)
        }
        "favorites" => (format!("api/v1/banks/{id}/favorites"), None),
        "favorite_set" => {
            let question = asset
                .filter(|s| valid(s))
                .ok_or_else(|| AuthError::new("INVALID_INPUT"))?;
            (
                format!("api/v1/banks/{id}/favorites/{question}"),
                Some(fields.ok_or_else(|| AuthError::new("INVALID_INPUT"))?),
            )
        }
        "practice_find" => (
            format!("api/v1/banks/{id}/practice/find"),
            Some(fields.ok_or_else(|| AuthError::new("INVALID_INPUT"))?),
        ),
        "practice_start" => (
            format!("api/v1/banks/{id}/practice"),
            Some(fields.ok_or_else(|| AuthError::new("INVALID_INPUT"))?),
        ),
        "practice_takeover" => (
            format!("api/v1/practice/{id}/takeover"),
            Some(fields.ok_or_else(|| AuthError::new("INVALID_INPUT"))?),
        ),
        "practice_save" => (
            format!("api/v1/practice/{id}/save"),
            Some(fields.ok_or_else(|| AuthError::new("INVALID_INPUT"))?),
        ),
        "questions" => (
            format!("api/v1/banks/{id}/questions?offset={}", offset.unwrap_or(0)),
            None,
        ),
        "bank_evidence" => (format!("api/v1/banks/{id}/evidence"), None),
        "evidence" => (format!("api/v1/imports/{id}/evidence"), None),
        "mapping" => (
            format!("api/v1/imports/{id}/mapping"),
            Some(fields.ok_or_else(|| AuthError::new("INVALID_INPUT"))?),
        ),
        "asset" => {
            let asset = asset
                .filter(|s| valid(s))
                .ok_or_else(|| AuthError::new("INVALID_INPUT"))?;
            (format!("api/v1/banks/{id}/assets/{asset}"), None)
        }
        _ => return Err(AuthError::new("INVALID_INPUT")),
    };
    private_request(&state, &route, body).await
}

async fn private_request(
    state: &AuthState,
    path: &str,
    body: Option<Value>,
) -> Result<Value, AuthError> {
    let session = state.session.lock().await;
    let token = session
        .as_ref()
        .and_then(|record| record["token"].as_str())
        .ok_or_else(|| AuthError::new("UNAUTHORIZED"))?;
    state.request(path, body, Some(token)).await
}

#[tauri::command]
pub async fn import_pick(app: AppHandle) -> Result<Value, AuthError> {
    #[cfg(any(target_os = "android", target_os = "ios"))]
    return app
        .state::<NativeCredentials>()
        .0
        .run_mobile_plugin_async("pickImportDocument", json!({}))
        .await
        .map_err(|_| AuthError::new("UNAVAILABLE"));
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    {
        let _ = app;
        Err(AuthError::new("UNAVAILABLE"))
    }
}

#[tauri::command]
pub async fn import_jobs(state: tauri::State<'_, AuthState>) -> Result<Value, AuthError> {
    private_request(&state, "api/v1/imports", None).await
}

#[tauri::command]
pub async fn import_upload(
    state: tauri::State<'_, AuthState>,
    upload: Value,
) -> Result<Value, AuthError> {
    private_request(&state, "api/v1/imports/upload", Some(upload)).await
}

#[tauri::command]
pub async fn import_cancel(
    state: tauri::State<'_, AuthState>,
    id: String,
) -> Result<Value, AuthError> {
    if id.len() != 32 || !id.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(AuthError::new("INVALID_INPUT"));
    }
    private_request(
        &state,
        &format!("api/v1/imports/{id}/cancel"),
        Some(json!({})),
    )
    .await
}

#[tauri::command]
pub async fn import_retry(
    state: tauri::State<'_, AuthState>,
    id: String,
) -> Result<Value, AuthError> {
    if id.len() != 32 || !id.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(AuthError::new("INVALID_INPUT"));
    }
    private_request(
        &state,
        &format!("api/v1/imports/{id}/retry"),
        Some(json!({})),
    )
    .await
}

#[tauri::command]
pub async fn import_hide(
    state: tauri::State<'_, AuthState>,
    id: String,
) -> Result<Value, AuthError> {
    if id.len() != 32 || !id.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(AuthError::new("INVALID_INPUT"));
    }
    private_request(
        &state,
        &format!("api/v1/imports/{id}/hide"),
        Some(json!({})),
    )
    .await
}

#[tauri::command]
pub async fn auth_logout(
    app: AppHandle,
    state: tauri::State<'_, AuthState>,
) -> Result<(), AuthError> {
    let mut session = state.session.lock().await;
    if let Some(token) = session.as_ref().and_then(|v| v["token"].as_str()) {
        // Failed revocation does not report a successful logout.
        state
            .request("api/v1/auth/logout", Some(json!({})), Some(token))
            .await?;
    }
    secure(&app, "clear", None).await?;
    *session = None;
    Ok(())
}
