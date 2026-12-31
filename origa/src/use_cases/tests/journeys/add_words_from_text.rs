//! Создание слов из текста: анализ → отбор → создание → повторный анализ
//! той же страницы (uwuwu#3461). Страница учебника — примеры N4 из
//! `tests/fixtures/textbook_page_n4.txt`.

use crate::domain::{Card, NativeLanguage, PartOfSpeech, User, VocabularyCard};
use crate::use_cases::addable_base_forms;
use crate::use_cases::tests::fixtures::{InMemoryUserRepository, real_dictionaries_or_skip};
use crate::use_cases::{AnalyzeTextForCardsUseCase, CreateCardsFromAnalysisUseCase, WordToCreate};
use std::collections::HashMap;

const PAGE: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/textbook_page_n4.txt"
));

fn create_repo() -> InMemoryUserRepository {
    InMemoryUserRepository::with_user(User::new(
        "test@example.com".to_string(),
        NativeLanguage::Russian,
        None,
    ))
}

fn card_word(card: &Card) -> String {
    match card {
        Card::Vocabulary(v) => v.word().text().to_string(),
        Card::Counter(c) => format!("counter:{}", c.suffix()),
        other => format!("{other:?}"),
    }
}

/// Шаг «Завести» модалки: отобранные (`is_addable`) основы с POS из анализа.
async fn create_selected(
    repo: &InMemoryUserRepository,
) -> crate::use_cases::CreateCardsFromAnalysisResult {
    let analysis = AnalyzeTextForCardsUseCase::new(repo)
        .execute(PAGE.to_string())
        .await
        .expect("analysis");
    let pos: HashMap<String, PartOfSpeech> = analysis
        .words
        .iter()
        .map(|w| (w.base_form.clone(), w.part_of_speech.clone()))
        .collect();
    let words: Vec<WordToCreate> = addable_base_forms(&analysis.words)
        .into_iter()
        .map(|base_form| WordToCreate {
            part_of_speech: pos.get(&base_form).cloned(),
            base_form,
        })
        .collect();
    CreateCardsFromAnalysisUseCase::new(repo)
        .execute(words, None)
        .await
        .expect("create")
}

#[tokio::test]
async fn textbook_page_create_then_reanalyze_reports_every_word() {
    real_dictionaries_or_skip!();
    crate::dictionary::counters::tests::init_test_counters();

    // Arrange
    let repo = create_repo();
    let analyzer = AnalyzeTextForCardsUseCase::new(&repo);

    // Act
    let before = analyzer
        .execute(PAGE.to_string())
        .await
        .expect("analysis 1");
    let result = create_selected(&repo).await;
    let after = analyzer
        .execute(PAGE.to_string())
        .await
        .expect("analysis 2");

    let created: Vec<String> = result
        .created_cards
        .iter()
        .map(|sc| card_word(sc.card()))
        .collect();
    let no_meaning: Vec<&str> = before
        .words
        .iter()
        .filter(|w| !w.is_known && w.meaning.is_none())
        .map(|w| w.base_form.as_str())
        .collect();
    let family_dup: Vec<&str> = before
        .words
        .iter()
        .filter(|w| !w.is_known && w.duplicate_in_selection)
        .map(|w| w.base_form.as_str())
        .collect();
    let still_new: Vec<&str> = after
        .words
        .iter()
        .filter(|w| !w.is_known)
        .map(|w| w.base_form.as_str())
        .collect();
    let addable =
        |r: &crate::use_cases::AnalyzeTextResult| r.words.iter().filter(|w| w.is_addable()).count();

    // Расхождение анализа и создания: основа одна токенизируется иначе.
    let respelled: Vec<(&str, String)> = before
        .words
        .iter()
        .filter(|w| w.is_addable())
        .filter_map(|w| {
            let card = VocabularyCard::from_text(&w.base_form, &NativeLanguage::Russian)
                .cards
                .into_iter()
                .next()?;
            let text = card.word().text().to_string();
            (text != w.base_form).then_some((w.base_form.as_str(), text))
        })
        .collect();

    // Отчёт для тела задачи: ORIGA_AUDIT_OUT=<файл>.
    if let Ok(path) = std::env::var("ORIGA_AUDIT_OUT") {
        let _ = std::fs::write(
            path,
            format!(
                "respelled_by_create={} {respelled:?}\n\
                 pass1: total={} known={} new_count={} addable={}\n\
                 new_without_meaning={} {no_meaning:?}\n\
                 new_family_duplicate={} {family_dup:?}\n\
                 created={}\n  {created:?}\n\
                 skipped={}\n  {:?}\n\
                 failed={}\n  {:?}\n\
                 pass2: total={} known={} new_count={} addable={}\n  still_new={still_new:?}\n",
                respelled.len(),
                before.total_found,
                before.known_count,
                before.new_count,
                addable(&before),
                no_meaning.len(),
                family_dup.len(),
                created.len(),
                result.skipped_words.len(),
                result.skipped_words,
                result.failed_words.len(),
                result.failed_words,
                after.total_found,
                after.known_count,
                after.new_count,
                addable(&after),
            ),
        );
    }

    // Assert: каждое отобранное слово учтено, ни одно не потеряно молча
    assert_eq!(
        created.len() + result.skipped_words.len() + result.failed_words.len(),
        addable(&before),
        "every selected word is accounted for"
    );
    assert!(
        result.failed_words.is_empty(),
        "addable words must not fail at create: {:?}",
        result.failed_words
    );
    // Остаток «новых» после прохода — ровно основы, которые создание
    // переименовало повторной токенизацией (анализ их не узнаёт).
    let respelled_bases: Vec<&str> = respelled.iter().map(|(base, _)| *base).collect();
    let mut still_new_sorted = still_new.clone();
    still_new_sorted.sort_unstable();
    let mut respelled_sorted = respelled_bases.clone();
    respelled_sorted.sort_unstable();
    assert_eq!(
        still_new_sorted, respelled_sorted,
        "only respelled bases stay new after one pass"
    );
    assert!(
        respelled.len() <= addable(&before) / 10,
        "respelling must stay a small residue: {} of {}",
        respelled.len(),
        addable(&before)
    );
}

/// Ожидание после «Завести»: повторный проход по той же странице не находит
/// ни одного слова к заведению. Сегодня красный: создание повторно
/// токенизирует основу и переименовывает карту (為る → 成る, 遠く → 遠い),
/// анализ продолжает считать исходную основу неизвестной. Правка — срез 3
/// плана (контракт `WordToCreate` в `origa/src/domain`), ждёт слова владельца.
#[tokio::test]
#[ignore = "uwuwu#3461 slice 3: create respells the analysis base; domain contract change pending owner consent"]
async fn textbook_page_second_pass_has_nothing_to_create() {
    real_dictionaries_or_skip!();
    crate::dictionary::counters::tests::init_test_counters();

    // Arrange
    let repo = create_repo();
    let analyzer = AnalyzeTextForCardsUseCase::new(&repo);

    // Act
    create_selected(&repo).await;
    let after = analyzer
        .execute(PAGE.to_string())
        .await
        .expect("analysis 2");

    // Assert
    let addable = after.words.iter().filter(|w| w.is_addable()).count();
    assert_eq!(
        addable, 0,
        "a second pass over the same page has nothing left to create"
    );
}
