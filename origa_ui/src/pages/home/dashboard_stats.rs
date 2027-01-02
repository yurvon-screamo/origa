use chrono::{Datelike, TimeZone};
use origa::domain::{
    Card, CardType, DailyHistoryItem, KnowledgeSet, NativeLanguage, NewCardsHorizon,
    new_cards_horizon,
};

use crate::pages::shared::format_answer_text;
use origa::domain::local_day::DayClock;
use origa::domain::whole_days_until;

pub(crate) const RU_MONTHS_SHORT: [&str; 12] = [
    "янв", "фев", "мар", "апр", "май", "июн", "июл", "авг", "сен", "окт", "ноя", "дек",
];
pub(crate) const EN_MONTHS_SHORT: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

#[derive(Clone)]
pub struct RecentlyStudiedItem {
    pub card_id: String,
    pub card_type: String,
    pub japanese: String,
    pub meaning: String,
    pub reading: Option<String>,
    pub short_description: Option<String>,
    pub example_sentence_id: Option<u32>,
    /// Целевое слово карточки примера: подсветка в предложении (uwuwu#3573).
    pub example_word: Option<String>,
}

/// Один день графика активности (30-дневный MultiLineChart на home).
#[derive(Clone)]
pub struct ActivityDataPoint {
    pub date_label: String,
    pub learned: f64,
    pub in_progress: f64,
    pub new_count: f64,
    pub difficult: f64,
}

/// Активность по последним 30 дням истории: только дни с записями,
/// подписи «14 окт» / «14 Oct» в языке юзера (наработка #528-era).
pub fn compute_30day_chart_data(
    history: &[DailyHistoryItem],
    lang: &NativeLanguage,
    clock: &DayClock,
) -> Vec<ActivityDataPoint> {
    let mut items: Vec<_> = history.to_vec();
    items.sort_by_key(|a| a.timestamp());

    let start = items.len().saturating_sub(30);
    items
        .into_iter()
        .skip(start)
        .map(|item| {
            // Подпись — дата учебного дня айтема (локальные 04:00 открытия).
            let date = clock.day_of(item.timestamp()).date();
            let day = date.day();
            let month_idx = (date.month0() as usize).min(11);
            let month_str = match lang {
                NativeLanguage::Russian => RU_MONTHS_SHORT[month_idx],
                _ => EN_MONTHS_SHORT[month_idx],
            };
            ActivityDataPoint {
                date_label: format!("{} {}", day, month_str),
                learned: item.known_words() as f64,
                in_progress: item.in_progress_words() as f64,
                new_count: item.new_words() as f64,
                difficult: item.high_difficulty_words() as f64,
            }
        })
        .collect()
}

