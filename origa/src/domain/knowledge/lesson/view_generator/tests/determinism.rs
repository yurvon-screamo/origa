//! Determinism of the unordered passes (UC-1854-2): a seeded hand must
//! not depend on the map walk of the knowledge set. The checks below
//! drive the observable views — not the private fields of the generator.

use std::sync::OnceLock;

use crate::corpus::real_dictionaries_or_skip;
use crate::dictionary::phrase::cache_phrase_details;
use crate::domain::knowledge::KnowledgeSet;
use crate::domain::knowledge::LessonCardView;
use crate::domain::memory::{Difficulty, MemoryState, Stability};
use crate::domain::value_objects::{NativeLanguage, Question};
use crate::domain::{Card, GrammarRuleCard, PhraseCard, StudyCard, VocabularyCard};
use chrono::Utc;
use rand::{SeedableRng, rngs::StdRng};
use ulid::Ulid;

use super::super::LessonViewGenerator;

/// Eight corpus rules that apply to a verb: the mutated view of a verb
/// draws one of them, so the list order is visible in the drawn rule.
const VERB_RULES: [&str; 8] = [
    "01G00000000000000024000000",
    "01G00000000000000028000000",
    "01G0000000000000002C000000",
    "01G0000000000000002G000000",
    "01G0000000000000004M000000",
    "01G0000000000000004R000000",
    "01G0000000000000009C000000",
    "01G0000000000000009W000000",
];

/// The eight known rules, inserted in the given order.
fn grammar_set(reversed: bool) -> KnowledgeSet {
    let mut ks = KnowledgeSet::new();
    let mut pairs: Vec<(Ulid, &str)> = VERB_RULES
        .iter()
        .enumerate()
        .map(|(position, rule)| (Ulid::from(7_100 + position as u128), *rule))
        .collect();
    if reversed {
        pairs.reverse();
    }
    for (card_id, rule) in pairs {
        let rule_id = Ulid::from_string(rule).expect("fixture rule id");
        ks.study_cards.insert(
            card_id,
            StudyCard::new(Card::Grammar(GrammarRuleCard::new_test_with_id(rule_id))),
        );
        ks.study_cards_mut_for_test()
            .get_mut(&card_id)
            .unwrap()
            .seed_first_review(MemoryState::new(
                Stability::new(5.0).unwrap(),
                Difficulty::new(5.0).unwrap(),
                Utc::now(),
            ));
    }
    // The grammar quiz draws its word from known or in-progress
    // vocabulary: a verb must be in the set for the quiz arm to build.
    let verb_id = Ulid::from(8_000u128);
    ks.study_cards.insert(
        verb_id,
        StudyCard::new(Card::Vocabulary(VocabularyCard::new(
            Question::new("食べる".to_string()).unwrap(),
        ))),
    );
    ks.study_cards_mut_for_test()
        .get_mut(&verb_id)
        .unwrap()
        .seed_first_review(MemoryState::new(
            Stability::new(5.0).unwrap(),
            Difficulty::new(5.0).unwrap(),
            Utc::now(),
        ));
    ks
}

/// An in-progress verb: the advanced branch of the review show includes
/// the grammar-mutated view for it.
fn in_progress_verb() -> StudyCard {
    let card = Card::Vocabulary(VocabularyCard::new(
        Question::new("食べる".to_string()).unwrap(),
    ));
    let mut study_card = StudyCard::new(card);
    study_card.seed_first_review(MemoryState::new(
        Stability::new(5.0).unwrap(),
        Difficulty::new(5.0).unwrap(),
        Utc::now(),
    ));
    study_card
}

