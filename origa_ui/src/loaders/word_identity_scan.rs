//! Startup read-only duplicate scan (uwuwu#1463, uwuwu#1759). Cleanup is a
//! separate awaited writer in `loaders::startup_user_writers`.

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
