use std::collections::HashMap;

use crate::dictionary::kanji::KanjiInfo;
use crate::domain::knowledge::KnowledgeSet;
use crate::domain::value_objects::NativeLanguage;
use crate::domain::{Card, CardType, GrammarRuleCard, MemoryHistory};
use rand::Rng;

use super::types::LessonCardView;

mod generation;
mod refresh;
#[cfg(test)]
mod tests;
mod transforms;

pub use refresh::refresh_phrase_views;

const QUIZ_OPTIONS_COUNT: usize = 4;

// Late-stage vocabulary (in_progress | known): recognition formats (Quiz,
// YesNo) are forbidden — their answer options hint the answer, letting a
// barely-known word coast into `is_known_card` on guessed recognition.
// Only strict-recall formats remain: Normal, AudioRecall, Reversed,
// GrammarMutated.
const PROB_LATE_NORMAL_VIEW: f32 = 0.20;
const PROB_LATE_AUDIO_VIEW: f32 = 0.50;
const PROB_LATE_REVERSED_VIEW: f32 = 0.80;

// High-difficulty vocabulary: all five formats get an even share. Hint-driven
// formats are harmless here — stability below the difficulty cap cannot
// reach the known threshold on a few lucky guesses.
const PROB_HD_NORMAL_VIEW: f32 = 0.20;
const PROB_HD_QUIZ_VIEW: f32 = 0.40;
const PROB_HD_YESNO_VIEW: f32 = 0.60;
const PROB_HD_AUDIO_VIEW: f32 = 0.80;

const PROB_KANJI_NORMAL: f32 = 1.0 / 5.0;
const PROB_KANJI_READING_QUIZ: f32 = 2.0 / 5.0;
const PROB_KANJI_QUIZ: f32 = 3.0 / 5.0;
const PROB_KANJI_YESNO: f32 = 4.0 / 5.0;

const PROB_NEW_PHRASE_NORMAL: f32 = 0.50;
const PROB_REVIEW_PHRASE_NORMAL: f32 = 0.15;

const PROB_GRAMMAR_QUIZ: f32 = 0.50;

const EASY_REVIEWS_FOR_REVERSED: usize = 2;
const GOOD_REVIEWS_FOR_REVERSED: usize = 4;

pub struct LessonViewGenerator<'a> {
    knowledge_set: &'a KnowledgeSet,
    cards_by_type: HashMap<CardType, Vec<Card>>,
    known_grammars: Vec<GrammarRuleCard>,
    kanji_cache: HashMap<String, &'static KanjiInfo>,
    native_language: NativeLanguage,
}

impl<'a> LessonViewGenerator<'a> {
    pub fn new(knowledge_set: &'a KnowledgeSet, native_language: NativeLanguage) -> Self {
        let cards_by_type = knowledge_set.build_cards_by_type();
        // Мутации идут только по ранее изученным правилам: новая
        // грамматика ещё не прошла руку знакомства — её слайд юзер
        // не видел, и рейтинг мутированного слова не должен уводить её
        // из «новых» в обход знакомства.
        // By card id: the grammar a mutated word gets is drawn from this
        // list, and a seeded lesson build must draw the same one twice.
        let mut known_grammars: Vec<_> = knowledge_set
            .study_cards()
            .iter()
            .filter(|(_, study_card)| !study_card.memory().is_new())
            .filter_map(|(id, study_card)| match study_card.card() {
                Card::Grammar(grammar_rule_card) => Some((*id, grammar_rule_card.clone())),
                _ => None,
            })
            .collect();
        known_grammars.sort_by_key(|(id, _)| *id);
        let known_grammars = known_grammars.into_iter().map(|(_, rule)| rule).collect();

        Self {
            knowledge_set,
            cards_by_type,
            known_grammars,
            kanji_cache: HashMap::new(),
            native_language,
        }
    }

    fn same_type_cards(&self, card_type: &CardType) -> &[Card] {
        self.cards_by_type
            .get(card_type)
            .map(|v| v.as_slice())
            .unwrap_or(&[])
    }

