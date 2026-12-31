//! uwuwu#2128 — приёмка пользовательского пути «полоса счётных суффиксов
//! в профиле». Тест идёт через публичный API `User` и собственный реестр
//! счётчиков: 14 суффиксов N4, у каждого 11 связок — те же числа, что в
//! симптоме «3/14», но без зависимости от продового корпуса.
//!
//! Слой: интеграция (домен + загрузчик реестра). Внутренние хуки
//! (`bindings_mut`, `study_cards_mut_for_test`) здесь недоступны намеренно:
//! проверяется состояние, которое реальный юзер может получить через
//! публичные методы и сериализацию карты. Юниты предикатов и строгой
//! записи L-1 живут рядом с кодом в `domain/user.rs`.

// Test code: `unwrap()`/`expect()` are the assertion language of tests (clippy.toml
// exempts `#[test]` bodies; integration tests and their helpers are not `#[cfg(test)]`).
#![allow(clippy::unwrap_used, clippy::expect_used)]
use std::sync::Once;

use origa::dictionary::counters::init_counters;
use origa::domain::{
    Card, CounterBindingMemory, CounterCard, JapaneseLevel, JlptContent, NativeLanguage, User,
};

static REGISTRY: Once = Once::new();

/// Собственный реестр в формате `counters.json`: 14 суффиксов уровня N4,
/// у каждого 11 ячеек. Один вызов на процесс — `COUNTERS` — это `OnceLock`.
fn init_fixture() {
    REGISTRY.call_once(|| {
        let counters: Vec<_> = [
            "度", "足", "通", "番", "皿", "羽", "枚", "回", "匹", "冊", "台", "頭", "着", "杯",
        ]
        .iter()
        .map(|suffix| {
            let readings: Vec<_> = (1..=10)
                .chain(std::iter::once(0))
                .map(|number| {
                    serde_json::json!({
                        "number": number,
                        "reading": format!("r{number}"),
                        "irregular": false,
                    })
                })
                .collect();
            serde_json::json!({
                "suffix": suffix,
                "level": "N4",
                "glosses": {},
                "readings": readings,
            })
        })
        .collect();
        let json = serde_json::json!({ "counters": counters }).to_string();
        let count = init_counters(&json).expect("fixture registry parses");
        assert_eq!(count, 14, "fixture denominator");
    });
}

/// Контент профиля ровно с 14 суффиксов N4 собственной фикстуры.
fn n4_content() -> JlptContent {
    let mut content = JlptContent::new();
    let set = content
        .counters_by_level
        .entry(JapaneseLevel::N4)
        .or_default();
    for suffix in [
        "度", "足", "通", "番", "皿", "羽", "枚", "回", "匹", "冊", "台", "頭", "着", "杯",
    ] {
        set.insert(suffix.to_string());
    }
    content
}

/// Карта суффиксов с полным циклом ревью связок: семантика остаётся новой,
/// все 11 ячеек прошли порог. Это состояние, которое дают успешные оценки
/// связок по контракту #415; достижимо через публичный API.
fn suffix_card_fully_reviewed(suffix: &str) -> CounterCard {
    let mut counter = CounterCard::new(suffix);
    counter.ensure_registry_bindings();
    assert_eq!(counter.bindings().len(), 11, "fixture: 11 bindings");
    counter.mark_all_bindings_known();
    assert!(
        counter
            .bindings()
            .iter()
            .all(|binding| binding.memory().is_known_card()),
        "precondition: all bindings known"
    );
    counter
}

fn suffix_card_fresh(suffix: &str) -> CounterCard {
    let mut counter = CounterCard::new(suffix);
    counter.ensure_registry_bindings();
    assert_eq!(counter.bindings().len(), 11, "fixture: 11 bindings");
    counter
}