pub fn compute_studied_today(
    knowledge_set: &KnowledgeSet,
    lang: &NativeLanguage,
    clock: &DayClock,
) -> Vec<RecentlyStudiedItem> {
    // Which cards count as «studied today» is a domain rule
    // (`KnowledgeSet::studied_today`); the UI passes the study-day context
    // and projects each card into a display row (uwuwu#3102, uwuwu#3568).
    knowledge_set
        .studied_today(clock)
        .into_iter()
        .map(|sc| {
            let card = sc.card();

            let japanese = match card {
                // Карточка примера (uwuwu#3573): заголовок — само
                // предложение из кэша деталей, как на странице «Примеры»;
                // слово заголовком не пишется. До загрузки куска — пусто,
                // список дополняется после дозагрузки.
                Card::Example(e) => {
                    origa::dictionary::example::get_cached_example_detail(e.sentence_id())
                        .map(|detail| detail.text)
                        .unwrap_or_default()
                },
                _ => card
                    .question(lang)
                    .map(|q| q.text().to_string())
                    .unwrap_or_else(|_| match card {
                        Card::Vocabulary(v) => v.word().text().to_string(),
                        Card::Kanji(k) => k.kanji().text().to_string(),
                        Card::Grammar(g) => g.rule_id().to_string(),
                        Card::Phrase(p) => p.phrase_id().to_string(),
                        Card::Counter(c) => c.suffix().to_string(),
                        Card::Example(e) => e.word().to_string(),
                    }),
            };

            // Карточка примера (uwuwu#3488): доменный ответ урока для
            // примера — поверхность слова, она не значение. Значение —
            // перевод предложения из кэша деталей примеров (тот же
            // источник, что страница «Примеры»); без деталей — пусто, и
            // строка значения скрыта. Дозагрузка — `studied_today_examples`.
            let (example_sentence_id, example_word) = match card {
                Card::Example(e) => (Some(e.sentence_id()), Some(e.word().to_string())),
                _ => (None, None),
            };
            let meaning = match example_sentence_id {
                Some(sentence_id) => {
                    origa::dictionary::example::get_cached_example_detail(sentence_id)
                        .and_then(|detail| detail.translation(lang).map(str::to_string))
                        .unwrap_or_default()
                },
                None => format_answer_text(card, lang),
            };

            let card_type = match CardType::from(card) {
                CardType::Kanji => "kanji",
                CardType::Vocabulary => "vocabulary",
                CardType::Grammar => "grammar",
                CardType::Phrase => "vocabulary",
                CardType::Counter => "counter",
                // Пример — своя плашка «Примеры» (uwuwu#3573): раньше
                // сворачивался в «Слова», и карточка примера читалась как
                // карточка слова.
                CardType::Example => "example",
            };

            let (reading, short_description) = match card {
                Card::Kanji(k) => {
                    let on = k.on_readings();
                    let kun = k.kun_readings();
                    let reading = if on.is_empty() && kun.is_empty() {
                        None
                    } else {
                        let parts: Vec<String> = on.iter().chain(kun.iter()).cloned().collect();
                        Some(parts.join("、"))
                    };
                    (reading, None)
                },
                Card::Grammar(g) => {
                    let short_desc = g
                        .short_description(lang)
                        .ok()
                        .map(|answer| answer.text_projection());
                    (None, short_desc)
                },
                _ => (None, None),
            };

            RecentlyStudiedItem {
                card_id: sc.card_id().to_string(),
                card_type: card_type.to_string(),
                japanese,
                meaning,
                reading,
                short_description,
                example_sentence_id,
                example_word,
            }
        })
        .collect()
}

#[derive(Clone, Default)]
pub struct CompletionForecast {
    pub days_remaining: Option<usize>,
    pub is_all_studied: bool,
    pub target_date_label: String,
}

pub fn compute_completion_forecast(
    knowledge_set: &KnowledgeSet,
    history: &[DailyHistoryItem],
    lang: &NativeLanguage,
) -> CompletionForecast {
    use origa::domain::estimate_completion_date;

    let new_cards_remaining = knowledge_set.study_totals().new_remaining;
    let is_all_studied = knowledge_set.is_all_studied();

    let (days_remaining, target_date_label) = if new_cards_remaining > 0 {
        let clock = DayClock::ambient();
        match estimate_completion_date(history, new_cards_remaining, &clock) {
            Some(date) => {
                let local = chrono::Local.from_utc_datetime(&date.naive_utc());
                let day = local.day();
                let month_idx = (local.month0() as usize).min(11);
                let month_str = match lang {
                    NativeLanguage::Russian => RU_MONTHS_SHORT[month_idx],
                    _ => EN_MONTHS_SHORT[month_idx],
                };
                let date_label = format!("~{} {}", day, month_str);

                let days = whole_days_until(date, chrono::Utc::now());

                (Some(days), date_label)
            },
            None => (None, String::new()),
        }
    } else {
        (None, String::new())
    };

    CompletionForecast {
        days_remaining,
        is_all_studied,
        target_date_label,
    }
}

/// Горизонт новых карт для шапки Главной: тот же расчёт и тот же порядок
/// причин, что открывает руку знакомства (uwuwu#2995).
pub fn compute_new_cards_horizon(user: &origa::domain::User) -> NewCardsHorizon {
    new_cards_horizon(user.knowledge_set(), user.daily_new_remaining())
}

