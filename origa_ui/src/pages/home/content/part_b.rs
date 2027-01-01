//! Part of `content.rs`, extracted without behavior change (uwuwu#3493).

use super::*;

/// Irodori learner? Fetch the Can-do catalog and compute band coverage over
/// the imported lessons. JLPT-only users never hit the network here; a
/// catalog failure just keeps the readiness card hidden.
pub(crate) fn spawn_jft_coverage_fetch(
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