/// Сериализованная карта, в которой одна ячейка заменена новой. `number`
/// сохраняется или подменяется сиротой — состояние строится без тестовых
/// хуков: `CounterBindingMemory` публично сериализуется.
fn card_with_one_unknown_binding(suffix: &str, orphan: bool) -> CounterCard {
    let mut value = serde_json::to_value(suffix_card_fully_reviewed(suffix)).unwrap();
    let bindings = value["bindings"].as_array_mut().unwrap();
    assert_eq!(bindings.len(), 11);
    let number = if orphan {
        99
    } else {
        bindings[0]["number"].as_u64().unwrap() as u8
    };
    bindings[0] = serde_json::to_value(CounterBindingMemory::new(number)).unwrap();
    serde_json::from_value(value).unwrap()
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
fn profile_counter_progress_grows_from_three_to_four_of_fourteen() {
    // Arrange — профиль с тремя суффиксами, у которых все связки пройдены,
    // и четвёртым, у которого связки ещё новые.
    init_fixture();
    let mut user = User::new(
        "tester@example.com".to_string(),
        NativeLanguage::Russian,
        None,
    );
    for suffix in ["度", "足", "通"] {
        user.create_card(Card::Counter(suffix_card_fully_reviewed(suffix)))
            .unwrap();
    }
    let pending = user
        .create_card(Card::Counter(suffix_card_fresh("番")))
        .unwrap();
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
    user.update_card_content(
        *pending.card_id(),
        Card::Counter(suffix_card_fully_reviewed("番")),
    )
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
fn partially_known_bindings_keep_suffix_out_of_learned() {
    // Arrange — десять известных ячеек и одна новая вместо известной.
    init_fixture();
    let mut user = User::new(
        "tester@example.com".to_string(),
        NativeLanguage::Russian,
        None,
    );
    user.create_card(Card::Counter(card_with_one_unknown_binding("番", false)))
        .unwrap();

    // Act — пересчёт после частичной обученности связок.
    user.recalculate_jlpt_progress(&n4_content());

    // Assert — не все ячейки известны: суффикс остаётся только «в работе».
    // Тест ловит ослабление правила до «известна хотя бы одна связка».
    assert_eq!(counters_at_n4(&user), (0, 1, 14));
}

#[test]
fn new_orphan_binding_keeps_suffix_out_of_learned() {
    // Arrange — все ячейки реестра известны, но одна заменена новой
    // сиротой (числа нет в реестре).
    init_fixture();
    let mut user = User::new(
        "tester@example.com".to_string(),
        NativeLanguage::Russian,
        None,
    );
    user.create_card(Card::Counter(card_with_one_unknown_binding("皿", true)))
        .unwrap();

    // Act — пересчёт прогресса.
    user.recalculate_jlpt_progress(&n4_content());

    // Assert — сирота — обычная ячейка: суффикс остаётся «в работе».
    assert_eq!(counters_at_n4(&user), (0, 1, 14));
}

#[test]
fn one_rated_binding_moves_suffix_into_in_flight_not_into_learned() {
    // Arrange — единственная карта N4 с одиннадцатью новыми связками.
    init_fixture();
    let mut user = User::new(
        "tester@example.com".to_string(),
        NativeLanguage::Russian,
        None,
    );
    let card = user
        .create_card(Card::Counter(suffix_card_fresh("羽")))
        .unwrap();

    // Act — реальная оценка одной связки через пользовательский путь.
    user.rate_counter_binding(*card.card_id(), 1, origa::domain::Rating::Good)
        .unwrap();
    user.recalculate_jlpt_progress(&n4_content());

    // Assert — числитель не вырос, «призрачный» слой появился.
    let (learned, projected, total) = counters_at_n4(&user);
    assert_eq!(learned, 0, "одна оценка не делает суффикс изученным");
    assert_eq!(projected, 1, "одна не новая связка — «в работе»");
    assert_eq!(total, 14);
}

#[test]
fn every_binding_rated_once_stays_out_of_learned_until_known_threshold() {
    // Arrange — новая карта суффикса N4 с одиннадцатью новыми связками.
    init_fixture();
    let mut user = User::new(
        "tester@example.com".to_string(),
        NativeLanguage::Russian,
        None,
    );
    let card = user
        .create_card(Card::Counter(suffix_card_fresh("枚")))
        .unwrap();
    let card_id = *card.card_id();

    // Act — один Good на каждую связку: первая оценка
    // сидирует stability 3.0, порог известности
    // 21.0 ещё не пройден (вариант А, запись L-1).
    let numbers: Vec<u8> = match user.knowledge_set().study_cards()[&card_id].card() {
        Card::Counter(counter) => counter.bindings().iter().map(|b| b.number()).collect(),
        _ => panic!("precondition: counter card"),
    };
    for number in numbers {
        user.rate_counter_binding(card_id, number, origa::domain::Rating::Good)
            .unwrap();
    }
    {
        let counter = match user.knowledge_set().study_cards()[&card_id].card() {
            Card::Counter(counter) => counter,
            _ => panic!("precondition: counter card"),
        };
        assert!(
            counter
                .bindings()
                .iter()
                .all(|b| !b.memory().is_new() && !b.memory().is_known_card()),
            "precondition: every binding rated but below the known threshold"
        );
    }
    user.recalculate_jlpt_progress(&n4_content());

    // Assert — все связки оценены, но порог не пройден:
    // числитель не растёт, суффикс в «работе».
    assert_eq!(counters_at_n4(&user), (0, 1, 14));
}

#[test]
fn mark_as_known_keeps_growing_counter_learned() {
    // Arrange — новая карта суффиксов N4.
    init_fixture();
    let mut user = User::new(
        "tester@example.com".to_string(),
        NativeLanguage::Russian,
        None,
    );
    let card = user
        .create_card(Card::Counter(suffix_card_fresh("杯")))
        .unwrap();

    // Act — существующий путь «Знаю» и пересчёт.
    user.mark_card_as_known(*card.card_id()).unwrap();
    user.recalculate_jlpt_progress(&n4_content());

    // Assert — обратная совместимость: числитель растёт и без цикла связок.
    assert_eq!(counters_at_n4(&user), (1, 0, 14));
}

#[test]
fn repeated_home_visits_do_not_double_count_the_counter() {
    // Arrange — четыре полностью пройденных суффикса.
    init_fixture();
    let mut user = User::new(
        "tester@example.com".to_string(),
        NativeLanguage::Russian,
        None,
    );
    for suffix in ["度", "足", "通"] {
        user.create_card(Card::Counter(suffix_card_fully_reviewed(suffix)))
            .unwrap();
    }
    user.create_card(Card::Counter(suffix_card_fully_reviewed("番")))
        .unwrap();
    let content = n4_content();

    // Act — три возврата на главную подряд.
    user.recalculate_jlpt_progress(&content);
    user.recalculate_jlpt_progress(&content);
    user.recalculate_jlpt_progress(&content);

    // Assert — счётчик не удваивается, «в работе» остаётся пустым.
    assert_eq!(counters_at_n4(&user), (4, 0, 14));
}

#[test]
fn empty_progress_content_does_not_break_recalculation() {
    // Arrange — профиль с выученным суффиксом и пустой контент (например,
    // до загрузки корпуса или после смены уровня).
    init_fixture();
    let mut user = User::new(
        "tester@example.com".to_string(),
        NativeLanguage::Russian,
        None,
    );
    user.create_card(Card::Counter(suffix_card_fully_reviewed("度")))
        .unwrap();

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
fn other_categories_stay_on_card_memory_after_counter_change() {
    // Arrange — суффикс с известными связками и слово, отмеченное «Знаю»
    // (граница категорий не сдвигается).
    init_fixture();
    let mut user = User::new(
        "tester@example.com".to_string(),
        NativeLanguage::Russian,
        None,
    );
    user.create_card(Card::Counter(suffix_card_fully_reviewed("度")))
        .unwrap();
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