#[cfg(test)]
mod tests {
    use super::*;
    use origa::domain::{
        Card, CounterCard, ExampleCard, KnowledgeSet, NativeLanguage, Question, RateMode, Rating,
        RatingContext, User, VocabularyCard,
    };

    fn set_with_new_cards(n: usize) -> KnowledgeSet {
        let mut set = KnowledgeSet::new();
        for i in 0..n {
            let vocab = VocabularyCard::new_with_pos(
                Question::new(format!("word{i}")).unwrap(),
                None,
                None,
            );
            let _ = set.create_card(Card::Vocabulary(vocab));
        }
        set
    }

    #[test]
    fn completion_forecast_empty_set_is_not_all_studied() {
        let set = KnowledgeSet::new();
        let forecast = compute_completion_forecast(&set, &[], &NativeLanguage::English);
        assert!(!forecast.is_all_studied, "no cards → not all studied");
        assert_eq!(forecast.target_date_label, "");
    }

    #[test]
    fn completion_forecast_new_cards_remaining_is_not_all_studied() {
        let set = set_with_new_cards(3);
        let forecast = compute_completion_forecast(&set, &[], &NativeLanguage::English);
        assert!(!forecast.is_all_studied, "new cards remain → not done");
        // Without history the completion date is not estimable.
        assert_eq!(forecast.days_remaining, None);
    }

    #[test]
    fn completion_forecast_all_cards_reviewed_is_all_studied() {
        let mut set = set_with_new_cards(2);
        // Mark every card as known — no new cards remain.
        for (id, _) in set.study_cards().clone() {
            let _ = set.mark_card_as_known(id);
        }
        let forecast = compute_completion_forecast(&set, &[], &NativeLanguage::English);
        assert!(forecast.is_all_studied, "everything reviewed → done");
    }

    #[test]
    fn studied_today_excludes_phrase_cards_and_old_reviews() {
        let set = set_with_new_cards(2);
        // No review dates → nothing studied today.
        let items = compute_studied_today(&set, &NativeLanguage::English, &DayClock::ambient());
        assert!(
            items.is_empty(),
            "cards without a review date are not 'studied today'"
        );
    }

    fn user_with_card(card: Card) -> User {
        let mut user = User::new(
            "tester@origa.local".to_string(),
            NativeLanguage::English,
            None,
        );
        user.create_card(card).expect("card must be created");
        user
    }

    /// Единая фикстура счётчиков (uwuwu#2487): счётчик после руки —
    /// в долге (новички при наступившем семантическом сроке), рука в
    /// «сегодня» не попадает (доменный контракт: тренировка — не ревью);
    /// после пачки новичка-связок со всеми Good долг уходит, а карта
    /// появляется в «сегодня» ровно один раз — по дате связки.
    #[test]
    fn newcomer_counter_pack_moves_from_due_to_studied_today() {
        // Arrange
        origa::dictionary::counters::init_minimal_counters();
        let mut counter = CounterCard::new("本");
        counter.ensure_registry_bindings();
        let mut set = KnowledgeSet::new();
        let created = set
            .create_card(Card::Counter(counter))
            .expect("card created");
        let card_id = *created.card_id();
        set.complete_acquaintance_hand(&[card_id], chrono::Utc::now() - chrono::Duration::days(1))
            .expect("hand completion seeds the semantic date");

        // Assert (до пачки): «сегодня» пуст.
        assert!(
            compute_studied_today(&set, &NativeLanguage::English, &DayClock::ambient()).is_empty(),
            "the acquaintance hand is training, not a review today"
        );

        // Act: пачка — все связки оценены Good (первая оценка каждой
        // идёт сид-путём).
        let numbers: Vec<u8> = match set.study_cards()[&card_id].card() {
            Card::Counter(c) => c.bindings().iter().map(|b| b.number()).collect(),
            other => panic!("expected counter card, got {other:?}"),
        };
        for number in numbers {
            set.rate_counter_binding(card_id, number, Rating::Good)
                .expect("binding rated");
        }

        // Assert (после пачки): «сегодня» содержит карту один раз.
        let studied = compute_studied_today(&set, &NativeLanguage::English, &DayClock::ambient());
        assert_eq!(
            studied
                .iter()
                .filter(|item| item.card_id == card_id.to_string())
                .count(),
            1,
            "counter appears in studied-today exactly once, by its bindings"
        );
    }

