//! WASM-тесты хранения для модалки заведения слов (uwuwu#3461): созданные
//! карты читаются обратно из реального локального хранилища (IndexedDB),
//! счётчик главной считается по перечитанному пользователю.
#![cfg(all(target_arch = "wasm32", test))]

use origa::domain::{NativeLanguage, compute_today_overview};
use origa::traits::UserRepository;
use origa::use_cases::addable_base_forms;
use origa::use_cases::{AnalyzeTextForCardsUseCase, CreateCardsFromAnalysisUseCase, WordToCreate};
use wasm_bindgen_test::*;

use crate::repository::HybridUserRepository;
use crate::test_support::{
    install_session_for_user, log_corpus_skip, require_dead_trailbase, require_tokenizer_or_skip,
    restore_pathname, test_user,
};

wasm_bindgen_test_configure!(run_in_browser);

const PAGE: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../origa/tests/fixtures/textbook_page_n4.txt"
));

/// Заведение страницы через реальный репозиторий: после записи повторное
/// чтение возвращает все созданные карты, счётчик «новые» растёт на число
/// созданных, повторный анализ не находит заведённых слов неизвестными.
#[wasm_bindgen_test]
async fn created_cards_survive_local_storage_and_lift_new_counter() {
    require_dead_trailbase().await;
    if !require_tokenizer_or_skip("add-words storage").await {
        return;
    }
    if let Err(e) = crate::loaders::data_loader::load_vocabulary().await {
        let message = format!("add-words storage: vocabulary dictionary unavailable: {e}");
        log_corpus_skip(&message);
        if option_env!("CI").is_some() {
            panic!("CI must have the vocabulary corpus: {message}");
        }
        return;
    }
    let window = web_sys::window().expect("window");
    let original_path = window.location().pathname().unwrap_or_default();

    // Arrange
    let mut user = test_user("add-words-storage@example.com");
    user.set_native_language(NativeLanguage::Russian);
    let repo = HybridUserRepository::new();
    repo.save(&user).await.expect("seed user");
    let session = install_session_for_user(&user);

    // Act
    let analyzer = AnalyzeTextForCardsUseCase::new(&repo);
    let before = analyzer
        .execute(PAGE.to_string())
        .await
        .expect("analysis 1");
    let pos: std::collections::HashMap<String, origa::domain::PartOfSpeech> = before
        .words
        .iter()
        .map(|w| (w.base_form.clone(), w.part_of_speech.clone()))
        .collect();
    let words: Vec<WordToCreate> = addable_base_forms(&before.words)
        .into_iter()
        .map(|base_form| WordToCreate {
            part_of_speech: pos.get(&base_form).cloned(),
            base_form,
        })
        .collect();
    // Удалённый push падает (TrailBase мёртв): use case отвечает `Err`,
    // но локальная запись остаётся — как на устройстве без сети.
    let create = CreateCardsFromAnalysisUseCase::new(&repo)
        .execute(words.clone(), None)
        .await;
    let created = words.len();
    let stored = repo
        .get_current_user()
        .await
        .expect("re-read")
        .expect("user");
    let after = analyzer
        .execute(PAGE.to_string())
        .await
        .expect("analysis 2");

    let before_cards = user.knowledge_set().study_cards().len();
    let stored_cards = stored.knowledge_set().study_cards().len();
    let overview_before = compute_today_overview(
        user.knowledge_set(),
        user.knowledge_set().lesson_history(),
        chrono::Utc::now(),
    );
    let overview_after = compute_today_overview(
        stored.knowledge_set(),
        stored.knowledge_set().lesson_history(),
        chrono::Utc::now(),
    );
    let still_new: Vec<String> = after
        .words
        .iter()
        .filter(|w| !w.is_known)
        .map(|w| w.base_form.clone())
        .collect();
    web_sys::console::log_1(
        &format!(
            "[audit] addable={} create_err={:?} stored_delta={} \
             new_counter {} -> {} pass2 new_count={} addable={} still_new={still_new:?}",
            words.len(),
            create.as_ref().err().map(|e| e.to_string()),
            stored_cards - before_cards,
            overview_before.new_count,
            overview_after.new_count,
            after.new_count,
            after.words.iter().filter(|w| w.is_addable()).count(),
        )
        .into(),
    );

    // Assert
    assert!(
        created >= 80,
        "fixture page must yield 80+ addable words, got {created}"
    );
    assert_eq!(
        stored_cards - before_cards,
        created,
        "local storage keeps every created card"
    );
    assert_eq!(
        overview_after.new_count - overview_before.new_count,
        created,
        "home counter grows by the created count"
    );
    // Остаток повторного прохода (переименованные основы) закреплён в
    // journey-тесте `origa`: `textbook_page_second_pass_has_nothing_to_create`.

    // Cleanup
    restore_pathname(&original_path);
    repo.delete(user.id()).await.expect("seeded user removed");
    drop(session);
}