    pub fn apply_view(
        &mut self,
        study_card: &crate::domain::StudyCard,
        is_new: bool,
        rng: &mut impl Rng,
    ) -> LessonCardView {
        let card = study_card.card();
        let card_type = CardType::from(card);

        match card_type {
            // #528 v3: a due example card always shows as the example
            // recall view (premiere=false — a review, counted in the
            // lesson progress). Offsets come from the CDN index entry for
            // this word+sentence pair.
            CardType::Example => {
                let (word, sentence_id) = match card {
                    Card::Example(ec) => (ec.word().to_string(), ec.sentence_id()),
                    _ => unreachable!("CardType::Example implies Card::Example"),
                };
                let refs = crate::dictionary::example::get_word_example_refs(&word);
                let (start, end) = refs
                    .iter()
                    .find(|r| r.sentence_id() == sentence_id)
                    .map(|r| (r.start(), r.end()))
                    .unwrap_or((-1, -1));
                // Audio mode for due reviews mirrors the word-card
                // AudioRecall share (50%): listen first, read on reveal.
                let audio = rng.random::<f32>() < 0.5;
                LessonCardView::Example {
                    card: card.clone(),
                    sentence_id,
                    start,
                    end,
                    premiere: false,
                    audio,
                }
            },
            CardType::Grammar if !is_new => {
                let rand_val = rng.random::<f32>();
                if rand_val < PROB_GRAMMAR_QUIZ {
                    generation::generate_grammar_quiz(
                        card.clone(),
                        self.knowledge_set,
                        &self.native_language,
                        rng,
                    )
                    .unwrap_or_else(|_| LessonCardView::Normal(card.clone()))
                } else {
                    LessonCardView::Normal(card.clone())
                }
            },
            CardType::Grammar => LessonCardView::Normal(card.clone()),
            // New cards reach the lesson only through the acquaintance hand
            // (NewCardPolicy::Exclude in production); if one ever slips
            // through to a review lesson, a plain Normal showing is the safe
            // default — a first exposure must not be tested by any quiz form.
            CardType::Kanji if is_new => LessonCardView::Normal(card.clone()),
            CardType::Kanji => {
                let same_type_cards: &[Card] = self
                    .cards_by_type
                    .get(&card_type)
                    .map(|v| v.as_slice())
                    .unwrap_or(&[]);
                Self::select_review_kanji_view(
                    card,
                    same_type_cards,
                    &mut self.kanji_cache,
                    rng,
                    self.native_language,
                )
            },
            CardType::Vocabulary if is_new => LessonCardView::Normal(card.clone()),
            CardType::Vocabulary => {
                let same_type_cards = self.same_type_cards(&card_type);
                self.select_review_vocab_view(card, same_type_cards, study_card.memory(), rng)
            },
            CardType::Phrase => {
                let same_type_cards = self.same_type_cards(&card_type);
                self.select_phrase_view(card, same_type_cards, is_new, rng)
            },
            // Новая counter-карта — только через руку знакомства (Exclude).
            // Ревью — пачка связок «число × суффикс», каждая оценена
            // классическим «знаю / не знаю» (issue #415); семантическая
            // общая карта в основном уроке не показывается (решение
            // владельца). Пустая пачка деградирует в Normal: слот без
            // показов застопорил бы урок.
            CardType::Counter if is_new => LessonCardView::Normal(card.clone()),
            CardType::Counter => {
                let items = generation::generate_counter_binding_items(card, rng);
                if items.is_empty() {
                    LessonCardView::Normal(card.clone())
                } else {
                    LessonCardView::CounterBindings {
                        card: card.clone(),
                        items,
                    }
                }
            },
        }
    }

