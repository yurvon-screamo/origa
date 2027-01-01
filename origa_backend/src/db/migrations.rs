//! Schema migrations (refinery, embedded into the binary). They run on start
//! under an advisory lock, so a rolling deploy with two containers serializes
//! and the second one sees the applied history. A diverged history is a loud
//! startup failure.

use refinery::embed_migrations;
use std::str::FromStr;

embed_migrations!("migrations");

#[derive(Debug, thiserror::Error)]
pub enum MigrateError {
    #[error("database URL is not valid: {0}")]
    Url(String),
    #[error("migration connection failed: {0}")]
    Connect(String),
    #[error("migration failed: {0}")]
    Apply(String),
}

/// Applies every pending migration to `database_url`.
pub async fn migrate(database_url: &str, lock_key: i64) -> Result<(), MigrateError> {
    let (mut client, runner) = connect_and_lock(database_url, lock_key).await?;
    let report = runner
        .run_async(&mut client)
        .await
        .map_err(|e| MigrateError::Apply(e.to_string()))?;
    tracing::info!(
        applied = report.applied_migrations().len(),
        "migrations applied"
    );
    Ok(())
}

async fn connect_and_lock(
    database_url: &str,
    lock_key: i64,
) -> Result<(tokio_postgres::Client, refinery::Runner), MigrateError> {
    use tokio_postgres::NoTls;
    let config = tokio_postgres::Config::from_str(database_url)
        .map_err(|e| MigrateError::Url(e.to_string()))?;
    let (client, connection) = config
        .connect(NoTls)
        .await
        .map_err(|e| MigrateError::Connect(e.to_string()))?;
    // The driver's background half; it ends when the client is dropped.
    tokio::spawn(async move {
        if let Err(e) = connection.await {
            tracing::error!(error = %e, "migration connection driver stopped");
        }
    });
    client
        .execute("SELECT pg_advisory_lock($1)", &[&lock_key])
        .await
        .map_err(|e| MigrateError::Connect(e.to_string()))?;
    Ok((client, migrations::runner()))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The embedded registry must match the files on disk: a binary built
    /// before a migration was added would silently skip it.
    #[test]
    fn embedded_registry_matches_files_on_disk() {
        let mut on_disk: Vec<u32> =
            std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/migrations"))
                .expect("migrations directory")
                .map(|entry| entry.expect("directory entry").file_name())
                .filter_map(|name| {
                    let name = name.to_string_lossy().to_string();
                    name.split_once("__")
                        .and_then(|(version, _)| version.strip_prefix('V'))
                        .and_then(|version| version.parse().ok())
                })
                .collect();
        on_disk.sort_unstable();
        let mut embedded: Vec<u32> = migrations::runner()
            .get_migrations()
            .iter()
            .map(|m| m.version())
            .collect();
        embedded.sort_unstable();
        assert_eq!(embedded, on_disk);
    }
}
