use std::net::SocketAddr;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // This development skeleton is loopback-only unless an operator opts in.
    let address: SocketAddr = std::env::var("BRUSH_LISTEN")
        .unwrap_or_else(|_| "127.0.0.1:3000".into())
        .parse()?;
    let listener = tokio::net::TcpListener::bind(address).await?;
    let data_dir = std::env::var("BRUSH_DATA_DIR").unwrap_or_else(|_| "data".into());
    std::fs::create_dir_all(&data_dir)?;
    let store =
        brush_server::auth::AuthStore::open(std::path::Path::new(&data_dir).join("auth.sqlite"))?;
    brush_server::document::start(store.clone());
    println!("Brush server listening on {}", listener.local_addr()?);
    axum::serve(
        listener,
        brush_server::authenticated_app(store).into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(async {
        let _ = tokio::signal::ctrl_c().await;
    })
    .await?;
    Ok(())
}
