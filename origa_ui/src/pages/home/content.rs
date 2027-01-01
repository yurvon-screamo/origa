use super::AccuracyChartCard;
use super::content_sync::{
    handle_home_sync_error, run_sync, show_sync_success_toast, show_sync_toast,
};
use super::{
    ActivityChart, ActivityDataPoint, CompletionForecast, JftReadinessCard, JlptProgressCard,
    JlptSkeleton, RecentlyStudiedItem, StatsSection, StudiedTodayList, TodayOverview,
    TodayOverviewCard, WelcomeCard, compute_30day_chart_data, compute_completion_forecast,
    compute_new_cards_horizon, compute_studied_today, compute_today_overview,
};
use crate::i18n::use_i18n;
use crate::loaders::JftCandoLoaderImpl;
use crate::repository::{HybridUserRepository, get_last_sync_time, set_last_sync_time};
use crate::store::AuthStore;
use crate::store::ConnectivityStore;
use crate::store::lesson_handoff::{
    POLL_DEADLINE_MS, POLL_STEP_MS, clear_handoff, has_handoff, take_handoff,
};
use crate::ui_components::{ToastContainer, ToastData};
use crate::utils::display_name::display_name_for;
use chrono::Utc;
use leptos::prelude::*;
use leptos::task::spawn_local;
use origa::domain::JftCoverage;
use origa::domain::JlptProgress;
use origa::domain::NativeLanguage;
use origa::domain::NewCardsHorizon;
use origa::domain::insights::{AccuracySeries, compute_daily_accuracy};
use origa::domain::local_day;
use origa::domain::recalculate_jlpt_progress_if_loaded;
use origa::traits::UserRepository;

use std::collections::HashSet;
#[allow(unused_imports, wildcard_imports)]
pub use self::part_a::*;
#[allow(unused_imports, wildcard_imports)]
use self::part_b::*;
#[allow(unused_imports, wildcard_imports)]
use self::part_c::*;
#[allow(unused_imports)]
mod part_c;

#[allow(unused_imports)]
mod part_b;

#[allow(unused_imports)]
mod part_a;


#[cfg(test)]
mod tests {
    use super::*;
    use rstest::rstest;

    #[test]
    fn is_sync_fresh_within_window_is_true() {
        assert!(is_sync_fresh(Some(0)));
        assert!(is_sync_fresh(Some(SYNC_FRESH_WINDOW_MS - 1)));
    }

    #[test]
    fn is_sync_fresh_at_or_past_window_is_false() {
        assert!(!is_sync_fresh(Some(SYNC_FRESH_WINDOW_MS)));
        assert!(!is_sync_fresh(Some(SYNC_FRESH_WINDOW_MS + 60_000)));
    }

    #[test]
    fn is_sync_fresh_without_a_previous_sync_is_false() {
        assert!(!is_sync_fresh(None), "no stamp must never suppress a sync");
    }

    #[test]
    fn init_paint_is_blocked_only_by_a_sync_paint() {
        assert!(init_should_apply(StatsPainter::None));
        assert!(init_should_apply(StatsPainter::Init));
        assert!(
            !init_should_apply(StatsPainter::Sync),
            "a late init read must not overwrite fresher sync-painted stats"
        );
    }

    #[rstest]
    #[case::no_imports(HashSet::new(), false)]
    #[case::jlpt_only(HashSet::from(["jlpt_n5".to_string(), "migii_n5_1".to_string()]), false)]
    #[case::irodori_present(HashSet::from(["irodori_nyuumon_01".to_string()]), true)]
    #[case::irodori_among_others(
        HashSet::from(["jlpt_n4".to_string(), "irodori_shokyuu2_18".to_string()]),
        true
    )]
    fn irodori_imports_are_detected_only_for_irodori_sets(
        #[case] imported: HashSet<String>,
        #[case] expected: bool,
    ) {
        assert_eq!(
            has_irodori_imports(&imported),
            expected,
            "imported: {imported:?}"
        );
    }
}

/// A sync that succeeded less than this window ago suppresses the home
/// mount's sync entirely (zero requests): the lesson-complete screen (or a
/// previous mount) just finished one. A local change inside the window is
/// not lost — the dirty flag defers its push to the next sync trigger
/// outside the window (next mount, connectivity flip, lesson end).
pub(crate) const SYNC_FRESH_WINDOW_MS: u64 = 30_000;

/// Whether a completed sync is recent enough to skip the home mount's own.
/// Pure decision core of the freshness gate.
fn is_sync_fresh(ms_since_last_sync: Option<u64>) -> bool {
    ms_since_last_sync.is_some_and(|ago| ago < SYNC_FRESH_WINDOW_MS)
}

/// Which component painted the home stats most recently. A sync-passed
/// snapshot is strictly fresher than an init-passed one (it is read after
/// the merge), so a slow init read finishing late must not overwrite it.
#[derive(Clone, Copy, PartialEq, Eq)]
enum StatsPainter {
    None,
    Init,
    Sync,
}

/// Init may paint only when the sync has not painted yet. `Init` re-applies
/// (impossible in practice — init runs once per mount) stays allowed.
fn init_should_apply(painted_by: StatsPainter) -> bool {
    !matches!(painted_by, StatsPainter::Sync)
}


/// Whether any imported set belongs to the Irodori/JFT track. Users without
/// Irodori imports never trigger the readiness-card fetch: the card stays
/// hidden and no CDN request is made.
fn has_irodori_imports(imported_sets: &HashSet<String>) -> bool {
    imported_sets.iter().any(|id| id.starts_with("irodori_"))
}


