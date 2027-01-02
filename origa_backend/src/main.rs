//! `origa-backend`: the Origa backend service binary (task origa#3165).

use origa_backend::{config, db, http, learning, oauth, sessions, trailbase};

#[tokio::main]
async fn main() {
    if let Err(e) = run().await {
        eprintln!("origa-backend: {e}");
        let mut source = std::error::Error::source(e.as_ref());
        while let Some(cause) = source {
            eprintln!("origa-backend: caused by: {cause}");
            source = cause.source();
        }
        std::process::exit(1);
    }
}

async fn run() -> Result<(), Box<dyn std::error::Error>> {
    init_tracing();
    let config = config::Config::from_env()?;
    tracing::info!(?config, "starting origa-backend");
    db::migrations::migrate(&config.database_url, config.migration_lock_key).await?;
    let db = db::Db::new(db::pool(&config.database_url)?);
    let source =
        origa_backend::dictionary::Source::from_env(config.cdn_dir(), config.cdn_base_url());
    origa_backend::dictionary::load(&source).await?;
    let upstream = trailbase::TrailBase::new(config.trailbase_url());
    let session_store = sessions::ServiceSessions::new(
        upstream.clone(),
        config.trailbase_service_email().map(str::to_string),
        config.trailbase_service_password().map(str::to_string),
    );
    let host = oauth::build(&config, &db, upstream.clone()).await?;
    let state = http::AppState {
        db,
        trailbase: upstream,
        sessions: session_store.clone(),
        oauth: host,
        dictionary_source: source,
        learning: learning::LearningStore::new(
            trailbase::TrailBase::new(config.trailbase_url()),
            session_store,
        ),
    };
    serve(config, http::shared_state(state)).await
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

async fn serve(
    config: config::Config,
    state: http::SharedState,
) -> Result<(), Box<dyn std::error::Error>> {
    let listener = tokio::net::TcpListener::bind(config.listen_addr()).await?;
    tracing::info!(addr = %config.listen_addr(), "listening");
    axum::serve(listener, http::router(state))
        .with_graceful_shutdown(shutdown_signal())
        .await?;
    Ok(())
}

async fn shutdown_signal() {
    if tokio::signal::ctrl_c().await.is_err() {
        // No ctrl-c handler (not a TTY): serve until the process is killed.
        tracing::warn!("ctrl-c handler unavailable; shutdown only by signal kill");
        std::future::pending::<()>().await;
    }
}
