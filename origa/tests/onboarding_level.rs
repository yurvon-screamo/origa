//! Правило уровня онбординга (uwuwu#3104, UC-3104-5). Механика JLPT под
//! замену, uwuwu#3164: правило собрано в одном месте, чтобы замена его нашла.

// Test code: `unwrap()`/`expect()` are the assertion language of tests (clippy.toml
// exempts `#[test]` bodies; integration tests and their helpers are not `#[cfg(test)]`).
#![allow(clippy::unwrap_used, clippy::expect_used)]
use origa::domain::JapaneseLevel;
use origa::domain::{cumulative_jlpt_levels, jlpt_set_id, jlpt_set_level, onboarding_target_level};

#[test]
fn set_id_round_trips_for_every_level() {
    for level in JapaneseLevel::ALL {
        assert_eq!(jlpt_set_level(&jlpt_set_id(level)), Some(level));
    }
}

#[test]
fn set_id_has_the_well_known_set_form() {
    assert_eq!(jlpt_set_id(JapaneseLevel::N4), "jlpt_n4");
}

#[test]
fn set_level_rejects_other_sets() {
    assert_eq!(jlpt_set_level("minna_n4_1"), None);
    assert_eq!(jlpt_set_level("jlpt_n"), None);
    assert_eq!(jlpt_set_level("jlpt_n9"), None);
}

#[test]
fn cumulative_levels_run_from_n5_to_the_target() {
    assert_eq!(
        cumulative_jlpt_levels(JapaneseLevel::N4),
        vec![JapaneseLevel::N5, JapaneseLevel::N4]
    );
    assert_eq!(
        cumulative_jlpt_levels(JapaneseLevel::N5),
        vec![JapaneseLevel::N5]
    );
    assert_eq!(
        cumulative_jlpt_levels(JapaneseLevel::N1),
        JapaneseLevel::ALL.to_vec()
    );
}

#[test]
fn target_level_prefers_the_selected_level() {
    assert_eq!(
        onboarding_target_level(Some(JapaneseLevel::N3), [JapaneseLevel::N5]),
        JapaneseLevel::N3
    );
    assert_eq!(
        onboarding_target_level(Some(JapaneseLevel::N3), []),
        JapaneseLevel::N3
    );
}

#[test]
fn target_level_falls_back_to_the_highest_selected_set() {
    assert_eq!(
        onboarding_target_level(None, [JapaneseLevel::N5, JapaneseLevel::N4]),
        JapaneseLevel::N4
    );
    assert_eq!(
        onboarding_target_level(None, [JapaneseLevel::N4, JapaneseLevel::N1]),
        JapaneseLevel::N1
    );
}

#[test]
fn target_level_without_selection_and_sets_is_n5() {
    assert_eq!(onboarding_target_level(None, []), JapaneseLevel::N5);
}
