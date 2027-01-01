//! Part of `content.rs`, extracted without behavior change (uwuwu#3493).

use super::*;

/// Parses `?mode=grammar_practice&grammar_id=<ulid>` from a raw query string.
///
/// Returns `Some(LessonMode::GrammarPractice)` only when both parameters are
/// present and the grammar id is a valid Ulid. Returns `None` for the normal
/// lesson flow.
///
/// Gated by the `grammar_practice_lesson_mode` feature flag so the wire format
/// can evolve without affecting the default build.
#[cfg(feature = "grammar_practice_lesson_mode")]
pub(super) fn parse_grammar_practice_query(raw_query: &str) -> Option<LessonMode> {
    let stripped = raw_query.trim_start_matches('?');
    let mode = stripped
        .split('&')
        .find_map(|pair| pair.strip_prefix("mode="))?;
    if mode != "grammar_practice" {
        return None;
    }
    let grammar_id_raw = stripped
        .split('&')
        .find_map(|pair| pair.strip_prefix("grammar_id="))?;
    let grammar_rule_id = Ulid::from_string(grammar_id_raw).ok()?;
    Some(LessonMode::GrammarPractice { grammar_rule_id })
}
