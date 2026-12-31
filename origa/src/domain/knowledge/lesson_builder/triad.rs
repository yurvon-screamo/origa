//! Kanji triad expansion (uwuwu #3447, US-1): a kanji review slot
//! (meaning quiz) grows the word-reading and constructor steps around
//! it. This pass runs LAST in the lesson pipeline — interleave and
//! spacing would otherwise separate the steps. Steps that cannot be
//! generated (no aligned word, no structure record) are simply absent:
//! the group then has two steps, or one.

use std::collections::HashSet;

use ulid::Ulid;

use super::super::lesson::view_generator::generation;
use super::super::lesson::{LessonCard, LessonCardView, LessonData, LessonRandomizer};
use super::KnowledgeSet;
use crate::domain::NativeLanguage;

/// Deterministic slot id for triad step `step` of a card: the card id
/// with the low byte tagged, so seeded builds stay seeded.
fn triad_slot_id(card_id: Ulid, step: u8) -> Ulid {
    let mut bytes = card_id.to_bytes();
    bytes[15] ^= 0xA0 | step;
    Ulid::from_bytes(bytes)
}

pub(crate) fn expand_kanji_triads(
    data: LessonData,
    knowledge_set: &KnowledgeSet,
    native_language: NativeLanguage,
    randomizer: &mut LessonRandomizer,
) -> LessonData {
    let LessonData { cards, core_count } = data;
    let mut expanded: Vec<(Ulid, LessonCard)> = Vec::with_capacity(cards.len());
    let mut used_ids: HashSet<Ulid> = cards.iter().map(|(id, _)| *id).collect();
    let mut core_growth = 0usize;

    for (index, (slot_id, card)) in cards.into_iter().enumerate() {
        expanded.push((slot_id, card.clone()));
        if !matches!(card.view(), LessonCardView::KanjiMeaning(_)) {
            continue;
        }
        let mut step: u8 = 1;
        let extra_views = [
            generation::generate_kanji_reading_word(
                card.card().clone(),
                knowledge_set,
                &native_language,
                randomizer,
            ),
            generation::generate_kanji_writing(card.card().clone(), &native_language, randomizer),
        ];
        for view in extra_views.into_iter().flatten() {
            let wanted = matches!(
                view,
                LessonCardView::KanjiWordReading(_) | LessonCardView::KanjiWriting(_)
            );
            if !wanted {
                continue;
            }
            let mut candidate = triad_slot_id(card.card_id(), step);
            step += 1;
            while used_ids.contains(&candidate) {
                let mut bytes = candidate.to_bytes();
                bytes[14] = bytes[14].wrapping_add(1);
                candidate = Ulid::from_bytes(bytes);
            }
            used_ids.insert(candidate);
            if index < core_count {
                core_growth += 1;
            }
            expanded.push((
                candidate,
                LessonCard::new(card.card_id(), view, card.is_short_term()),
            ));
        }
    }

    LessonData {
        cards: expanded,
        core_count: core_count + core_growth,
    }
}