#[test]
fn a_seeded_hand_draws_the_same_grammar_for_the_same_word() {
    // Arrange: two sets of the same eight rules in two insertion orders.
    // One pair is enough: the map walk is fixed for a map inside one
    // process, so another pair would replay the first — a fresh process
    // is the independent sample.
    real_dictionaries_or_skip!();
    let forward = grammar_set(false);
    let backward = grammar_set(true);
    let card = in_progress_verb();

    // Act + Assert
    let mut mutated = 0;
    let mut first_generator = LessonViewGenerator::new(&forward, NativeLanguage::Russian);
    let mut second_generator = LessonViewGenerator::new(&backward, NativeLanguage::Russian);
    for seed in 0u64..32 {
        let first = first_generator.apply_view(&card, false, &mut StdRng::seed_from_u64(seed));
        let second = second_generator.apply_view(&card, false, &mut StdRng::seed_from_u64(seed));
        assert_eq!(
            first, second,
            "seed {seed}: the drawn grammar follows the list order"
        );
        if matches!(first, LessonCardView::GrammarMutated { .. }) {
            mutated += 1;
        }
    }
    assert!(
        mutated > 0,
        "fixture sanity: a grammar-mutated view is drawn, saw none"
    );
}

/// A known grammar rule: the review show draws quiz vs normal for it.
fn known_rule_card() -> StudyCard {
    let rule_id = Ulid::from_string("01G00000000000000024000000").expect("fixture rule id");
    let mut study_card = StudyCard::new(Card::Grammar(GrammarRuleCard::new_test_with_id(rule_id)));
    study_card.seed_first_review(MemoryState::new(
        Stability::new(5.0).unwrap(),
        Difficulty::new(5.0).unwrap(),
        Utc::now(),
    ));
    study_card
}

#[test]
fn a_seeded_grammar_view_is_the_same_for_the_same_seed() {
    // The review show of a known rule draws quiz vs normal by the
    // randomizer: sixty-four seeds of two builds must agree on every one
    // of them (a source that ignores the seed agrees on about half).
    real_dictionaries_or_skip!();
    let forward = grammar_set(false);
    let backward = grammar_set(true);
    let card = known_rule_card();

    let mut first_generator = LessonViewGenerator::new(&forward, NativeLanguage::Russian);
    let mut second_generator = LessonViewGenerator::new(&backward, NativeLanguage::Russian);
    let mut quizzes = 0;
    let mut normals = 0;
    for seed in 0u64..64 {
        let first = first_generator.apply_view(&card, false, &mut StdRng::seed_from_u64(seed));
        let second = second_generator.apply_view(&card, false, &mut StdRng::seed_from_u64(seed));
        assert_eq!(first, second, "seed {seed}: the drawn view");
        match first {
            LessonCardView::GrammarQuiz(_) => quizzes += 1,
            LessonCardView::Normal(_) => normals += 1,
            _ => {},
        }
    }
    assert!(
        quizzes > 0 && normals > 0,
        "fixture sanity: both arms of the draw are seen (quiz {quizzes}, normal {normals})"
    );
}

static PHRASE_FIXTURE_INIT: OnceLock<()> = OnceLock::new();

/// Installs the synthetic phrase details of
/// `use_cases::tests::journeys::phrase` under this module's chunk id
/// (same ids and texts, the pattern of
/// `lesson_builder::determinism_tests`): whichever module initialized
/// the process-wide phrase index first, the answers read the same,
/// and this test never claims the index slot itself.
fn install_synthetic_phrase_details() {
    PHRASE_FIXTURE_INIT.get_or_init(|| {
        let chunk_json = r#"[
            {"i":"01KPJ5S3N1DRFFD236Z4EZ03HJ","x":"test hello","ru":"Privet mir","en":"Hello world"},
            {"i":"01KPJ5S3N1DRFFD236Z4EZ03HK","x":"test bye","ru":"Do svidaniya mir","en":"Goodbye world"},
            {"i":"01KPJ5S3N1DRFFD236Z4EZ03HN","x":"test morning","ru":"Dobroe utro","en":"Good morning"},
            {"i":"01KPJ5S3N1DRFFD236Z4EZ03HM","x":"test thanks"},
            {"i":"01KPJ5S3N1DRFFD236Z4EZ03HP","x":"test wa"},
            {"i":"01KPJ5S3N1DRFFD236Z4EZ03HQ","x":"hello extra1"},
            {"i":"01KPJ5S3N1DRFFD236Z4EZ03HR","x":"hello extra2"},
            {"i":"01KPJ5S3N1DRFFD236Z4EZ03HS","x":"alpha beta"}
        ]"#;
        cache_phrase_details(9_299, chunk_json).expect("Failed to cache phrase details");
    });
}

