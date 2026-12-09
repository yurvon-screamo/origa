//! Identity families on the onboarding and companion creation paths
//! (uwuwu#1865): a member of a family is not created next to a relative
//! that already sits in the deck.

use std::collections::HashSet;

use crate::corpus::{cdn_dir, corpus_absent};
use crate::domain::value_objects::Question;
use crate::domain::{
    Card, JapaneseLevel, NativeLanguage, OrigaError, User, VocabularyCard, WORD_ALIASES,
    WellKnownSet, scan_duplicate_cards, word_key,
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

/// Word cap of a set a test tokenizes: the five JLPT lists and the two Spy
/// Family episodes carry the same families but thousands of words each, and
/// they add minutes without a new state — the family collapse does not depend
/// on the set size.
const SMALL_SET_WORDS: usize = 100;

/// Corpus sets that carry BOTH forms of one frozen-table family, with the
/// canonical spellings they carry.
///
/// The set files are the live content of the sets screen and of the
/// onboarding wizard: a new lesson set that brings 青 together with 青い is
/// exactly the regression this journey guards.
fn corpus_sets_with_a_family_pair() -> Vec<(String, WellKnownSet, Vec<&'static str>)> {
    let root = cdn_dir().join("well_known_set");
    let meta: Vec<serde_json::Value> = serde_json::from_str(
        &std::fs::read_to_string(root.join("well_known_sets_meta.json"))
            .expect("well_known_sets_meta.json must be readable"),
    )
    .expect("well_known_sets_meta.json must be valid JSON");
    let mut picked = Vec::new();
    for entry in meta {
        let id = entry["id"]
            .as_str()
            .expect("every meta entry carries an id")
            .to_string();
        let path = crate::domain::resolve_set_path(&id);
        let body = std::fs::read_to_string(cdn_dir().join(&path))
            .unwrap_or_else(|error| panic!("{path} must exist in the corpus: {error}"));
        let set_json: serde_json::Value =
            serde_json::from_str(&body).expect("a set file must be valid JSON");
        let words: Vec<String> = set_json["words"]
            .as_array()
            .expect("a set file carries a word list")
            .iter()
            .map(|word| word.as_str().expect("set words are strings").to_string())
            .collect();
        if words.len() > SMALL_SET_WORDS {
            continue;
        }
        let mut families = Vec::new();
        for (variant, canonical) in WORD_ALIASES {
            if variant != canonical
                && words.iter().any(|word| word == variant)
                && words.iter().any(|word| word == canonical)
            {
                families.push(*canonical);
            }
        }
        if families.is_empty() {
            continue;
        }
        let level: JapaneseLevel = serde_json::from_value(entry["level"].clone())
            .expect("the meta level is a Japanese level");
        picked.push((id, WellKnownSet::new(level, words), families));
    }
    picked
}

/// Реальные сеты корпуса, несущие обе формы одной семьи, приезжают в колоду
/// одной картой на семью (uwuwu#1865): дыра раунда 1 код-ревью воспроизводилась
/// именно на пакетах учебных сетов, а не на синтетическом списке.
#[tokio::test]
async fn corpus_sets_carrying_a_family_pair_import_one_card_per_family() {
    if corpus_absent(&cdn_dir().join("well_known_set"), "well-known sets") {
        return;
    }
    real_dictionaries_or_skip!();
    // Arrange: every small set with both spellings of a table family.
    let picked = corpus_sets_with_a_family_pair();
    assert!(
        !picked.is_empty(),
        "the corpus must still carry sets with both forms of a family"
    );
    let families: HashSet<&'static str> = picked
        .iter()
        .flat_map(|(_, _, set_families)| set_families.iter().copied())
        .collect();
    let mut user = User::new(
        "corpus-pairs@example.com".to_string(),
        NativeLanguage::Russian,
        None,
    );
    let mut result = empty_result();
    let mut levels: HashSet<JapaneseLevel> = HashSet::new();
    let on_progress = |_event: ImportProgressEvent| async {};
    let sets: Vec<(String, WellKnownSet)> =
        picked.into_iter().map(|(id, set, _)| (id, set)).collect();

    // Act
    import_vocabulary_from_sets(
        &mut user,
        sets,
        &NativeLanguage::Russian,
        &mut result,
        &mut levels,
        &on_progress,
    )
    .await;

    // Assert
    assert!(
        result.created_vocabulary > 0,
        "the import must create cards, otherwise the journey is vacuous"
    );
    let report = scan_duplicate_cards(user.knowledge_set());
    assert!(
        report.groups.is_empty(),
        "no identity pair may survive the import: {:?}",
        report.groups
    );
    for canonical in families {
        let cards: Vec<&str> = user
            .knowledge_set()
            .study_cards()
            .values()
            .filter_map(|study| match study.card() {
                Card::Vocabulary(vocab) if word_key(vocab.word().text()).as_str() == canonical => {
                    Some(vocab.word().text())
                },
                _ => None,
            })
            .collect();
        assert_eq!(
            cards.len(),
            1,
            "the family {canonical} must have one card, got {cards:?}"
        );
    }
}
