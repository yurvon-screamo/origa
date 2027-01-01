//! Part of `mod.rs`, extracted without behavior change (uwuwu#3493).

use super::*;

/// Collects the surface form of every vocabulary card whose memory state
/// qualifies as known. `include_in_progress` widens the predicate to also
/// accept in-progress cards (soft filter used by tail-phrase eligibility and
/// phrase seeding); pass `false` for the strict known-only view.
pub(crate) fn collect_known_vocabulary_words<'a, I>(
    cards: I,
    include_in_progress: bool,
) -> HashSet<String>
where
    I: IntoIterator<Item = &'a StudyCard>,
{
    cards
        .into_iter()
        .filter_map(|sc| match sc.card() {
            Card::Vocabulary(vocab) => {
                let known = sc.memory().is_known_card()
                    || (include_in_progress && sc.memory().is_in_progress());
                known.then(|| vocab.word().text().to_string())
            },
            _ => None,
        })
        .collect()
}
