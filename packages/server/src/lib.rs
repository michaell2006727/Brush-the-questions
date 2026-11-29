// Adapted from Exameow packages/server/src/main.rs at 17246a5 (Apache-2.0).
// Changed: allowlist only a public health route. No upstream business modules,
// static-file fallback, permissive CORS, AI configuration or MCP startup.
use axum::{http::StatusCode, routing::get, Json, Router};
use serde::Serialize;

#[derive(Serialize)]
struct Health {
    status: &'static str,
    version: &'static str,
    api_version: u32,
}

pub fn router() -> Router {
    Router::new()
        .route("/api/v1/health", get(health))
        .fallback(|| async { StatusCode::NOT_FOUND })
}

async fn health() -> Json<Health> {
    Json(Health {
        status: "ok",
        version: env!("CARGO_PKG_VERSION"),
        api_version: 1,
    })
}
