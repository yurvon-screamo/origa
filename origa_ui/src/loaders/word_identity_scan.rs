//! Startup duplicate scan (uwuwu#1463) and idempotent cleanup (uwuwu#1759).

use leptos::task::spawn_local;

use crate::repository::HybridUserRepository;

pub fn spawn(repository: HybridUserRepository) {
    spawn_local(async move {
        match origa::use_cases::ScanWordIdentityUseCase::new(&repository)
            .execute()
            .await
        {
            Ok(report) if report.duplicate_cards() > 0 => {
                let groups: Vec<(String, Vec<String>)> = report
                    .groups
                    .iter()
                    .map(|group| {
                        (
                            group.key.clone(),
                            group
                                .members
                                .iter()
                                .map(|member| member.card_id.to_string())
                                .collect(),
                        )
                    })
                    .collect();
                tracing::info!(
                    groups = report.group_count(),
                    duplicates = report.duplicate_cards(),
                    ?groups,
                    "Duplicate vocabulary groups in deck"
                );
            },
            Ok(_) => {},
            Err(e) => tracing::warn!("Duplicate card scan failed: {e}"),
        }
    });
}

/// Idempotent cleanup of historical alias duplicates. Local `save` only:
/// delivery to the server happens at the gated sync checkpoint.
pub fn spawn_cleanup(repository: HybridUserRepository) {
    spawn_local(async move {
        match origa::use_cases::CleanupWordIdentityUseCase::new(&repository)
            .execute()
            .await
        {
            Ok(report) if report.groups_merged > 0 || report.examples_rebased > 0 => {
                tracing::info!(?report, "Word identity merged")
            },
            Ok(_) => {},
            Err(e) => tracing::warn!("Word identity cleanup failed: {e}"),
        }
    });
}