    fn select_review_kanji_view<R: Rng>(
        card: &Card,
        same_type_cards: &[Card],
        kanji_cache: &mut HashMap<String, &'static KanjiInfo>,
        rng: &mut R,
        native_language: NativeLanguage,
    ) -> LessonCardView {
        let rand_val = rng.random::<f32>();
        if rand_val < PROB_KANJI_NORMAL {
            LessonCardView::Normal(card.clone())
        } else if rand_val < PROB_KANJI_READING_QUIZ {
            generation::generate_kanji_reading_quiz(card.clone(), same_type_cards, kanji_cache, rng)
                .unwrap_or_else(|_| LessonCardView::Normal(card.clone()))
        } else if rand_val < PROB_KANJI_QUIZ {
            generation::generate_quiz(card.clone(), same_type_cards, &native_language, rng)
                .unwrap_or_else(|_| LessonCardView::Normal(card.clone()))
        } else if rand_val < PROB_KANJI_YESNO {
            generation::generate_yesno(card.clone(), same_type_cards, &native_language, rng)
                .unwrap_or_else(|_| LessonCardView::Normal(card.clone()))
        } else {
            LessonCardView::Writing(card.clone())
        }
    }

    fn select_review_vocab_view<R: Rng>(
        &self,
        card: &Card,
        same_type_cards: &[Card],
        memory: &MemoryHistory,
        rng: &mut R,
    ) -> LessonCardView {
        // #528: the Example view is NOT drawn here anymore — example
        // recall ships as a companion slot attached to its word by
        // `example_companions::attach_example_companions` (the final
        // layout pass), not as a per-showing view replacement.
        let is_high_difficulty = memory.is_high_difficulty();
        let eligible_for_advanced = memory.is_known_card() || memory.is_in_progress();
        let eligible_for_reversed = eligible_for_advanced
            || memory.easy_review_count() > EASY_REVIEWS_FOR_REVERSED
            || memory.good_review_count() >= GOOD_REVIEWS_FOR_REVERSED;
        let rand_val = rng.random::<f32>();

        if !is_high_difficulty {
            // Late stage (in_progress | known): strict recall only.
            if rand_val < PROB_LATE_NORMAL_VIEW {
                LessonCardView::Normal(card.clone())
            } else if rand_val < PROB_LATE_AUDIO_VIEW {
                LessonCardView::AudioRecall(card.clone())
            } else if eligible_for_reversed && rand_val < PROB_LATE_REVERSED_VIEW {
                transforms::apply_reversed(card, &self.native_language)
            } else if eligible_for_advanced {
                transforms::apply_grammar_mutated(
                    card,
                    &self.known_grammars,
                    rng,
                    &self.native_language,
                )
            } else {
                LessonCardView::Normal(card.clone())
            }
        } else {
            // High difficulty: five formats at an even share. GrammarMutated
            // is unavailable here by eligibility (known | in_progress only);
            // a non-eligible Reversed falls back to Normal.
            if rand_val < PROB_HD_NORMAL_VIEW {
                LessonCardView::Normal(card.clone())
            } else if rand_val < PROB_HD_QUIZ_VIEW {
                generation::generate_quiz(card.clone(), same_type_cards, &self.native_language, rng)
                    .unwrap_or_else(|_| LessonCardView::Normal(card.clone()))
            } else if rand_val < PROB_HD_YESNO_VIEW {
                generation::generate_yesno(
                    card.clone(),
                    same_type_cards,
                    &self.native_language,
                    rng,
                )
                .unwrap_or_else(|_| LessonCardView::Normal(card.clone()))
            } else if rand_val < PROB_HD_AUDIO_VIEW {
                LessonCardView::AudioRecall(card.clone())
            } else if eligible_for_reversed {
                transforms::apply_reversed(card, &self.native_language)
            } else {
                LessonCardView::Normal(card.clone())
            }
        }
    }

    fn select_phrase_view<R: Rng>(
        &self,
        card: &Card,
        same_type_cards: &[Card],
        is_new: bool,
        rng: &mut R,
    ) -> LessonCardView {
        let rand_val = rng.random::<f32>();
        let normal_threshold = if is_new {
            PROB_NEW_PHRASE_NORMAL
        } else {
            PROB_REVIEW_PHRASE_NORMAL
        };

        if rand_val < normal_threshold {
            return LessonCardView::Normal(card.clone());
        }

        generation::generate_phrase_quiz(card.clone(), same_type_cards, &self.native_language, rng)
            .unwrap_or_else(|| LessonCardView::Normal(card.clone()))
    }
}
