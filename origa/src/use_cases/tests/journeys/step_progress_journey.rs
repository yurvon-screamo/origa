//! Уровень на ступенях и миграция (uwuwu#3164, LV-3164-8): колода
//! пользователя с сетов JLPT и FSRS-состоянием карт переживает обновление —
//! число карт и состояния не меняются, прогресс показан на ступенях.
//! Контент — реальные словари корпуса; без корпуса тест пропускается.

use std::collections::BTreeMap;

use crate::dictionary::grammar::GRAMMAR_RULES;
use crate::dictionary::kanji::KANJI_DICTIONARY;
use crate::dictionary::vocabulary::word_steps::WordStepTable;
use crate::dictionary::vocabulary::word_steps_build::WORD_STEPS_FILE;
use crate::domain::user_to_json;
use crate::domain::{
    Card, NativeLanguage, ProgressCategory, Step, StepContent, StepProgress, User, UserRow,
    VocabularyCard,
};
use crate::traits::UserRepository;
use crate::use_cases::MarkCardAsKnownUseCase;
use crate::use_cases::tests::fixtures::InMemoryUserRepository;

/// Контент ступеней из реального корпуса: таблица ступеней слов, кандзи,
/// грамматика, счётчики.
fn real_step_content_or_skip() -> Option<StepContent> {
    crate::test_support::init_real_dictionaries();
    if !crate::test_support::real_dictionaries_ready() {
        return None;
    }
    let path = crate::corpus::cdn_dir().join(WORD_STEPS_FILE);
    if !crate::corpus::corpus_available("word steps", &path) {
        return None;
    }
    let json = std::fs::read_to_string(&path).expect("word_steps.json reads");
    let words = WordStepTable::parse(&json).expect("word_steps.json parses");
    let rules: Vec<&'static crate::dictionary::grammar::GrammarRule> =
        GRAMMAR_RULES.get()?.iter().collect();
    Some(StepContent::from_dictionaries(
        &words,
        KANJI_DICTIONARY.get(),
        rules,
    ))
}

/// Снимок колоды: ключ карты → (состояние FSRS, стабильность, сложность,
/// дата следующего повторения).
type DeckSnapshot = BTreeMap<String, String>;

fn snapshot(user: &User) -> DeckSnapshot {
    user.knowledge_set()
        .study_cards()
        .values()
        .map(|study_card| {
            let memory = study_card.memory();
            let state = memory
                .memory_state()
                .map(|state| format!("{state:?}"))
                .unwrap_or_default();
            let stability = memory
                .stability()
                .map(|s| format!("{s:?}"))
                .unwrap_or_default();
            let difficulty = memory
                .difficulty()
                .map(|d| format!("{d:?}"))
                .unwrap_or_default();
            let next = memory
                .next_review_date()
                .map(|date| date.to_rfc3339())
                .unwrap_or_default();
            (
                study_card.card().content_key(),
                format!("{state}|{stability}|{difficulty}|{next}"),
            )
        })
        .collect()
}

/// Слова чистой ступени A1-1 из таблицы: первое встречное.
fn first_clean_word(table: &WordStepTable, step: Step) -> Option<String> {
    table
        .iter()
        .find(|(_, level)| level.clean_step() == Some(step))
        .map(|(surface, _)| surface.to_string())
}

fn deck_user() -> User {
    let mut user = User::new(
        "migration@example.com".to_string(),
        NativeLanguage::Russian,
        None,
    );
    let result = VocabularyCard::from_text("私は本を読みます", &NativeLanguage::Russian);
    assert!(!result.cards.is_empty(), "deck must have cards");
    for vocab_card in result.cards {
        user.create_card(Card::Vocabulary(vocab_card))
            .expect("card is created");
    }
    user
}