    /// Карточка примера в «Изучали сегодня» (uwuwu#3488): значение —
    /// перевод предложения из кэша деталей примеров, а не поверхность
    /// слова (`Card::Example::answer` для урока остаётся словом). Без
    /// деталей в кэше значение пустое, и строка значения скрыта.
    #[test]
    fn studied_today_example_card_shows_sentence_translation_not_word() {
        // Arrange
        let _guard = crate::loaders::example_loader::example_store_lock();
        origa::dictionary::example::reset_example_data_for_test();
        origa::dictionary::example::cache_example_details(
            r#"[{"i":0,"x":"海が深い。","ru":"Море глубокое.","en":"The sea is deep."}]"#,
        )
        .expect("chunk caches");
        let mut user = user_with_card(Card::Example(ExampleCard::new("深い", 0)));
        user.create_card(Card::Example(ExampleCard::new("首相", 2500)))
            .expect("second card created");
        let ids: Vec<_> = user.knowledge_set().study_cards().keys().copied().collect();
        for card_id in ids {
            user.rate_card(
                card_id,
                Rating::Good,
                RateMode::StandardLesson,
                RatingContext::Explicit,
            )
            .expect("example card rated");
        }

        // Act
        let studied = compute_studied_today(
            user.knowledge_set(),
            &NativeLanguage::Russian,
            &DayClock::ambient(),
        );

        // Assert
        let item_of = |word: &str| {
            studied
                .iter()
                .find(|item| item.example_word.as_deref() == Some(word))
                .cloned()
                .unwrap_or_else(|| panic!("no studied-today item for {word}"))
        };
        let deep = item_of("深い");
        assert_eq!(deep.meaning, "Море глубокое.");
        // uwuwu#3573: the title is the example sentence itself, with the
        // word kept only for the highlight, and the badge is «Примеры».
        assert_eq!(deep.japanese, "海が深い。");
        assert_eq!(deep.card_type, "example");
        let prime = item_of("首相");
        assert_eq!(
            prime.meaning, "",
            "no cached details → empty meaning, never the word"
        );
        assert_eq!(
            prime.japanese, "",
            "no cached details → empty title, never the word"
        );
        assert_eq!(
            studied
                .iter()
                .filter(|item| item.example_sentence_id.is_some())
                .count(),
            2,
            "both example cards carry their sentence id for the backfill"
        );
    }

    /// Ветка семантической даты «сегодня» у счётчика (пин тестера,
    /// uwuwu#2487): карта, оценённая по семантике сегодня и не имеющая
    /// сегодняшних связок, всё равно попадает в «Изучали сегодня» —
    /// ровно один раз. Без семантической ветки в `studied_today_date`
    /// счётчик выпадал бы из списка.
    #[test]
    fn studied_today_includes_counter_by_semantic_review_date() {
        // Arrange
        let mut user = user_with_card(Card::Counter(CounterCard::new("つ")));
        let card_id = *user.knowledge_set().study_cards().keys().next().unwrap();

        // Act: только семантическая оценка, связки не тронуты.
        user.rate_card(
            card_id,
            Rating::Good,
            RateMode::StandardLesson,
            RatingContext::Explicit,
        )
        .expect("semantic rating succeeds");

        // Assert
        let studied = compute_studied_today(
            user.knowledge_set(),
            &NativeLanguage::English,
            &DayClock::ambient(),
        );
        assert_eq!(
            studied
                .iter()
                .filter(|item| item.card_id == card_id.to_string())
                .count(),
            1,
            "counter studied today by its semantic date appears exactly once"
        );
    }
}