const FIXTURE_PHRASE_IDS: [&str; 8] = [
    "01KPJ5S3N1DRFFD236Z4EZ03HJ",
    "01KPJ5S3N1DRFFD236Z4EZ03HK",
    "01KPJ5S3N1DRFFD236Z4EZ03HN",
    "01KPJ5S3N1DRFFD236Z4EZ03HM",
    "01KPJ5S3N1DRFFD236Z4EZ03HP",
    "01KPJ5S3N1DRFFD236Z4EZ03HQ",
    "01KPJ5S3N1DRFFD236Z4EZ03HR",
    "01KPJ5S3N1DRFFD236Z4EZ03HS",
];

/// A knowledge set of the eight fixture phrases. Storage card ids are
/// assigned ascending (`reversed = false`) or descending — the import
/// generates them, so two profiles order the same phrases differently.
fn phrase_set(reversed: bool) -> KnowledgeSet {
    let mut ks = KnowledgeSet::new();
    let mut pairs: Vec<(Ulid, Ulid)> = FIXTURE_PHRASE_IDS
        .iter()
        .enumerate()
        .map(|(position, phrase_id)| {
            let storage_rank = if reversed {
                FIXTURE_PHRASE_IDS.len() - position
            } else {
                position + 1
            };
            (
                Ulid::from(9_000u128 + storage_rank as u128),
                Ulid::from_string(phrase_id).expect("fixture phrase id"),
            )
        })
        .collect();
    if reversed {
        pairs.reverse();
    }
    for (card_id, phrase_id) in pairs {
        ks.study_cards.insert(
            card_id,
            StudyCard::new(Card::Phrase(PhraseCard::new(phrase_id))),
        );
    }
    ks
}

/// Под seed опции фразового квиза не зависят от порядка карт фраз в
/// хранилище: кандидаты упорядочены по corpus phrase_id до
/// перемешивания (id карты хранилища генерируются при импорте).
#[test]
fn a_seeded_phrase_quiz_is_the_same_for_the_same_seed() {
    // Arrange
    install_synthetic_phrase_details();
    let hello_id = Ulid::from_string(FIXTURE_PHRASE_IDS[0]).expect("fixture phrase id");
    let forward = phrase_set(false);
    let backward = phrase_set(true);
    let hello_card = Card::Phrase(PhraseCard::new(hello_id));
    let mut study_card = StudyCard::new(hello_card);
    study_card.seed_first_review(MemoryState::new(
        Stability::new(10.0).unwrap(),
        Difficulty::new(5.0).unwrap(),
        Utc::now(),
    ));

    // Act + Assert
    let mut first_generator = LessonViewGenerator::new(&forward, NativeLanguage::Russian);
    let mut second_generator = LessonViewGenerator::new(&backward, NativeLanguage::Russian);
    let mut listen_views = 0;
    for seed in 0u64..32 {
        let first =
            first_generator.apply_view(&study_card, false, &mut StdRng::seed_from_u64(seed));
        let second =
            second_generator.apply_view(&study_card, false, &mut StdRng::seed_from_u64(seed));
        assert_eq!(
            first, second,
            "seed {seed}: the phrase quiz options follow the candidate order"
        );
        if matches!(first, LessonCardView::PhraseListen { .. }) {
            listen_views += 1;
        }
    }
    assert!(
        listen_views > 0,
        "fixture sanity: a phrase-listen view is drawn, saw none"
    );
}
