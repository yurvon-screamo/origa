//! Хранилище контента JLPT и правило пересчёта прогресса (uwuwu#3104,
//! NFT-3104-12). Механика JLPT под замену, uwuwu#3164: правило собрано в
//! одном месте, чтобы замена его нашла.
//!
//! Правило тестируется в чистой форме с параметром `Option<&JlptContent>`:
//! обёртка над хранилищем устанавливается один раз за процесс, тесты идут
//! в потоках.

// Test code: `unwrap()`/`expect()` are the assertion language of tests (clippy.toml
// exempts `#[test]` bodies; integration tests and their helpers are not `#[cfg(test)]`).
#![allow(clippy::unwrap_used, clippy::expect_used)]
use origa::domain::JapaneseLevel;
use origa::domain::{
    Card, JlptContent, NativeLanguage, Question, User, VocabularyCard, recalculate_jlpt_progress,
};

fn user_with_known_card() -> User {
    let mut user = User::new(
        "test@example.com".to_string(),
        NativeLanguage::Russian,
        None,
    );
    for word in ["食べる", "飲む", "読む"] {
        let vocabulary = VocabularyCard::new_with_pos(
            Question::new(word.to_string()).expect("question"),
            None,
            None,
        );
        let card = Card::Vocabulary(vocabulary);
        let study_card = user.create_card(card).expect("card created");
        user.mark_card_as_known(*study_card.card_id())
            .expect("card marked known");
    }
    user
}

fn content_with_n5_words() -> JlptContent {
    let mut content = JlptContent::new();
    content.kanji_by_level.insert(
        JapaneseLevel::N5,
        [
            "日".to_string(),
            "月".to_string(),
            "火".to_string(),
            "水".to_string(),
        ]
        .into_iter()
        .collect(),
    );
    content
}

#[test]
fn without_content_the_progress_is_not_touched() {
    let mut user = user_with_known_card();
    let before = format!("{:?}", user.jlpt_progress());

    let recalculated = recalculate_jlpt_progress(&mut user, None);

    assert!(!recalculated);
    assert_eq!(format!("{:?}", user.jlpt_progress()), before);
}

#[test]
fn with_content_the_progress_is_recalculated() {
    let mut user = user_with_known_card();
    let before = format!("{:?}", user.jlpt_progress());

    let recalculated = recalculate_jlpt_progress(&mut user, Some(&content_with_n5_words()));

    assert!(recalculated);
    assert_ne!(format!("{:?}", user.jlpt_progress()), before);
}
