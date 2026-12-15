// Adapted from Exameow packages/server/src/main.rs at 17246a5 (Apache-2.0).
// Changed: health plus project-owned account routes; no upstream business
// modules, static-file fallback, permissive CORS, AI configuration or MCP startup.
pub mod auth;
pub mod document;
mod favorites;
mod imports;
mod library;
mod practice;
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
                .route("/api/v1/imports", get(imports::list))
                .route(
                    "/api/v1/imports/upload",
                    post(imports::upload).layer(DefaultBodyLimit::max(14 * 1024 * 1024)),
                )
                .route("/api/v1/imports/{id}/cancel", post(imports::cancel))
                .route("/api/v1/imports/{id}/retry", post(imports::retry))
                .route("/api/v1/imports/{id}/hide", post(imports::hide))
                .route("/api/v1/imports/{id}/mapping", post(document::mapping))
                .route("/api/v1/imports/{id}/evidence", get(document::evidence))
                .route(
                    "/api/v1/banks/{id}/practice",
                    get(practice::latest)
                        .post(practice::start)
                        .layer(DefaultBodyLimit::max(2 * 1024 * 1024)),
                )
                .route(
                    "/api/v1/banks/{id}/practice/find",
                    post(practice::find).layer(DefaultBodyLimit::max(2 * 1024 * 1024)),
                )
                .route(
                    "/api/v1/practice/{id}/save",
                    post(practice::save).layer(DefaultBodyLimit::max(512 * 1024)),
                )
                .route("/api/v1/practice/{id}/takeover", post(practice::takeover))
                .route("/api/v1/practice/{id}/history", get(practice::history))
                .route("/api/v1/banks/{id}/favorites", get(favorites::list))
                .route(
                    "/api/v1/banks/{id}/favorites/{question}",
                    post(favorites::set),
                )
                .route("/api/v1/banks/{id}/questions", get(document::questions))
                .route("/api/v1/banks/{id}/evidence", get(document::bank_evidence))
                .route("/api/v1/banks/{bank_id}/assets/{id}", get(document::asset))
                .route("/api/v1/banks", get(library::list).post(library::create))
                .route("/api/v1/banks/{id}", get(library::detail))
                .route(
                    "/api/v1/banks/{id}/deletion-impact",
                    get(library::deletion_impact),
                )
                .route("/api/v1/banks/{id}/delete", post(library::delete_bank))
                .route(
                    "/api/v1/banks/{id}/originals",
                    post(library::save_original).layer(DefaultBodyLimit::max(10 * 1024 * 1024)),
                )
                .route(
                    "/api/v1/banks/{bank_id}/attachments/{id}",
                    get(library::download),
                )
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
