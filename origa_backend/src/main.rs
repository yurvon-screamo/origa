//! `origa-backend`: the Origa backend service. One binary, one deploy: the
//! OAuth 2.1 authorization server in front of the TrailBase login and the MCP
//! endpoint for AI chat bots (task origa#3165).

mod config;
mod db;
mod http;

use crate::config::Config;

#[tokio::main]
async fn main() {
    if let Err(e) = run().await {
        eprintln!("origa-backend: {e}");
        std::process::exit(1);
    }
}

async fn run() -> Result<(), Box<dyn std::error::Error>> {
    init_tracing();
    let config = Config::from_env()?;
    tracing::info!(?config, "starting origa-backend");
    db::migrations::migrate(&config.database_url, config.migration_lock_key).await?;
    let state = http::shared_state(db::Db::new(db::pool(&config.database_url)?));
    serve(config, state).await
}

fn init_tracing() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .json()
        .init();
}

async fn serve(config: Config, state: http::SharedState) -> Result<(), Box<dyn std::error::Error>> {
    let listener = tokio::net::TcpListener::bind(&config.listen_addr).await?;
    tracing::info!(addr = %config.listen_addr, "listening");
    axum::serve(listener, http::router(state))
        .with_graceful_shutdown(shutdown_signal())
        .await?;
    Ok(())
}

async fn shutdown_signal() {
    tokio::signal::ctrl_c()
        .await
        .expect("ctrl-c handler installs once at startup");
}
