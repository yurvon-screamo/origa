//! The OAuth 2.1 authorization server host (task origa#3165, slice 3):
//! `oauth-as` with Postgres-persisted clients and consents, the TrailBase
//! login behind one door, and the consent screen.

pub mod lang;
pub mod mcp;
pub mod routes;
pub mod sessions;
pub mod store;

use crate::config::Config;
use crate::db::Db;
use crate::trailbase::TrailBase;
use oauth_as::http::ApprovalDecision;
use oauth_as::http::AuthorizationService;
use oauth_as::server::SystemClock;
use oauth_as::{AuthorizationServer, GrantType, RegistrationConfig, ScopeSet, ServerConfig};
use std::sync::Arc;

pub type Service = AuthorizationService<store::PgStorage, SystemClock>;

/// Scopes a chat-bot token may carry.
pub const SCOPES: [&str; 3] = ["read", "review", "write"];

/// Host state of the OAuth routes.
pub struct HostState {
    pub service: Service,
    /// Names of the registered clients by id, for the consent page.
    pub client_names:
        std::sync::Mutex<std::collections::HashMap<String, (std::time::Instant, String)>>,
    /// Dynamic registrations in the last minute, by client IP (abuse bound).
    pub register_hits: std::sync::Mutex<std::collections::HashMap<String, Vec<std::time::Instant>>>,
    pub server: Arc<AuthorizationServer<store::PgStorage, SystemClock>>,
    pub sessions: Arc<sessions::Sessions>,
    pub trailbase: TrailBase,
    /// Public base URL of this service, no trailing slash.
    pub issuer: String,
    /// Public origin of the application UI (login and consent screens),
    /// no trailing slash.
    pub app_url: String,
    /// MCP analytics: the log line plus the Umami worker (task origa#3593).
    pub analytics: crate::analytics::Analytics,
}

pub async fn build(
    config: &Config,
    db: &Db,
    trailbase: TrailBase,
) -> Result<Arc<HostState>, String> {
    let issuer = config.api_url().trim_end_matches('/').to_string();
    let storage = store::PgStorage::open(db, crate::secrets::Cipher::new(config.secret_key()))
        .await
        .map_err(|e| format!("oauth storage: {e}"))?;
    let mut server_config = ServerConfig::new(issuer.clone(), format!("{issuer}/device"));
    let mut registration = RegistrationConfig::new();
    registration.allowed_grant_types = vec![GrantType::AuthorizationCode, GrantType::RefreshToken];
    registration.allowed_scopes = ScopeSet::from_tokens(SCOPES.iter().copied())
        .map_err(|e| format!("oauth scopes do not parse: {e:?}"))?;
    registration.management_enabled = false;
    server_config.registration = Some(Box::new(registration));
    server_config.scopes_supported = Some(SCOPES.iter().map(|s| s.to_string()).collect());
    server_config.allowed_resources =
        Some(vec![config.mcp_resource().into_boxed_str()].into_boxed_slice());
    // The library default authorization-code TTL is 60 seconds; a manual
    // consent round trip (the user reads the consent screen, the chat
    // exchanges the code when it wakes up) routinely exceeds it and the
    // exchange dies with invalid_grant (task origa#3581, C0a/C5). 600
    // seconds is the RFC 6749 ceiling for authorization codes.
    server_config.authorization_code_ttl = std::time::Duration::from_secs(600);
    let server = Arc::new(
        AuthorizationServer::new(server_config, storage)
            .with_registration_policy(Box::new(OpenRegistration)),
    );
    let sessions = Arc::new(sessions::Sessions::new());
    let host_for_subject = sessions.clone();
    // The host is built after the service that refers to it: the resolver
    // reads it through this slot.
    let host_slot: Arc<std::sync::OnceLock<Arc<HostState>>> = Arc::default();
    let slot_for_approval = Arc::clone(&host_slot);
    let service = oauth_as::http::ServiceBuilder::new(server.clone())
        .with_subject_resolver(move |headers| {
            let sid = sessions::cookie(headers, sessions::SESSION_COOKIE)?;
            host_for_subject.subject(&sid)
        })
        .with_approval_resolver(move |request| match slot_for_approval.get() {
            Some(host) => routes::approval_decision(host, request),
            None => ApprovalDecision::Deny,
        })
        .build()
        .map_err(|e| format!("oauth service: {e:?}"))?;
    spawn_sweeper(server.clone());
    let host = Arc::new(HostState {
        service,
        register_hits: std::sync::Mutex::new(std::collections::HashMap::new()),
        client_names: std::sync::Mutex::new(std::collections::HashMap::new()),
        server: server.clone(),
        sessions,
        trailbase,
        issuer,
        app_url: config.app_url().to_string(),
        analytics: crate::analytics::Analytics::from_config(config),
    });
    let _ = host_slot.set(Arc::clone(&host));
    Ok(host)
}

/// Open dynamic registration: chat bots register themselves, and the
/// redirect URIs are exact-match checked afterwards. The `/register`
/// limiter in the passthrough bounds abuse.
struct OpenRegistration;

impl oauth_as::RegistrationPolicy for OpenRegistration {
    fn authorize(
        &self,
        _attempt: &oauth_as::RegistrationAttempt<'_>,
    ) -> oauth_as::RegistrationDecision {
        oauth_as::RegistrationDecision::Allow
    }
}

/// Periodic sweep of expired codes and tokens: the in-process image and
/// the sealed rows in Postgres go together.
fn spawn_sweeper(server: Arc<AuthorizationServer<store::PgStorage, SystemClock>>) {
    tokio::spawn(async move {
        let mut ticker = tokio::time::interval(std::time::Duration::from_secs(60));
        loop {
            ticker.tick().await;
            let now = std::time::SystemTime::now();
            if let Err(e) = oauth_as::Storage::sweep_expired(server.store(), now).await {
                tracing::warn!(error = %e, "oauth sweep failed, retrying in a minute");
            }
        }
    });
}
