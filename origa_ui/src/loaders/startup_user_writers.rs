//! Sequential startup writers of the user record (uwuwu#1759).
//!
//! INVARIANT: every startup use case that reads and saves the user record
//! goes through this module, awaited in order. A writer launched with
//! `spawn_local` can save a deck it read before the word-identity cleanup
//! and restore the historical duplicates; one such writer reintroduces the
//! bug the startup pin in `words.feature` catches. Only the read-only
//! duplicate scan may be spawned — it never saves.

use crate::repository::HybridUserRepository;
use origa::use_cases::{
    CleanupWordIdentityUseCase, MigrateCountersForExistingUsersUseCase, MigrateGrammarCardsUseCase,
    SeedReadyPhrasesUseCase,
};

/// Grammar/counter migrations and the word-identity cleanup, before the
/// remaining content phases signal completion.
pub async fn run_before_content(repository: &HybridUserRepository) {
    // One-time v3 grammar card migration (#503 content pass): the
    // corpus swap deletes rules that released clients may still hold
    // cards for. Transfer merge twins onto their survivors, drop the
    // rest — idempotent, so a re-run after any reload is a no-op.
    match MigrateGrammarCardsUseCase::new().execute(repository).await {
        Ok(report) if report.total() > 0 => {
            tracing::info!(?report, "Grammar v3 card migration")
        },
        Ok(_) => {},
        Err(e) => tracing::warn!("Grammar card migration failed: {e}"),
    }

    // Счётные суффиксы для существующих юзеров (issue #415, §8):
    // детект из вокаба, новые карты в пул руки знакомства; идемпотентна.
    if !origa::dictionary::counters::is_counters_loaded() {
        tracing::warn!("🔢 Counters registry not loaded — migration skipped");
    } else {
        match MigrateCountersForExistingUsersUseCase::new(repository)
            .execute()
            .await
        {
            Ok(0) => {},
            Ok(n) => tracing::info!(n, "🔢 Counter cards migrated for existing user"),
            Err(e) => tracing::warn!("Counter migration failed: {e}"),
        }
    }

    // Read-only scan: safe to spawn, unlike the writers above.
    crate::loaders::word_identity_scan::spawn(repository.clone());

    match CleanupWordIdentityUseCase::new(repository).execute().await {
        Ok(report) if report.groups_merged > 0 || report.examples_rebased > 0 => {
            tracing::info!(?report, "Word identity merged");
            // Counters only: no user words leave the device. The event name
            // stays constant, the numbers are tags — one issue, not one per
            // counter triple.
            let merged = report.groups_merged.to_string();
            let rebased = report.examples_rebased.to_string();
            let removed = report.removed.len().to_string();
            crate::sentry::capture_message(
                "word_identity_cleanup",
                &[
                    ("groups_merged", merged.as_str()),
                    ("examples_rebased", rebased.as_str()),
                    ("removed", removed.as_str()),
                ],
            );
        },
        Ok(_) => {},
        Err(e) => tracing::warn!("Word identity cleanup failed: {e}"),
    }
}

/// Last writer of the chain, after the content phases have loaded.
pub async fn run_seeder(repository: &HybridUserRepository) {
    if let Err(e) = SeedReadyPhrasesUseCase::new(repository).execute().await {
        tracing::warn!("Failed to seed ready phrases: {e}");
    }
}
