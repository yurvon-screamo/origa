//! Identity families on the onboarding and companion creation paths
//! (uwuwu#1865): a member of a family is not created next to a relative
//! that already sits in the deck.

use std::collections::HashSet;

use crate::corpus::{cdn_dir, corpus_absent};
use crate::domain::value_objects::Question;
use crate::domain::{
    Card, DailyLoad, JapaneseLevel, NativeLanguage, OrigaError, User, VocabularyCard, WORD_ALIASES,
    WellKnownSet, scan_duplicate_cards, word_key,
};
use crate::traits::UserRepository;
use crate::use_cases::import_onboarding_steps::import_vocabulary_from_sets;
use crate::use_cases::tests::fixtures::{
    InMemoryUserRepository, MockCdnProvider, real_dictionaries_or_skip,
};
use crate::use_cases::{ImportOnboardingResult, ImportOnboardingSetsUseCase, ImportProgressEvent};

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

/// One corpus set as the sets screen stores it: the meta level and words.
struct CorpusSet {
    id: String,
    level: JapaneseLevel,
    body: String,
    words: Vec<String>,
}

/// Every corpus set that carries any surface of a frozen-table family.
///
/// All sizes, no cap: the five JLPT lists and the Spy Family episodes carry
/// the same families as the small lesson sets. One full-pipeline run per set
/// keeps the cost at a few seconds (the measured run: ~3 s per-set, ~5 s for
/// the batch journey on the seeded corpus).
fn corpus_sets_with_a_family_member() -> Vec<CorpusSet> {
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
        if !words
            .iter()
            .any(|word| crate::domain::word_key(word).as_str() != word.as_str())
        {
            continue;
        }
        let level: JapaneseLevel = serde_json::from_value(entry["level"].clone())
            .expect("the meta level is a Japanese level");
        picked.push(CorpusSet {
            id,
            level,
            body,
            words,
        });
    }
    picked
}

/// The vocabulary surfaces the import has pending for these sets: the sets are
/// tokenized as the use case does — one joined string per set — because the
/// tokenizer lemmatizes in context (`無` inside a sentence becomes `無い`).
fn pending_surfaces(sets: &[CorpusSet]) -> Vec<String> {
    let mut pending = Vec::new();
    for set in sets {
        let words = set.words.join(" ");
        let created = VocabularyCard::from_text(&words, &NativeLanguage::Russian);
        pending.extend(
            created
                .cards
                .into_iter()
                .map(|card| card.word().text().to_string()),
        );
    }
    pending
}

/// The family surfaces the documented rule keeps from the pending list: one
/// card per family, the canonical spelling when both forms are pending, the
/// single form otherwise. This is the acceptance rule, not the deck after the
/// run; words outside the frozen table are not family surfaces.
fn expected_survivors(sets: &[CorpusSet]) -> Vec<String> {
    let pending = pending_surfaces(sets);
    let batch: HashSet<String> = pending.iter().cloned().collect();
    let mut survivors: Vec<String> = pending
        .iter()
        .filter(|surface| is_family_surface(surface))
        .filter(|surface| crate::domain::keeps_in_batch(surface, &batch))
        .cloned()
        .collect();
    survivors.sort();
    survivors.dedup();
    survivors
}

/// A surface whose family is part of the frozen table: a variant, or a
/// canonical spelling with at least one variant.
fn is_family_surface(surface: &str) -> bool {
    word_key(surface).as_str() != surface || crate::domain::variants_of(surface).next().is_some()
}

/// Surfaces of the deck that belong to the family of `expected`, sorted.
fn family_surfaces(user: &User, expected: &str) -> Vec<String> {
    let key = word_key(expected).as_str().to_string();
    let mut surfaces: Vec<String> = user
        .knowledge_set()
        .study_cards()
        .values()
        .filter_map(|study| match study.card() {
            Card::Vocabulary(vocab) if word_key(vocab.word().text()).as_str() == key => {
                Some(vocab.word().text().to_string())
            },
            _ => None,
        })
        .collect();
    surfaces.sort();
    surfaces
}

/// Vocabulary surfaces whose family is part of the frozen table.
fn family_keyed_surfaces(user: &User) -> Vec<String> {
    let mut surfaces: Vec<String> = user
        .knowledge_set()
        .study_cards()
        .values()
        .filter_map(|study| match study.card() {
            Card::Vocabulary(vocab) => {
                let text = vocab.word().text();
                let keyed = word_key(text).as_str() != text
                    || crate::domain::variants_of(text).next().is_some();
                keyed.then(|| text.to_string())
            },
            _ => None,
        })
        .collect();
    surfaces.sort();
    surfaces
}

