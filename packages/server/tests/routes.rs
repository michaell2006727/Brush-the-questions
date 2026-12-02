use axum::{body::Body, http::Request};
use http_body_util::BodyExt;
use tower::ServiceExt;

#[tokio::test]
async fn health_is_public_but_only_exposes_version_and_readiness() {
    let response = brush_server::router()
        .oneshot(
            Request::builder()
                .uri("/api/v1/health")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), 200);
    assert!(response
        .headers()
        .get("access-control-allow-origin")
        .is_none());
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    let body: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(
        body,
        serde_json::json!({
            "status": "ok", "version": env!("CARGO_PKG_VERSION"), "api_version": 1
        })
    );
}

#[tokio::test]
async fn excluded_upstream_and_unimplemented_private_routes_are_not_mounted() {
    let paths = [
        "/api/models",
        "/api/generate",
        "/api/answer",
        "/api/judge",
        "/api/explain",
        "/api/search",
        "/api/fetch",
        "/api/chat",
        "/api/export",
        "/api/export/xlsx",
        "/api/config/save",
        "/api/config/load",
        "/api/config/server",
        "/api/exam/publish",
        "/api/exam/code/test",
        "/api/exam/code/test/media/image",
        "/api/exam/code/test/submit",
        "/api/exam/code/test/results",
        "/api/exam/code/test/report",
        "/api/exam/admin/reports",
        "/api/exam/admin/code/test",
        "/api/exam/admin/code/test/restore",
        "/api/exam/admin/token",
        "/mcp",
        "/mcp/ws",
        "/sse",
        "/api/v1/banks",
        "/api/v1/imports",
        "/uploads/private.pdf",
        "/api/v1/generate",
        "/api/v1/chat",
        "/api/v1/config",
        "/",
    ];
    for path in paths {
        for method in ["GET", "POST", "PUT", "PATCH", "DELETE", "OPTIONS"] {
            let response = brush_server::router()
                .oneshot(
                    Request::builder()
                        .method(method)
                        .uri(path)
                        .body(Body::from(r#"{"api_key":"test-only"}"#))
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(response.status(), 404, "{method} {path}");
        }
    }
}

#[tokio::test]
async fn health_does_not_accept_writes() {
    let response = brush_server::router()
        .oneshot(Request::post("/api/v1/health").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(response.status(), 405);
}
