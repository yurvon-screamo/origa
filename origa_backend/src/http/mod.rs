//! HTTP surface of the backend: for now the health checks; the OAuth pages
//! and the MCP endpoint arrive in the following slices.

mod health;

use crate::db::Db;
use axum::Router;
use std::sync::Arc;

/// Everything the handlers need.
pub struct AppState {
    pub db: Db,
}

pub type SharedState = Arc<AppState>;

pub fn shared_state(db: Db) -> SharedState {
    Arc::new(AppState { db })
}

pub fn router(state: SharedState) -> Router {
    Router::new().merge(health::router()).with_state(state)
}
