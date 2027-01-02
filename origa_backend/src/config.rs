//! Process configuration from environment variables. An empty value counts as
//! unset (ADR-024), the same rule the client build scripts follow.

use std::fmt;

/// Everything the backend needs to start. Secrets are read once and never
/// logged: the `Debug` impl masks them.
#[derive(Clone)]
pub struct Config {
    pub listen_addr: String,
    pub database_url: String,
    pub api_url: String,
    /// Public origin of the application UI (login and consent screens,
    /// task origa#3581). No trailing slash.
    pub app_url: String,
    pub trailbase_url: String,
    /// Service account for the backend's own TrailBase session
    /// (task origa#3581 round 2): the learning tools act through it,
    /// filtered by the OAuth subject of the caller.
    pub trailbase_service_email: Option<String>,
    pub trailbase_service_password: Option<String>,
    pub cdn_base_url: String,
    pub cdn_dir: Option<String>,
    pub secret_key: String,
    pub token_pepper: String,
    /// Umami website id of the MCP surface (task origa#3593). Empty or
    /// unset disables server-side analytics sending; the log line is
    /// still written. The id is public, not a secret.
    pub mcp_umami_website_id: Option<String>,
    /// Umami origin the backend posts events to.
    pub mcp_umami_base_url: String,
    /// Marks every emitted event `data.probe=true` (local live runs
    /// against the production Umami, task origa#3593). Never set in prod.
    pub mcp_umami_probe: bool,
    /// Advisory lock key for the migration session (uwuwu-server pattern).
    pub migration_lock_key: i64,
}

#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("environment variable {0} is required and empty")]
    Missing(&'static str),
    #[error("environment variable {0} is not valid UTF-8")]
    NotUtf8(&'static str),
    #[error("environment variable {0} must be an http(s) URL, got {1}")]
    InvalidValue(&'static str, String),
}

impl fmt::Debug for Config {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Config")
            .field("listen_addr", &self.listen_addr)
            .field("database_url", &"<set>")
            .field("api_url", &self.api_url)
            .field("app_url", &self.app_url)
            .field("trailbase_url", &self.trailbase_url)
            .field(
                "trailbase_service_email",
                &self.trailbase_service_email.as_deref(),
            )
            .field(
                "trailbase_service_password",
                &self.trailbase_service_password.as_ref().map(|_| "<set>"),
            )
            .field("cdn_base_url", &self.cdn_base_url)
            .field("cdn_dir", &self.cdn_dir)
            .field("secret_key", &secret_state(&self.secret_key))
            .field("token_pepper", &secret_state(&self.token_pepper))
            .field("mcp_umami_website_id", &self.mcp_umami_website_id)
            .field("mcp_umami_base_url", &self.mcp_umami_base_url)
            .field("mcp_umami_probe", &self.mcp_umami_probe)
            .finish_non_exhaustive()
    }
}

fn secret_state(value: &str) -> &'static str {
    if value.is_empty() { "empty" } else { "set" }
}

/// Reads one variable; an empty value counts as unset.
fn read_env(name: &'static str) -> Result<Option<String>, ConfigError> {
    match std::env::var_os(name) {
        None => Ok(None),
        Some(raw) => raw
            .into_string()
            .map(|value| (!value.is_empty()).then_some(value))
            .map_err(|_| ConfigError::NotUtf8(name)),
    }
}

fn required(name: &'static str) -> Result<String, ConfigError> {
    read_env(name)?.ok_or(ConfigError::Missing(name))
}

impl Config {
    pub fn listen_addr(&self) -> &str {
        &self.listen_addr
    }

    pub fn secret_key(&self) -> &str {
        &self.secret_key
    }

    pub fn cdn_base_url(&self) -> &str {
        &self.cdn_base_url
    }

    pub fn cdn_dir(&self) -> Option<&str> {
        self.cdn_dir.as_deref()
    }

    pub fn api_url(&self) -> &str {
        &self.api_url
    }

    /// The application UI origin without a trailing slash.
    pub fn app_url(&self) -> &str {
        self.app_url.trim_end_matches('/')
    }

    /// Canonical MCP resource identifier: tokens are bound to it (RFC 8707).
    pub fn mcp_resource(&self) -> String {
        format!("{}/mcp", self.api_url.trim_end_matches('/'))
    }

    pub fn trailbase_url(&self) -> &str {
        &self.trailbase_url
    }

    pub fn trailbase_service_email(&self) -> Option<&str> {
        self.trailbase_service_email.as_deref()
    }

    pub fn trailbase_service_password(&self) -> Option<&str> {
        self.trailbase_service_password.as_deref()
    }

    pub fn from_env() -> Result<Self, ConfigError> {
        Ok(Self {
            listen_addr: read_env("ORIGA_LISTEN_ADDR")?
                .unwrap_or_else(|| "127.0.0.1:8787".to_string()),
            database_url: required("DATABASE_URL")?,
            api_url: required("ORIGA_API_URL")?,
            app_url: match read_env("ORIGA_APP_URL")? {
                Some(value) if value.starts_with("https://") || value.starts_with("http://") => {
                    value
                },
                // A set-but-malformed origin is a startup error, never a
                // silent redirect of browsers to the production login
                // (review ux#3581 round 2).
                Some(value) => return Err(ConfigError::InvalidValue("ORIGA_APP_URL", value)),
                None => "https://app.origa.jp".to_string(),
            },
            trailbase_url: required("TRAILBASE_URL")?,
            trailbase_service_email: read_env("TRAILBASE_SERVICE_EMAIL")?,
            trailbase_service_password: read_env("TRAILBASE_SERVICE_PASSWORD")?,
            cdn_base_url: required("ORIGA_CDN_BASE_URL")?,
            cdn_dir: read_env("ORIGA_CDN_DIR")?,
            secret_key: required("SECRET_KEY")?,
            token_pepper: required("TOKEN_PEPPER")?,
            mcp_umami_website_id: read_env("MCP_UMAMI_WEBSITE_ID")?,
            mcp_umami_base_url: read_env("MCP_UMAMI_BASE_URL")?
                .unwrap_or_else(|| "https://umami.origa.jp".to_string())
                .trim_end_matches('/')
                .to_string(),
            mcp_umami_probe: read_env("MCP_UMAMI_PROBE")?.is_some(),
            migration_lock_key: 7_316_500_001,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debug_masks_secrets() {
        let config = Config {
            listen_addr: String::new(),
            database_url: String::new(),
            api_url: String::new(),
            app_url: String::new(),
            trailbase_url: String::new(),
            trailbase_service_email: None,
            trailbase_service_password: None,
            cdn_base_url: String::new(),
            cdn_dir: None,
            secret_key: "super-secret".into(),
            token_pepper: String::new(),
            mcp_umami_website_id: Some("site".into()),
            mcp_umami_base_url: "https://umami.origa.jp".into(),
            mcp_umami_probe: false,
            migration_lock_key: 1,
        };
        let rendered = format!("{config:?}");
        assert!(!rendered.contains("super-secret"));
        assert!(rendered.contains("\"set\""));
        assert!(rendered.contains("\"empty\""));
    }
}
