use crate::ui_components::ReadingItem;
use origa::domain::{Card as DomainCard, NativeLanguage};

use super::kanji_card_details::ComponentDisplay;

/// Kanji-side data shared by every kanji-rendering lesson surface: the
/// symbol, frequency-ordered readings, components and example words.
/// Previously each view repeated the same four extraction blocks.
pub(crate) struct KanjiCardData {
    pub symbol: String,
    pub on_readings: Option<Vec<ReadingItem>>,
    pub kun_readings: Option<Vec<ReadingItem>>,
    pub components: Option<Vec<ComponentDisplay>>,
    pub example_words: Option<Vec<(String, String)>>,
}

/// Extracts kanji-side data. Returns `None` for non-kanji cards; lookup
/// failures inside a kanji card degrade the individual field to `None`
/// with a `warn!` (log-only degradation, the card stays renderable).
pub(crate) fn extract_kanji_card_data(
    card: &DomainCard,
    native_language: NativeLanguage,
) -> Option<KanjiCardData> {
    let DomainCard::Kanji(kanji) = card else {
        return None;
    };

    let symbol = kanji.kanji().text().to_string();

    let collect_readings = |readings: Vec<(String, u32, bool)>| {
        (!readings.is_empty()).then(|| {
            readings
                .into_iter()
                .map(|(reading, freq, is_rare)| ReadingItem {
                    reading,
                    freq,
                    is_rare,
                })
                .collect::<Vec<_>>()
        })
    };
    let on_readings = collect_readings(kanji.on_readings_with_freq());
    let kun_readings = collect_readings(kanji.kun_readings_with_freq());

    // Empty until the components dictionary is loaded (then `None`: the
    // row is not rendered) — the card stays renderable without it.
    let components: Vec<ComponentDisplay> = kanji
        .components(&native_language)
        .into_iter()
        .map(|component| ComponentDisplay {
            strokes: component.tile.strokes,
            frame: component.tile.frame,
            symbol: component.tile.element,
            name: component.name,
            description: component.description,
        })
        .collect();
    let components = (!components.is_empty()).then_some(components);

    let example_words = {
        let examples: Vec<_> = kanji
            .example_words(&native_language)
            .iter()
            .map(|entry| (entry.word().to_string(), entry.meaning().to_string()))
            .collect();
        (!examples.is_empty()).then_some(examples)
    };

    Some(KanjiCardData {
        symbol,
        on_readings,
        kun_readings,
        components,
        example_words,
    })
}
