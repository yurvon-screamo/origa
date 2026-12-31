//! Хранилище контента JLPT и обёртка над ним (uwuwu#3104, NFT-3104-12):
//! пока контент не установлен, обёртка пропускает пересчёт и сохранённый
//! прогресс не меняет; первая установка побеждает, вторая отказывает.
//! Правило пересчёта в чистой форме проверяет `jlpt_progress_recalculation`.
//!
//! Отдельный бинарник: хранилище процесс-глобальное, один тест без
//! гонки между тестами.

// Test code: `unwrap()`/`expect()` are the assertion language of tests (clippy.toml
// exempts `#[test]` bodies; integration tests and their helpers are not `#[cfg(test)]`).
#![allow(clippy::unwrap_used, clippy::expect_used)]
use origa::domain::JapaneseLevel;
use origa::domain::{
    Card, JlptContent, NativeLanguage, Question, User, VocabularyCard, jlpt_content_or_default,
    loaded_jlpt_content, recalculate_jlpt_progress, recalculate_jlpt_progress_if_loaded,
    set_jlpt_content,
};

fn user_with_known_cards() -> User {
    let mut user = User::new(
        "store@example.com".to_string(),
        NativeLanguage::Russian,
        None,
    );
    for word in ["食べる", "飲む", "読む"] {
        let vocabulary = VocabularyCard::new_with_pos(
            Question::new(word.to_string()).expect("question"),
            None,
            None,
        );
        let study_card = user
            .create_card(Card::Vocabulary(vocabulary))
            .expect("card created");
        user.mark_card_as_known(*study_card.card_id())
            .expect("card marked known");
    }
    user
}

fn content_with_n5_kanji() -> JlptContent {
    let mut content = JlptContent::new();
    content.kanji_by_level.insert(
        JapaneseLevel::N5,
        ["食", "飲", "読"].map(String::from).into_iter().collect(),
    );
    content
}

#[test]
fn wrapper_skips_until_the_content_is_set_then_recalculates() {
    // A progress saved in an earlier session against real content.
    let mut user = user_with_known_cards();
    assert!(recalculate_jlpt_progress(
        &mut user,
        Some(&content_with_n5_kanji())
    ));
    let saved = user.jlpt_progress().clone();

    // Nothing is installed: the saved progress stays as it was.
    assert!(loaded_jlpt_content().is_none());
    assert!(!recalculate_jlpt_progress_if_loaded(&mut user));
    assert_eq!(user.jlpt_progress(), &saved);

    // The first installation wins, the second is refused.
    assert!(set_jlpt_content(JlptContent::new()));
    assert!(!set_jlpt_content(content_with_n5_kanji()));
    let loaded = loaded_jlpt_content().expect("installed content");
    assert!(std::ptr::eq(loaded, jlpt_content_or_default()));

    // The wrapper recounts against the installed (empty) content, the
    // same way the pure rule does.
    assert!(recalculate_jlpt_progress_if_loaded(&mut user));
    let mut expected = user_with_known_cards();
    assert!(recalculate_jlpt_progress(
        &mut expected,
        Some(&JlptContent::new())
    ));
    assert_eq!(user.jlpt_progress(), expected.jlpt_progress());
    assert_ne!(
        user.jlpt_progress(),
        &saved,
        "the empty installed content zeroes the saved counts"
    );
}
