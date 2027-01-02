use super::super::super::types::{ConstructorZone, KanjiWritingCard, LessonCardView};
use crate::dictionary::kanji::get_kanji_info;
use crate::dictionary::kanji_components::{StrokeTile, kanji_rest, kanji_tiles};
use crate::domain::knowledge::kanji_structure::neighbours;
use crate::domain::value_objects::NativeLanguage;
use crate::domain::{Card, OrigaError};
use rand::Rng;
use rand::seq::SliceRandom;

/// Whether the kanji gets a constructor step (uwuwu #3481, US-2): two or
/// more tiles. A kanji cut into one tile or none (長, 人, 日) has no
/// honest decomposition and no third step — the lesson stays a pair.
pub(super) fn has_constructor(tiles: &[StrokeTile]) -> bool {
    tiles.len() >= 2
}

/// Kanji constructor step (uwuwu #3481, US-1): zones are the kanji's tiles
/// in their place and size; the bank holds the kanji's own tiles plus
/// tiles of look-alike neighbours, capped at eight, in a shuffled order. A kanji without tiles
/// for a constructor degrades to the plain showing (the review then has no
/// writing step).
pub(crate) fn generate_kanji_writing(
    original_card: Card,
    lang: &NativeLanguage,
    rng: &mut impl Rng,
) -> Result<LessonCardView, OrigaError> {
    let kanji_card = match &original_card {
        Card::Kanji(kc) => kc,
        Card::Vocabulary(_)
        | Card::Grammar(_)
        | Card::Phrase(_)
        | Card::Counter(_)
        | Card::Example(_) => return Ok(LessonCardView::Normal(original_card)),
    };
    let text: Vec<char> = kanji_card.kanji().text().chars().collect();
    let Some(&target) = text.first().filter(|_| text.len() == 1) else {
        return Ok(LessonCardView::Normal(original_card));
    };
    let Ok(info) = get_kanji_info(kanji_card.kanji().text()) else {
        return Ok(LessonCardView::Normal(original_card));
    };
    let own: Vec<StrokeTile> = kanji_tiles(target).to_vec();
    if !has_constructor(&own) {
        tracing::debug!(kanji = %target, tiles = own.len(), "no constructor step: fewer than two tiles");
        return Ok(LessonCardView::Normal(original_card));
    }
    let zones: Vec<ConstructorZone> = own
        .iter()
        .cloned()
        .enumerate()
        .map(|(id, tile)| ConstructorZone::new(id, tile))
        .collect();

    let mut tiles: Vec<StrokeTile> = own.clone();
    for neighbour in neighbours(target, 8) {
        for tile in kanji_tiles(neighbour) {
            // A distractor is a component the kanji itself does not
            // contain: another 馬 next to the kanji's own 馬 is no option,
            // whatever its stroke geometry.
            let is_new = own.iter().all(|known| known.element != tile.element);
            if is_new && tiles.len() < 8 {
                tiles.push(tile.clone());
            }
        }
    }
    // The whole bank is shuffled: a bank that opens with the kanji's own
    // tiles in zone order is solved by taking the tiles in order, and the
    // step then measures nothing (review round 1, High).
    tiles.shuffle(rng);

    let mut readings: Vec<String> = info.kun_readings().to_vec();
    readings.extend(info.on_readings().iter().cloned());
    readings.truncate(3);

    Ok(LessonCardView::KanjiWriting(KanjiWritingCard::new(
        original_card,
        info.description(lang),
        readings.join(" · "),
        zones,
        tiles,
        kanji_rest(target).to_vec(),
    )))
}
