// Adapted from Exameow packages/server/src/main.rs at 17246a5 (Apache-2.0).
// Changed: health plus project-owned account routes; no upstream business
// modules, static-file fallback, permissive CORS, AI configuration or MCP startup.
pub mod auth;
use axum::{
    extract::DefaultBodyLimit,
    http::{header, StatusCode},
    routing::{get, post},
    Json, Router,
};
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

pub fn authenticated_app(store: auth::AuthStore) -> Router {
    router()
        .merge(
            Router::new()
                .route("/api/v1/auth/register", post(auth::register))
                .route("/api/v1/auth/login", post(auth::login))
                .route("/api/v1/auth/me", get(auth::current))
                .route("/api/v1/auth/logout", post(auth::logout))
                .with_state(store),
        )
        .layer(DefaultBodyLimit::max(4096))
        .layer(axum::middleware::map_response(
            |mut response: axum::response::Response| async move {
                response
                    .headers_mut()
                    .insert(header::CACHE_CONTROL, "no-store".parse().unwrap());
                response
                    .headers_mut()
                    .insert("x-content-type-options", "nosniff".parse().unwrap());
                response
            },
        ))
}

async fn health() -> Json<Health> {
    Json(Health {
        status: "ok",
        version: env!("CARGO_PKG_VERSION"),
        api_version: 1,
    })
}
