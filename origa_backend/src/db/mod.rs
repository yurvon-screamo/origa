//! PostgreSQL access: the connection pool and migrations.

pub mod migrations;

use std::sync::Arc;

#[derive(Debug, thiserror::Error)]
pub enum DbError {
    #[error("pool configuration is not valid: {0}")]
    Config(String),
    #[error("database connection failed: {0}")]
    Connect(String),
    #[error("database query failed: {0}")]
    Query(String),
}

pub type Pool = deadpool_postgres::Pool;

/// Opens the pool by DSN. No TLS: the connection goes over the private
/// Railway network; a TLS URL fails loudly on the first query.
pub fn pool(database_url: &str) -> Result<Pool, DbError> {
    use deadpool_postgres::Runtime;
    let mut config = deadpool_postgres::Config::new();
    config.url = Some(database_url.to_string());
    config.application_name = Some("origa-backend".to_string());
    config.connect_timeout = Some(std::time::Duration::from_secs(10));
    let pool = config
        .builder(tokio_postgres::NoTls)
        .map_err(|e| DbError::Config(e.to_string()))?
        .max_size(10)
        // Without a wait timeout pool exhaustion hangs every authenticated
        // path silently; the timeout turns it into a loud error.
        .wait_timeout(Some(std::time::Duration::from_secs(15)))
        .runtime(Runtime::Tokio1)
        .build()
        .map_err(|e| DbError::Config(e.to_string()))?;
    Ok(pool)
}

/// Database handle shared by the HTTP layer.
#[derive(Clone)]
pub struct Db {
    pool: Arc<Pool>,
}

impl Db {
    pub fn new(pool: Pool) -> Self {
        Self {
            pool: Arc::new(pool),
        }
    }

    pub fn pool(&self) -> &Pool {
        &self.pool
    }

    /// One round trip; used by the health check.
    pub async fn ping(&self) -> Result<(), DbError> {
        let client = self
            .pool
            .get()
            .await
            .map_err(|e| DbError::Connect(e.to_string()))?;
        client
            .simple_query("SELECT 1")
            .await
            .map_err(|e| DbError::Query(e.to_string()))?;
        Ok(())
    }
}
