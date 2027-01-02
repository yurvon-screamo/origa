//! Irodori/JFT readiness fetch: only for users with Irodori
//! imports; a catalog failure just keeps the readiness card hidden.

use std::collections::HashSet;

use leptos::prelude::*;
use leptos::task::spawn_local;
use origa::domain::JftCoverage;

use super::home_sync_state::has_irodori_imports;
use crate::loaders::JftCandoLoaderImpl;

/// Irodori learner? Fetch the Can-do catalog and compute band coverage over
/// the imported lessons. JLPT-only users never hit the network here; a
/// catalog failure just keeps the readiness card hidden.
pub(super) fn spawn_jft_coverage_fetch(
    imported_sets: HashSet<String>,
    jft_coverage: RwSignal<Option<JftCoverage>>,
    disposed: StoredValue<()>,
) {
    if !has_irodori_imports(&imported_sets) {
        return;
    }
    spawn_local(async move {
        match JftCandoLoaderImpl::new().load().await {
            Ok(catalog) => {
                if disposed.is_disposed() {
                    return;
                }
                jft_coverage.set(Some(catalog.coverage(&imported_sets)));
            },
            Err(e) => {
                tracing::warn!("JFT readiness catalog unavailable, card hidden: {e}");
            },
        }
    });
}
