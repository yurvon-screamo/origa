//! uwuwu#2128 — приёмка пользовательского пути «полоса счётных суффиксов
//! в профиле». Тест идёт через публичный API `User` и живой корпус
//! `counters/counters.json`: 14 суффиксов N4, у каждого 11 связок — те же
//! числа, что в симптоме «3/14».
//!
//! Слой: интеграция (домен + corpus-лоадер). Внутренние state-хуки
//! (`bindings_mut`, `study_cards_mut_for_test`) здесь недоступны намеренно:
//! проверяется состояние, которое реальный юзер может получить через
//! публичные методы. Юниты предикатов и строгой записи L-1 живут рядом с
//! кодом в `domain/user.rs` и `domain/knowledge/counter.rs`.

use origa::corpus::{cdn_dir, corpus_available};
use origa::dictionary::counters::{COUNTERS, init_counters};
use origa::domain::{Card, CounterCard, JapaneseLevel, JlptContent, NativeLanguage, User};

/// Живой реестр счётчиков. Без корпуса локально — легальный skip с маркером
/// (как в остальных corpus-фикстурах); в CI отсутствие корпуса — падение.
fn load_registry() -> Option<()> {
    let path = cdn_dir().join("counters").join("counters.json");
    if !corpus_available("counter_progress_2128", &path) {
        return None;
    }
    let json = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("counters corpus unreadable at {}: {e}", path.display()));
    let count = init_counters(&json)
        .unwrap_or_else(|e| panic!("counters corpus invalid at {}: {e}", path.display()));
    assert_eq!(count, 76, "corpus pin moved — revisit the 14/76 scenario");
    Some(())
}

/// Контент профиля ровно с 14 суффиксами N4 живых чисел датасета.
fn n4_content() -> JlptContent {
    let mut content = JlptContent::new();
    let set = content
        .counters_by_level
        .entry(JapaneseLevel::N4)
        .or_default();
    let entries = COUNTERS.get().expect("registry loaded");
    for entry in entries.iter().filter(|e| e.level() == JapaneseLevel::N4) {
        set.insert(entry.suffix().to_string());
    }
    assert_eq!(set.len(), 14, "N4 dataset denominator changed");
    content
}

/// Карта suffixes с полным циклом ревью связок: семантика остаётся новой,
/// все 11 ячеек прошли порог. Это состояние, которое дают успешные оценки
/// связок по контракту #415; достижимо через публичный API.
fn suffix_card_fully_reviewed(suffix: &str) -> Card {
    let mut counter = CounterCard::new(suffix);
    counter.ensure_registry_bindings();
    assert_eq!(counter.bindings().len(), 11, "suffix fixture: 11 bindings");
    counter.mark_all_bindings_known();
    assert!(
        counter
            .bindings()
            .iter()
            .all(|b| b.memory().is_known_card()),
        "precondition: all bindings known"
    );
    Card::Counter(counter)
}

fn suffix_card_fresh(suffix: &str) -> Card {
    let mut counter = CounterCard::new(suffix);
    counter.ensure_registry_bindings();
    assert_eq!(counter.bindings().len(), 11, "suffix fixture: 11 bindings");
    Card::Counter(counter)
}

fn counters_at_n4(user: &User) -> (usize, usize, usize) {
    let progress = user
        .jlpt_progress()
        .level_progress(JapaneseLevel::N4)
        .expect("N4 level present");
    (
        progress.counters.learned,
        progress.counters.projected,
        progress.counters.total,
    )
}

