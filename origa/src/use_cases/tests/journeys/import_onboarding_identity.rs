//! Identity families on the onboarding and companion creation paths
//! (uwuwu#1865): a member of a family is not created next to a relative
//! that already sits in the deck.

use std::collections::HashSet;

use crate::domain::value_objects::Question;
use crate::domain::{
    Card, JapaneseLevel, NativeLanguage, OrigaError, User, VocabularyCard, WellKnownSet, word_key,
};
use crate::use_cases::import_onboarding_steps::import_vocabulary_from_sets;
use crate::use_cases::tests::fixtures::real_dictionaries_or_skip;
use crate::use_cases::{ImportOnboardingResult, ImportProgressEvent};

fn user_with_card(surface: &str) -> User {
    let mut user = User::new(
        "tester@example.com".to_string(),
        NativeLanguage::Russian,
        None,
    );
    user.create_card(Card::Vocabulary(VocabularyCard::new(
        Question::new(surface.to_string()).unwrap(),
    )))
    .expect("seed card creation must succeed");
    user
}

fn empty_result() -> ImportOnboardingResult {
    ImportOnboardingResult {
        imported_set_ids: Vec::new(),
        created_vocabulary: 0,
        created_kanji: 0,
        created_grammar: 0,
        created_counters: 0,
        skipped_duplicates: 0,
        skipped_no_translation: 0,
    }
}

/// Онбординг-импорт с учебным сетом, где есть только い-форма: пара к
/// лежащей в колоде основе не заводится (раньше 青 + 青い появлялись в
/// первом же сеансе).
#[tokio::test]
async fn onboarding_vocabulary_phase_skips_the_iform_of_a_card_in_the_deck() {
    real_dictionaries_or_skip!();
    let mut user = user_with_card("青");
    let mut result = empty_result();
    let mut levels: HashSet<JapaneseLevel> = HashSet::new();
    let on_progress = |_event: ImportProgressEvent| async {};
    let sets = vec![(
        "set-a".to_string(),
        WellKnownSet::new(JapaneseLevel::N5, vec!["青い".to_string()]),
    )];

    import_vocabulary_from_sets(
        &mut user,
        sets,
        &NativeLanguage::Russian,
        &mut result,
        &mut levels,
        &on_progress,
    )
    .await;

    assert_eq!(result.created_vocabulary, 0, "the い-form is a duplicate");
    assert_eq!(user.knowledge_set().study_cards().len(), 1);
}

/// Добавление кандзи на колоду с одиночной основой не создаёт い-форму
/// компаньоном; другие семьи кандзи при этом создаются.
#[tokio::test]
async fn kanji_companions_do_not_create_the_iform_next_to_an_existing_base() {
    real_dictionaries_or_skip!();
    let mut user = user_with_card("青");

    let created = user.create_companion_vocab_cards("青");

    assert!(
        !created
            .iter()
            .any(|card| matches!(card.card(), Card::Vocabulary(vocab) if word_key(vocab.word().text()).as_str() == "青い")),
        "the canonical い-form must not be created next to 青"
    );
    let family_cards = user
        .knowledge_set()
        .study_cards()
        .values()
        .filter(|card| {
            matches!(card.card(), Card::Vocabulary(vocab) if word_key(vocab.word().text()).as_str() == "青い")
        })
        .count();
    assert_eq!(family_cards, 1, "one card per family");
}

/// Импорт сета при одиночной основе в колоде: второй карты семьи нет
/// (сходимость превью с импортом для этого состояния закрыта journey-тестом
/// в `import_preview.rs`).
#[tokio::test]
async fn set_import_with_a_lone_base_creates_no_family_second_card() {
    real_dictionaries_or_skip!();
    let mut user = user_with_card("青");
    let mut result = empty_result();
    let mut levels: HashSet<JapaneseLevel> = HashSet::new();
    let on_progress = |_event: ImportProgressEvent| async {};
    let sets = vec![(
        "set-a".to_string(),
        WellKnownSet::new(
            JapaneseLevel::N5,
            vec!["青".to_string(), "青い".to_string()],
        ),
    )];

    import_vocabulary_from_sets(
        &mut user,
        sets,
        &NativeLanguage::Russian,
        &mut result,
        &mut levels,
        &on_progress,
    )
    .await;

    assert_eq!(result.created_vocabulary, 0);
    assert_eq!(result.skipped_duplicates, 2);
    assert_eq!(user.knowledge_set().study_cards().len(), 1);
    assert!(matches!(
        user.create_card(Card::Vocabulary(VocabularyCard::new(
            Question::new("青い".to_string()).unwrap()
        ))),
        Err(OrigaError::DuplicateCard { .. })
    ));
}
