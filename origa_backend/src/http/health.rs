//! Liveness and readiness.

use super::SharedState;
use axum::Router;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::IntoResponse;
use axum::routing::get;

pub fn router() -> Router<SharedState> {
    Router::new()
        .route("/healthz", get(liveness))
        .route("/readyz", get(readiness))
}

async fn liveness() -> impl IntoResponse {
    StatusCode::OK
}

/// Ready when the database answers; the dictionary load joins in slice 2.
async fn readiness(State(state): State<SharedState>) -> impl IntoResponse {
    match state.db.ping().await {
        Ok(()) => StatusCode::OK,
        Err(e) => {
            tracing::warn!(error = %e, "readiness: database ping failed");
            StatusCode::SERVICE_UNAVAILABLE
        },
    }
}