#[test]
fn tester_profile_counter_progress_grows_from_three_to_four_of_fourteen() {
    // Arrange — профиль с тремя суффиксами N4, у которых все связки пройдены,
    // и четвёртым, у которого связки ещё новички.
    if load_registry().is_none() {
        return;
    }
    let mut user = User::new(
        "tester@example.com".to_string(),
        NativeLanguage::Russian,
        None,
    );
    for suffix in ["度", "足", "通"] {
        user.create_card(suffix_card_fully_reviewed(suffix))
            .unwrap();
    }
    let pending = user.create_card(suffix_card_fresh("番")).unwrap();
    let content = n4_content();

    // Act 1 — заход на главную до окончания связок.
    user.recalculate_jlpt_progress(&content);
    let (learned_before, projected_before, total) = counters_at_n4(&user);
    println!(
        "PROFILE tile before: counters {learned_before} / {total} (projected {projected_before})"
    );

    // Act 2 — юзер дошёл до конца пачки 番: все 11 связок стали известны,
    // семантика карты при этом не тронута (контракт #415). Пересчёт при
    // следующем монтировании главной.
    user.update_card_content(*pending.card_id(), suffix_card_fully_reviewed("番"))
        .unwrap();
    assert!(
        user.knowledge_set()
            .study_cards()
            .get(pending.card_id())
            .is_some_and(|study| study.memory().is_new()),
        "семантика карты не менялась: рост обязан прийти от связок"
    );
    user.recalculate_jlpt_progress(&content);
    let (learned_after, projected_after, total_after) = counters_at_n4(&user);
    println!(
        "PROFILE tile after:  counters {learned_after} / {total_after} (projected {projected_after})"
    );

    // Assert — ровно тот видимый эффект из симптома: 3/14 → 4/14.
    assert_eq!((learned_before, total), (3, 14));
    assert_eq!((learned_after, total_after), (4, 14));
    assert_eq!(projected_before, 0);
    assert_eq!(projected_after, 0);
}

#[test]
fn tester_one_rated_binding_moves_suffix_into_in_flight_not_into_learned() {
    // Arrange — единственная карта N4 с одиннадцатью новыми связками.
    if load_registry().is_none() {
        return;
    }
    let mut user = User::new(
        "tester@example.com".to_string(),
        NativeLanguage::Russian,
        None,
    );
    let card = user.create_card(suffix_card_fresh("皿")).unwrap();
    let content = n4_content();

    // Act — реальная оценка одной связки через пользовательский путь.
    user.rate_counter_binding(*card.card_id(), 1, origa::domain::Rating::Good)
        .unwrap();
    user.recalculate_jlpt_progress(&content);

    // Assert — числитель не вырос, «призрачный» слой появился.
    let (learned, projected, total) = counters_at_n4(&user);
    assert_eq!(learned, 0, "одна оценка не делает суффикс изученным");
    assert_eq!(projected, 1, "одна не новая связка — «в работе»");
    assert_eq!(total, 14);
}

#[test]
fn tester_mark_as_known_keeps_growing_counter_learned() {
    // Arrange — новая карта суффикса N4.
    if load_registry().is_none() {
        return;
    }
    let mut user = User::new(
        "tester@example.com".to_string(),
        NativeLanguage::Russian,
        None,
    );
    let card = user.create_card(suffix_card_fresh("羽")).unwrap();
    let content = n4_content();

    // Act — существующий путь «Знаю» и пересчёт.
    user.mark_card_as_known(*card.card_id()).unwrap();
    user.recalculate_jlpt_progress(&content);

    // Assert — обратная совместимость: числитель растёт и без цикла связок.
    let (learned, projected, total) = counters_at_n4(&user);
    assert_eq!(learned, 1);
    assert_eq!(projected, 0);
    assert_eq!(total, 14);
}

#[test]
fn tester_repeated_home_visits_do_not_double_count_the_counter() {
    // Arrange — четыре suffixes, три из которых полностью пройдены.
    if load_registry().is_none() {
        return;
    }
    let mut user = User::new(
        "tester@example.com".to_string(),
        NativeLanguage::Russian,
        None,
    );
    for suffix in ["度", "足", "通"] {
        user.create_card(suffix_card_fully_reviewed(suffix))
            .unwrap();
    }
    let last = user.create_card(suffix_card_fully_reviewed("番")).unwrap();
    let content = n4_content();

    // Act — три возврата на главную подряд и замена контента карты.
    user.update_card_content(*last.card_id(), suffix_card_fully_reviewed("番"))
        .unwrap();
    user.recalculate_jlpt_progress(&content);
    user.recalculate_jlpt_progress(&content);
    user.recalculate_jlpt_progress(&content);

    // Assert — счётчик не удваивается, «в работе» остаётся пустым.
    assert_eq!(counters_at_n4(&user), (4, 0, 14));
}

