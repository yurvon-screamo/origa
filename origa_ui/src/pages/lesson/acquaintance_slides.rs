//! Построение слайдов руки знакомства из состояния юзера.
//! Переиспользуется начальной загрузкой урока и заменой карты при
//! «Уже знаю» (слайд новой карты строится на лету).

use origa::domain::Card;
use ulid::Ulid;

use super::acquaintance_state::AcquaintanceSlideData;

pub(crate) fn build_acquaintance_slides(
    user: &origa::domain::User,
    order: &[Ulid],
    native_language: origa::domain::NativeLanguage,
    i18n: &crate::i18n::I18nContext<crate::i18n::Locale>,
) -> Vec<AcquaintanceSlideData> {
    let answer_text = |answer: origa::domain::CardAnswer| -> String {
        match answer {
            origa::domain::CardAnswer::Vocabulary {
                mut translations,
                description,
            } => {
                if let Some(description) = description {
                    translations.push(description);
                }
                translations.join(", ")
            },
            // All remaining slide fields are plain text: the compact
            // projection passes them through verbatim.
            other => other.text_projection(),
        }
    };

    // Structured nuances (schema v2): matched out of the answer variant so
    // the slide can render them natively (NuancesSection) instead of the
    // compact `"; "`-joined projection. `Err` (the rule has no nuances) and
    // any non-`GrammarNuances` variant fall back to empty vectors — the
    // same "no nuances" semantics as the former `unwrap_or_default()`.
    let nuance_vectors = |answer: Result<origa::domain::CardAnswer, _>| -> (
        Vec<origa::dictionary::grammar::CommonMistake>,
        Vec<origa::dictionary::grammar::NuanceNote>,
    ) {
        match answer {
            Ok(origa::domain::CardAnswer::GrammarNuances {
                common_mistakes,
                notes,
            }) => (common_mistakes, notes),
            _ => (Vec::new(), Vec::new()),
        }
    };

    order
        .iter()
        .filter_map(|card_id| {
            let study_card = user.knowledge_set().get_card(*card_id)?;
            match study_card.card() {
                Card::Vocabulary(vocab) => {
                    let raw = origa::dictionary::vocabulary::get_translations(
                        vocab.word().text(),
                        &native_language,
                    )
                    .unwrap_or_default();
                    // Cap W-9 lives only in the domain constructor: routing
                    // the raw dictionary list through it keeps the
                    // acquaintance slide from bypassing the card cap.
                    // Err (empty after the constructor's own filter) maps
                    // to an empty vector, rendered as the explicit
                    // "no translation" label by WordSlide (uwuwu#920,
                    // branch parity with uwuwu#2250).
                    let translations = match origa::domain::CardAnswer::vocabulary(raw, None) {
                        Ok(origa::domain::CardAnswer::Vocabulary { translations, .. }) => {
                            translations
                        },
                        _ => Vec::new(),
                    };
                    Some(AcquaintanceSlideData::Vocabulary {
                        card_id: *card_id,
                        word: vocab.word().text().to_string(),
                        pos_label: vocab
                            .pos()
                            .map(|pos| super::pos_label::part_of_speech_label(pos, i18n)),
                        translations,
                    })
                },
                Card::Kanji(kanji) => {
                    let name = kanji
                        .description(&native_language)
                        .map(answer_text)
                        .unwrap_or_default();
                    // `?` skips only for non-kanji cards, which cannot
                    // reach this arm (matched Card::Kanji above).
                    let data = super::kanji_card_data::extract_kanji_card_data(
                        study_card.card(),
                        native_language,
                    )?;
                    let zones = kanji
                        .kanji()
                        .text()
                        .chars()
                        .next()
                        .and_then(|ch| origa::dictionary::kanji_structure::kanji_structure(ch))
                        .map(|root| match root {
                            origa::dictionary::kanji_structure::IdsNode::Group {
                                children, ..
                            } => children
                                .iter()
                                .map(origa::domain::direct_components)
                                .collect(),
                            origa::dictionary::kanji_structure::IdsNode::Leaf(_) => Vec::new(),
                        })
                        .unwrap_or_default();
                    Some(AcquaintanceSlideData::Kanji {
                        card_id: *card_id,
                        kanji: kanji.kanji().text().to_string(),
                        name,
                        zones,
                        radicals: data.radicals,
                        example_words: data.example_words,
                        on_readings: data.on_readings,
                        kun_readings: data.kun_readings,
                    })
                },
                Card::Grammar(rule) => {
                    let (common_mistakes, notes) = nuance_vectors(rule.nuances(&native_language));
                    Some(AcquaintanceSlideData::Grammar {
                        card_id: *card_id,
                        rule_id: *rule.rule_id(),
                        pattern: rule
                            .pattern(&native_language)
                            .map(|question| question.text().to_string())
                            .unwrap_or_default(),
                        short_description: rule
                            .short_description(&native_language)
                            .map(answer_text)
                            .unwrap_or_default(),
                        how_to_form: rule
                            .how_to_form(&native_language)
                            .map(answer_text)
                            .unwrap_or_default(),
                        examples: rule
                            .examples(&native_language)
                            .map(answer_text)
                            .unwrap_or_default(),
                        explanation: rule
                            .explanation(&native_language)
                            .map(answer_text)
                            .unwrap_or_default(),
                        common_mistakes,
                        notes,
                    })
                },
                Card::Counter(counter) => {
                    // Один резолв реестра на слайд (не на каждую связь).
                    let entry = origa::dictionary::counters::get_counter(counter.suffix());
                    let meaning = entry
                        .map(|entry| {
                            origa::dictionary::counters::gloss_for(entry, native_language)
                                .to_string()
                        })
                        .unwrap_or_default();
                    let table = counter
                        .bindings()
                        .iter()
                        .filter_map(|binding| {
                            entry.map(|entry| {
                                (
                                    match binding.number() {
                                        0 => "何".to_string(),
                                        n => n.to_string(),
                                    },
                                    entry
                                        .reading_for(binding.number())
                                        .unwrap_or_default()
                                        .to_string(),
                                    entry.irregular_for(binding.number()),
                                )
                            })
                        })
                        .filter(|(_, reading, _)| !reading.is_empty())
                        .collect();
                    Some(AcquaintanceSlideData::Counter {
                        card_id: *card_id,
                        suffix: counter.suffix().to_string(),
                        meaning,
                        table,
                    })
                },
                Card::Phrase(_) => None,
                // Пример (#528 v3) в руку знакомства не попадает (свои
                // слоты в теле урока); ветка — exhaustiveness.
                Card::Example(_) => None,
            }
        })
        .collect()
}