/// Полный пайплайн онбординга по одному реальному сету на отдельном
/// пользователе. Так же, как в онбординге, словарная фаза идёт с
/// компаньонами кандзи: дыра раунда 1 код-ревью жила именно в паре
/// «основа пришла из сета — канон пришёл компаньоном».
async fn import_one_set(set: &CorpusSet) -> User {
    let cdn =
        MockCdnProvider::new().with_text(&crate::domain::resolve_set_path(&set.id), &set.body);
    let repo = InMemoryUserRepository::with_user(User::new(
        format!("corpus-set-{}@example.com", set.id),
        NativeLanguage::Russian,
        None,
    ));
    let use_case = ImportOnboardingSetsUseCase::new(&repo, &cdn);
    let user = repo
        .get_current_user()
        .await
        .expect("the seeded user must be readable")
        .expect("the seeded user must exist");
    use_case
        .execute(user, DailyLoad::default(), vec![set.id.clone()], set.level)
        .await
        .expect("the corpus set must import");
    repo.get_current_user()
        .await
        .expect("the imported user must be readable")
        .expect("the imported user must exist")
}

/// Реальные сеты корпуса с любым членом семьи проходят полный онбординг одной
/// картой на семью (uwuwu#1865): дыра раунда 1 код-ревью воспроизводилась на
/// одиночной основе, к которой компаньон кандзи приносил канон.
#[tokio::test]
async fn corpus_sets_with_a_family_member_import_through_the_onboarding_pipeline() {
    if corpus_absent(&cdn_dir().join("well_known_set"), "well-known sets") {
        return;
    }
    real_dictionaries_or_skip!();
    // Arrange
    let sets = corpus_sets_with_a_family_member();
    assert!(
        !sets.is_empty(),
        "the corpus must still carry sets with a family member"
    );

    // Act + Assert: one set, one fresh user, one full onboarding run.
    for set in &sets {
        let expected = expected_survivors(std::slice::from_ref(set));
        let user = import_one_set(set).await;
        let report = scan_duplicate_cards(user.knowledge_set());
        assert!(
            report.groups.is_empty(),
            "set {} left identity pairs: {:?}",
            set.id,
            report.groups
        );
        for survivor in expected {
            assert_eq!(
                family_surfaces(&user, &survivor),
                vec![survivor.clone()],
                "set {} must keep the family {survivor} as one card",
                set.id
            );
        }
    }
}

/// Реальные сеты корпуса с обеими формами семьи, импортированные одной пачкой,
/// оставляют в колоде каноническое написание (uwuwu#1865). Одна карта на семью
/// без проверки поверхности пропускала мутацию, при которой побеждает основа.
#[tokio::test]
async fn corpus_sets_with_both_forms_import_the_canonical_spelling() {
    if corpus_absent(&cdn_dir().join("well_known_set"), "well-known sets") {
        return;
    }
    real_dictionaries_or_skip!();
    // Arrange: every corpus set that carries both spellings of a family.
    let paired: Vec<CorpusSet> = corpus_sets_with_a_family_member()
        .into_iter()
        .filter(|set| {
            WORD_ALIASES.iter().any(|(variant, canonical)| {
                variant != canonical
                    && set.words.iter().any(|word| word == variant)
                    && set.words.iter().any(|word| word == canonical)
            })
        })
        .collect();
    assert!(
        !paired.is_empty(),
        "the corpus must still carry sets with both forms of a family"
    );
    let expected = expected_survivors(&paired);
    assert!(
        !expected.is_empty(),
        "the paired sets must keep at least one family surface"
    );
    let mut user = User::new(
        "corpus-pairs@example.com".to_string(),
        NativeLanguage::Russian,
        None,
    );
    let mut result = empty_result();
    let mut levels: HashSet<JapaneseLevel> = HashSet::new();
    let on_progress = |_event: ImportProgressEvent| async {};
    let words: Vec<(String, WellKnownSet)> = paired
        .into_iter()
        .map(|set| (set.id, WellKnownSet::new(set.level, set.words)))
        .collect();

    // Act
    import_vocabulary_from_sets(
        &mut user,
        words,
        &NativeLanguage::Russian,
        &mut result,
        &mut levels,
        &on_progress,
    )
    .await;

    // Assert: the batch keeps the canonical spelling and no identity pair.
    assert!(
        result.created_vocabulary > 0,
        "the import must create cards, otherwise the journey is vacuous"
    );
    let report = scan_duplicate_cards(user.knowledge_set());
    assert!(
        report.groups.is_empty(),
        "the batch left identity pairs: {:?}",
        report.groups
    );
    assert_eq!(
        family_keyed_surfaces(&user),
        expected,
        "the batch must keep exactly the documented family surfaces"
    );
}