#[tokio::test]
async fn jlpt_deck_keeps_cards_and_fsrs_state_when_level_moves_to_steps() {
    // Arrange — колода с известными и новыми картами, провода старого клиента.
    let Some(content) = real_step_content_or_skip() else {
        return;
    };
    let repo = InMemoryUserRepository::with_user(deck_user());
    let card_ids: Vec<_> = repo
        .get_current_user()
        .await
        .unwrap()
        .unwrap()
        .knowledge_set()
        .study_cards()
        .values()
        .map(|study_card| *study_card.card_id())
        .collect();
    let known_id = card_ids[0];
    MarkCardAsKnownUseCase::new(&repo)
        .execute(known_id)
        .await
        .expect("card is marked known");

    let before_user = repo.get_current_user().await.unwrap().unwrap();
    let before = snapshot(&before_user);

    // Старый клиент записал свою форму прогресса; после обновления колонка
    // читается новым клиентом.
    let mut wire = user_to_json(&before_user, "01G000000000000000WG000000").expect("wire json");
    wire["jlpt_progress"] = serde_json::json!(
        r#"{"levels":{"N5":{"kanji":{"learned":1,"total":1},"words":{"learned":1,"total":1},"grammar":{"learned":1,"total":1},"counters":{"learned":0,"total":0}}}}"#
            .to_string()
    );
    let row: UserRow = serde_json::from_value(wire).expect("row reads the legacy column");
    let mut migrated = row.to_user();
    assert_eq!(
        *migrated.step_progress(),
        StepProgress::new(),
        "legacy form reads as empty"
    );

    // Act
    migrated.recalculate_step_progress(&content);

    // Assert — колода и FSRS не тронуты, прогресс на ступенях.
    assert_eq!(snapshot(&migrated), before);
    let words = migrated.step_progress().counts(ProgressCategory::Words);
    assert!(
        words.learned.iter().sum::<u32>() >= 1,
        "the known card is counted"
    );
    assert_eq!(
        content.total_identities(crate::domain::StepCategory::Words),
        70_140
    );
}

#[test]
fn recalculation_counts_identity_once_and_keeps_examples_out() {
    // Arrange — семья 茶色/茶色い: одно написание в контенте, карта варианта.
    let mut content = StepContent::new();
    content.insert_word("茶色い", Step::B1_1);
    content.insert_kanji("色", Step::A1_2);
    content.insert_grammar("g1", Step::A2_1);
    let mut user = User::new("t@example.com".to_string(), NativeLanguage::Russian, None);
    let study_card = user
        .create_card(crate::use_cases::tests::fixtures::create_test_vocab_card(
            "茶色",
        ))
        .expect("card");
    user.mark_card_as_known(*study_card.card_id())
        .expect("known");

    // Act
    user.recalculate_step_progress(&content);
    let words = user.step_progress().counts(ProgressCategory::Words).clone();

    // Assert — идентичность закрыта картой варианта семьи.
    assert_eq!(words.learned[Step::B1_1.index()], 1);
    assert_eq!(words.total[Step::B1_1.index()], 1);
    assert_eq!(words.projected[Step::B1_1.index()], 0);
}

#[test]
fn learned_word_identity_opens_its_step() {
    // Arrange — A1-1 выучен целиком (2 из 2), A1-3 держат три новых слова.
    let mut content = StepContent::new();
    content.insert_word("猫", Step::A1_1);
    content.insert_word("犬", Step::A1_1);
    for word in ["魚", "鳥", "馬"] {
        content.insert_word(word, Step::A1_3);
    }
    let mut user = User::new("t@example.com".to_string(), NativeLanguage::Russian, None);
    for word in ["猫", "犬"] {
        let study_card = user
            .create_card(crate::use_cases::tests::fixtures::create_test_vocab_card(
                word,
            ))
            .expect("card");
        user.mark_card_as_known(*study_card.card_id())
            .expect("known");
    }

    // Act
    user.recalculate_step_progress(&content);

    // Assert — p(A1-2) = 100 %, p(A1-3) = 2/5 = 40 % < 50 %: слова на A1-3.
    assert_eq!(
        user.step_progress()
            .current_step_of(ProgressCategory::Words),
        Step::A1_3
    );
    assert_eq!(
        user.current_step(),
        Step::A1_1,
        "kanji and grammar hold the level"
    );
    assert_eq!(user.current_japanese_level(), Step::A1_1.approx_jlpt());
}

#[test]
fn table_lookup_finds_a_clean_word_of_a_step() {
    let table = WordStepTable::parse(
        r#"{"猫":{"s":"A1-1","f":2.0,"x":null},"犬":{"s":"B1-2","f":null,"x":null}}"#,
    )
    .expect("table");
    assert_eq!(first_clean_word(&table, Step::B1_2).as_deref(), Some("犬"));
    assert_eq!(first_clean_word(&table, Step::C2), None);
}
