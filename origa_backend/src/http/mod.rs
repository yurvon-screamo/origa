//! HTTP surface of the backend: for now the health checks; the OAuth pages
//! and the MCP endpoint arrive in the following slices.

mod health;

use crate::learning::LearningStore;
use crate::sessions::ServiceSessions;
use crate::trailbase::TrailBase;
use axum::Router;
use std::sync::Arc;

/// Everything the handlers need.
pub struct AppState {
    pub db: crate::db::Db,
    pub trailbase: TrailBase,
    pub sessions: ServiceSessions,
    pub learning: LearningStore,
    pub oauth: std::sync::Arc<crate::oauth::HostState>,
    pub dictionary_source: crate::dictionary::Source,
}

pub type SharedState = Arc<AppState>;

pub fn shared_state(state: AppState) -> SharedState {
    Arc::new(state)
}

pub fn router(state: SharedState) -> Router {
    let app_origin = state.oauth.app_url.clone();
    Router::new()
        .merge(health::router())
        .merge(crate::oauth::routes::router(&app_origin))
        .merge(crate::oauth::mcp::router())
        .with_state(state)
}
