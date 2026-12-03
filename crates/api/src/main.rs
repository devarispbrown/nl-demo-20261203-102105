//! Serves the telemetry API on 127.0.0.1:8088 (override with API_ADDR).

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    // RUST_LOG controls verbosity (EnvFilter); logs are JSON lines.
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .json()
        .init();
    let addr = std::env::var("API_ADDR").unwrap_or_else(|_| "127.0.0.1:8088".to_string());
    let listener = tokio::net::TcpListener::bind(&addr).await?;
    tracing::info!(%addr, "listening");
    axum::serve(listener, api::router(api::AppState::default())).await?;
    Ok(())
}