#[test]
fn tester_empty_progress_content_does_not_break_recalculation() {
    // Arrange — профиль с выученным суффиксом и пустой контент (например,
    // до загрузки корпуса или после смены уровня).
    if load_registry().is_none() {
        return;
    }
    let mut user = User::new(
        "tester@example.com".to_string(),
        NativeLanguage::Russian,
        None,
    );
    user.create_card(suffix_card_fully_reviewed("度")).unwrap();

    // Act — пересчёт без всяких записей в контенте и повтор с контентом.
    user.recalculate_jlpt_progress(&JlptContent::new());
    let empty = {
        let level = user
            .jlpt_progress()
            .level_progress(JapaneseLevel::N4)
            .unwrap();
        (level.counters.learned, level.counters.total)
    };
    user.recalculate_jlpt_progress(&n4_content());

    // Assert — пустой контент не падает и не оставляет призрачных чисел;
    // после возврата контента счётчик восстанавливается.
    assert_eq!(empty, (0, 0));
    assert_eq!(counters_at_n4(&user), (1, 0, 14));
}

#[test]
fn tester_counter_without_bindings_is_ignored() {
    // Arrange — карта суффикса без засеянных ячеек (редкий мигрировавший
    // профиль): пустой набор не имеет доказательства знания.
    if load_registry().is_none() {
        return;
    }
    let mut user = User::new(
        "tester@example.com".to_string(),
        NativeLanguage::Russian,
        None,
    );
    // 度 есть в контенте N4 — карта не отфильтруется по уровню.
    user.create_card(Card::Counter(CounterCard::new("度")))
        .unwrap();

    // Act
    user.recalculate_jlpt_progress(&n4_content());

    // Assert — пустой набор не попал ни в числитель, ни в «работу».
    assert_eq!(counters_at_n4(&user), (0, 0, 14));
}

#[test]
fn tester_other_categories_stay_on_card_memory_after_counter_change() {
    // Arrange — суффикс с известными связками, слово с известной семантикой
    // и слово после одной оценки (граница категорий не сдвигается).
    if load_registry().is_none() {
        return;
    }
    let mut user = User::new(
        "tester@example.com".to_string(),
        NativeLanguage::Russian,
        None,
    );
    user.create_card(suffix_card_fully_reviewed("度")).unwrap();
    let known_word = user
        .create_card(Card::Vocabulary(
            origa::domain::VocabularyCard::new_with_pos(
                origa::domain::Question::new("猫".to_string()).unwrap(),
                None,
                None,
            ),
        ))
        .unwrap();
    user.mark_card_as_known(*known_word.card_id()).unwrap();

    let mut content = n4_content();
    content
        .words_by_level
        .entry(JapaneseLevel::N4)
        .or_default()
        .insert("猫".to_string());

    // Act
    user.recalculate_jlpt_progress(&content);

    // Assert — суффикс в своей полосе, слово — в полосе слов, общий процент
    // по-прежнему не включает счётчики.
    let n4 = user
        .jlpt_progress()
        .level_progress(JapaneseLevel::N4)
        .unwrap();
    assert_eq!(n4.counters.learned, 1);
    assert_eq!(n4.counters.total, 14);
    assert_eq!(n4.words.learned, 1);
    assert_eq!(n4.words.projected, 0);
    // Общий процент — среднее трёх категорий без счётчиков и без их
    // «призрачного» слоя: 100% слов / 3 = 33.33%, а не 1/14.
    assert!((n4.overall_percentage() - 100.0 / 3.0).abs() < 0.01);
    assert!((n4.overall_projected_percentage() - 100.0 / 3.0).abs() < 0.01);
}
