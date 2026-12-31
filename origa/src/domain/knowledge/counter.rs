//! Карточка «Счётный суффикс» (issue #415): один суффикс (本) со всеми
//! связками (число × чтение) — одна карта. Карта хранит только пер-юзер
//! стейт — прецедент `GrammarRuleCard`: контент (глоссы, чтения,
//! нерегулярность, JLPT-уровень) резолвится из реестра `COUNTERS`
//! на рендере, поэтому правки датасета доходят до существующих карт без
//! миграций, а merge устройств сводится к слиянию памятей.
//!
//! Два вида знаний внутри одной карты:
//! - семантика («что считают») — `MemoryHistory` самого `StudyCard`,
//!   режим `StandardLesson`;
//! - связки (三本 → さんぼん) — своя `MemoryHistory` у каждой ячейки:
//!   ревью карты — классическое «знаю / не знаю» (решение владельца),
//!   связки гасятся «уже знаю» и подсвечиваются в таблице чтений.

use serde::{Deserialize, Serialize};

use crate::domain::OrigaError;
use crate::domain::memory::MemoryHistory;
use crate::domain::value_objects::{CardAnswer, NativeLanguage, Question};

use super::Card;

/// Ячейка памяти связки: число + собственная FSRS-память.
/// `number`: 1..=10, 0 = вопросительное 何; лексикализованные исключения
/// за пределами десятки (日 14/20/24, 歳 20) — такие же полноценные связки.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CounterBindingMemory {
    number: u8,
    #[serde(default)]
    memory: MemoryHistory,
}

impl CounterBindingMemory {
    pub fn new(number: u8) -> Self {
        Self {
            number,
            memory: MemoryHistory::new(),
        }
    }

    pub fn number(&self) -> u8 {
        self.number
    }

    pub fn memory(&self) -> &MemoryHistory {
        &self.memory
    }
}

/// Карта счётного суффикса: суффикс-ключ + памяти связок.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CounterCard {
    suffix: String,
    #[serde(default)]
    bindings: Vec<CounterBindingMemory>,
}

impl CounterCard {
    /// Создаёт карту с пустым набором связок. Сидирование (онбординг или
    /// миграция) обязано сразу вызвать [`Self::ensure_registry_bindings`],
    /// чтобы первый композитный показ увидел все ячейки реестра новичками.
    pub fn new(suffix: impl Into<String>) -> Self {
        Self {
            suffix: suffix.into(),
            bindings: Vec::new(),
        }
    }

    /// Многосимвольный суффикс (切れ, ヶ月, くくり): UI включает
    /// модификатор вёрстки «одной строкой» (issue #415, датасет ≤3
    /// знаков — nowrap рассчитан на это).
    pub fn is_multi_char(&self) -> bool {
        self.suffix.chars().count() > 1
    }

    pub fn suffix(&self) -> &str {
        &self.suffix
    }

    pub fn bindings(&self) -> &[CounterBindingMemory] {
        &self.bindings
    }

    #[cfg(test)]
    pub(crate) fn bindings_mut(&mut self) -> &mut [CounterBindingMemory] {
        &mut self.bindings
    }
    /// Дополняет набор связок до реестра: новые числа реестра получают
    /// свежую (новую) память; существующие и сироты (числа, удалённые из
    /// реестра) не трогаются. Идемпотентен.
    pub fn ensure_registry_bindings(&mut self) {
        let Some(entry) = crate::dictionary::counters::get_counter(&self.suffix) else {
            return;
        };
        let known: std::collections::HashSet<u8> = self.bindings.iter().map(|b| b.number).collect();
        for reading in entry.readings() {
            if !known.contains(&reading.number()) {
                self.bindings
                    .push(CounterBindingMemory::new(reading.number()));
            }
        }
    }

    /// Память конкретной связки по числу.
    /// Мини-оценка связки: переоценивает ТОЛЬКО память этой ячейки в
    /// `CounterReview` — семантика карты и другие связки не затрагиваются
    /// (issue #415, Gherkin «ответ меняет только её память»).
    pub fn apply_binding_review(
        &mut self,
        number: u8,
        rating: crate::domain::memory::Rating,
    ) -> Result<(), OrigaError> {
        // Первый Good уходит из дневной ротации назавтра (юзер-репорт
        // 0.8.0-rc: rate_memory от пустой истории даёт интервал ~0 дней —
        // «вчера забыл одно чтение, а урок опять показывает ВСЕ»).
        // Сид первого ревью — тот же паттерн, что complete_acquaintance_hand.
        if rating == crate::domain::memory::Rating::Easy
            || rating == crate::domain::memory::Rating::Good
        {
            if let Some(memory) = self.binding_memory(number) {
                if memory.is_new() {
                    let seeded = crate::domain::memory::MemoryState::with_card_state(
                        crate::domain::memory::Stability::new(3.0).map_err(|e| {
                            OrigaError::InvalidMemoryState {
                                reason: e.to_string(),
                            }
                        })?,
                        crate::domain::memory::Difficulty::new(5.0).map_err(|e| {
                            OrigaError::InvalidMemoryState {
                                reason: e.to_string(),
                            }
                        })?,
                        chrono::Utc::now() + chrono::Duration::days(1),
                        crate::domain::memory::CardState::Review,
                    );
                    let memory = self.binding_memory_mut(number)?;
                    memory.seed(seeded);
                    // Юзер только что оценил эту связку — штамп даты
                    // правдив (uwuwu#2487): без него первая пачка
                    // новичка-связок не попадает в «Изучали сегодня».
                    // FSRS-состояние сида не меняется (тот же seeded
                    // state, срок завтра), счётчики ревью не растут.
                    memory.stamp_last_review_date(chrono::Utc::now());
                    return Ok(());
                }
            }
        }

        let memory = self.binding_memory_mut(number)?;
        let next = crate::domain::srs::rate_memory(
            crate::domain::RateMode::CounterReview,
            rating,
            memory,
        )?;
        memory.apply_review(next, rating);
        Ok(())
    }

    /// «Уже знаю»/скоринг (issue #415): юзер, знающий суффикс, знает и
    /// связки — каждая НОВАЯ ячейка получает известную память тем же
    /// сидом, что семантика в `mark_card_as_known` (без раздувания reps у
    /// уже выученных). Иначе первый композитный показ дриллил бы всю
    /// таблицу даже «знающего» юзера.
    pub fn mark_all_bindings_known(&mut self) {
        use crate::domain::memory::{
            Difficulty, KNOWN_CARD_STABILITY_THRESHOLD, MemoryState, Rating, Stability,
        };
        use chrono::{Duration, Utc};
        for binding in &mut self.bindings {
            if binding.memory().is_known_card() {
                continue;
            }
            let memory = MemoryState::new(
                Stability::new(KNOWN_CARD_STABILITY_THRESHOLD + 1.0).unwrap_or_else(|error| {
                    tracing::warn!(%error, "known-card stability rejected, scheduling from zero");
                    Stability::ZERO
                }),
                Difficulty::new(3.0).unwrap_or(Difficulty::INITIAL),
                Utc::now() - Duration::days(1),
            );
            binding.memory.apply_review(memory, Rating::Easy);
        }
    }

    pub fn binding_memory(&self, number: u8) -> Option<&MemoryHistory> {
        self.bindings
            .iter()
            .find(|b| b.number == number)
            .map(|b| &b.memory)
    }

    /// Полностью ли нова карта: семантика нова И все связки новы.
    /// Семантика — память самого `StudyCard`, её новизну проверяет
    /// вызывающий (см. `KnowledgeSet::counter_aggregate_is_new`).
    pub fn all_bindings_new(&self) -> bool {
        self.bindings.iter().all(|b| b.memory.is_new())
    }

    /// Изучено/всего по связкам карты (uwuwu#3102, пункт 11 аудита): одна
    /// функция для списка счётчиков и страницы счётчика.
    pub fn binding_progress(&self) -> (usize, usize) {
        let known = self
            .bindings
            .iter()
            .filter(|binding| binding.memory.is_known_card())
            .count();
        (known, self.bindings.len())
    }

    /// Изучена ли связка с числом `number`. Числа вне связок карты не изучены.
    pub fn is_binding_known(&self, number: u8) -> bool {
        self.binding_memory(number)
            .is_some_and(|memory| memory.is_known_card())
    }

    /// Все связки прошли порог `is_known_card()` (issue #2128, запись
    /// L-1). Пустой набор НЕ обучен: `all()` по пустому набору дал бы true,
    /// а карта без сидированных связок не имеет доказательства знания.
    /// Сироты (числа вне реестра) считаются обычными ячейками.
    pub fn all_bindings_known(&self) -> bool {
        !self.bindings.is_empty()
            && self
                .bindings
                .iter()
                .all(|binding| binding.memory.is_known_card())
    }

    /// Хотя бы одна связка уже не новая — «в работе» (issue #2128).
    /// То же правило, что применяется к семантике карт (`!is_new()`);
    /// сироты учитываются наравне с ячейками реестра.
    pub fn any_binding_in_flight(&self) -> bool {
        self.bindings.iter().any(|binding| !binding.memory.is_new())
    }

    /// Мутируемая память связки; несуществующее число — доменная ошибка
    /// (никакого молчаливого создания ячеек из рейтингового пути).
    pub(crate) fn binding_memory_mut(
        &mut self,
        number: u8,
    ) -> Result<&mut MemoryHistory, OrigaError> {
        self.bindings
            .iter_mut()
            .find(|b| b.number == number)
            .map(|b| &mut b.memory)
            .ok_or(OrigaError::CounterBindingNotFound {
                suffix: self.suffix.clone(),
                number,
            })
    }

    /// Состав и порядок пачки — подряд по цифрам (юзер-репорт 0.8.0-rc:
    /// группировка нерегулярных чтений первыми — жёсткая подсказка
    /// «эти сложные»): due-связки по возрастанию срока, при равных
    /// сроках — по цифрам; новички — после due по цифрам. Вопросительное
    /// 何 — последней (инвариант таблицы чтений). Числа без памяти
    /// (недосид) не показываются — `ensure_registry_bindings` закрывает
    /// этот случай при сидировании.
    pub fn binding_showcase(&self) -> Vec<u8> {
        // Цифровой порядок с 何 в конце: 1..=10 по возрастанию, 0 —
        // последний (в реестре 何 хранится первой). Тот же порядок, что
        // reading_sort_key в counter_readings_table.rs (UI): править
        // синхронно.
        let numeric_order = |n: u8| match n {
            0 => (2u8, 0u8),
            k => (1, k),
        };

        let mut due: Vec<(u8, Option<&chrono::DateTime<chrono::Utc>>)> = self
            .bindings
            .iter()
            .filter(|b| !b.memory.is_new() && b.memory.is_due() && !b.memory.is_known_card())
            .map(|b| (b.number, b.memory.next_review_date()))
            .collect();
        due.sort_by(|a, b| {
            let date_a = a.1.unwrap_or(&chrono::DateTime::<chrono::Utc>::MIN_UTC);
            let date_b = b.1.unwrap_or(&chrono::DateTime::<chrono::Utc>::MIN_UTC);
            date_a
                .cmp(date_b)
                .then_with(|| numeric_order(a.0).cmp(&numeric_order(b.0)))
        });

        let mut newcomers: Vec<u8> = self
            .bindings
            .iter()
            .filter(|b| b.memory.is_new())
            .map(|b| b.number)
            .collect();
        newcomers.sort_by_key(|&n| numeric_order(n));

        due.into_iter().map(|(n, _)| n).chain(newcomers).collect()
    }

    /// Урок показывает счётчик, когда есть связки к показу: хотя бы одна
    /// due-связка, ЛИБО новичок-связка при наступившем семантическом
    /// сроке (сид руки ставит его на завтра — первый показ пачки не
    /// раньше следующего дня, дальше связки живут своим ритмом).
    /// Семантическая память сама по себе урок больше не драйвит.
    /// Известные связки («уже знаю») вне ротации: их просрочка —
    /// осознанная, нагрузкой обучения не является (тот же принцип,
    /// что исключение известных карт из due-долга руки знакомства).
    pub fn is_review_due(&self, semantic_is_due: bool) -> bool {
        let has_due = self
            .bindings
            .iter()
            .any(|b| !b.memory.is_new() && b.memory.is_due() && !b.memory.is_known_card());
        let has_newcomer = self.bindings.iter().any(|b| b.memory.is_new());
        has_due || (has_newcomer && semantic_is_due)
    }

    /// Попарный мерж памятей связок по числу (синхронизация устройств).
    /// Контент не мержится — он резолвится из реестра, конфликтов
    /// слияния контента не существует как класс.
    pub fn merge_bindings(&mut self, other: &CounterCard) {
        if self.suffix != other.suffix {
            return;
        }
        for other_binding in &other.bindings {
            if let Some(mine) = self
                .bindings
                .iter_mut()
                .find(|b| b.number == other_binding.number)
            {
                mine.memory.merge(&other_binding.memory);
            } else {
                self.bindings.push(other_binding.clone());
            }
        }
    }

    /// Вопрос карты — сам суффикс.
    pub fn question(&self) -> Result<Question, OrigaError> {
        Question::new(self.suffix.clone()).map_err(|e| OrigaError::InvalidQuestion {
            reason: e.to_string(),
        })
    }

    /// Ответ карты — глосс реестра в локали юзера (цепочка
    /// requested → English → any → пусто; пусто недостижимо при
    /// прохождении валидатора датасета).
    pub fn answer(&self, lang: &NativeLanguage) -> Result<CardAnswer, OrigaError> {
        let gloss = crate::dictionary::counters::get_counter(&self.suffix)
            .map(|entry| crate::dictionary::counters::gloss_for(entry, *lang))
            .unwrap_or("")
            .to_string();
        CardAnswer::text(gloss).map_err(|e| OrigaError::InvalidAnswer {
            reason: e.to_string(),
        })
    }
}

impl From<CounterCard> for Card {
    fn from(card: CounterCard) -> Card {
        Card::Counter(card)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dictionary::counters::tests::{TEST_HON, TEST_NIN, init_test_counters};
    use crate::domain::Rating;
    use crate::domain::memory::{
        Difficulty, KNOWN_CARD_STABILITY_THRESHOLD, MemoryState, Stability,
    };
    use chrono::{Duration, Utc};

    fn seeded_card(suffix: &str) -> CounterCard {
        let mut card = CounterCard::new(suffix);
        card.ensure_registry_bindings();
        card
    }

    #[test]
    fn binding_progress_counts_known_bindings_only() {
        init_test_counters();
        let mut card = seeded_card(TEST_HON);
        let total = card.bindings().len();
        let first = card.bindings()[0].number();
        assert_eq!(card.binding_progress(), (0, total));
        assert!(!card.is_binding_known(first));

        // One binding rated through the public path: the rest stay new.
        let memory = MemoryState::new(
            Stability::new(KNOWN_CARD_STABILITY_THRESHOLD + 1.0).expect("stability"),
            Difficulty::new(3.0).expect("difficulty"),
            Utc::now() - Duration::days(1),
        );
        card.bindings_mut()[0]
            .memory
            .apply_review(memory, Rating::Easy);

        assert_eq!(card.binding_progress(), (1, total));
        assert!(card.is_binding_known(first));
        assert!(
            !card.is_binding_known(200),
            "a number without a binding is not known"
        );
    }

    #[test]
    fn binding_progress_of_card_without_bindings_is_zero_of_zero() {
        init_test_counters();
        assert_eq!(CounterCard::new(TEST_NIN).binding_progress(), (0, 0));
    }

    fn rate_binding_progress(card: &mut CounterCard) {
        card.mark_all_bindings_known();
    }

    #[test]
    fn ensure_registry_bindings_creates_every_registry_cell_as_new() {
        init_test_counters();
        let card = seeded_card(TEST_HON);
        // 本-фикстура: чтения для 1..=10 и 何 — все новички
        assert_eq!(card.bindings().len(), 11);
        assert!(card.all_bindings_new());
    }

    #[test]
    fn ensure_registry_bindings_is_idempotent_and_keeps_orphans() {
        init_test_counters();
        let mut card = seeded_card(TEST_HON);
        rate_binding_progress(&mut card);
        card.ensure_registry_bindings();
        card.ensure_registry_bindings();
        assert_eq!(card.bindings().len(), 11, "no duplicates after re-run");
        assert!(!card.binding_memory(3).unwrap().is_new(), "progress kept");

        // Сирота: память числа, которого нет в реестре, не удаляется
        card.bindings_mut()[0] = CounterBindingMemory::new(99);
        card.ensure_registry_bindings();
        assert!(card.binding_memory(99).is_some(), "orphan memory survives");
    }

    /// Посев памяти отдельной связки для тестов (приватные поля доступны
    /// внутри модуля). `date` задаётся вызывающим: сортировка пачки
    /// чувствительна к микросекундной разнице сроков.
    fn seed_binding_at(card: &mut CounterCard, number: u8, date: chrono::DateTime<chrono::Utc>) {
        for binding in &mut card.bindings {
            if binding.number == number {
                let state = crate::domain::MemoryState::with_card_state(
                    crate::domain::Stability::new(10.0).unwrap(),
                    crate::domain::Difficulty::new(5.0).unwrap(),
                    date,
                    crate::domain::CardState::Review,
                );
                binding.memory.seed(state);
            }
        }
    }

    fn seed_binding(card: &mut CounterCard, number: u8) {
        seed_binding_at(card, number, chrono::Utc::now() - chrono::Duration::days(1));
    }

    /// Порядок пачки — подряд по цифрам (юзер-репорт 0.8.0-rc:
    /// группировка нерегулярных чтений первыми — жёсткая подсказка
    /// «эти сложные»). Канон: due-связки по возрастанию срока, при
    /// равных сроках — порядок следования (цифры подряд); новички —
    /// после due в порядке реестра (1..10, 何 последней).
    /// Юзер-репорт (0.8.0-rc): «вчера забыл только 1 чтение, а урок
    /// снова показывает ВСЕ вариации» — Good-связки обязаны уходить
    /// в дальний интервал, не возвращаясь назавтра.
    #[test]
    fn first_good_binding_leaves_daily_rotation() {
        init_test_counters();
        let mut card = seeded_card(TEST_HON);
        let before = chrono::Utc::now();
        card.apply_binding_review(1, crate::domain::memory::Rating::Good)
            .unwrap();
        let next = card.binding_memory(1).unwrap().next_review_date().copied();
        let interval_days = next.map(|d| (d - before).num_hours() as f64 / 24.0);
        println!("DBG first Good interval (days): {interval_days:?}");
        assert!(
            interval_days.is_some_and(|d| d >= 1.0),
            "первая Good обязана давать интервал >= 2 дней, got {interval_days:?}"
        );
    }

    /// Первая оценка связки Good — сид состояния плюс штамп даты ответа
    /// (uwuwu#2487): пачка новичка-связок обязана попадать в «Изучали
    /// сегодня» по дате связки, но сид по-прежнему не является ревью —
    /// счётчики и FSRS-состояние не меняются.
    #[test]
    fn first_good_binding_review_stamps_last_review_date_only() {
        init_test_counters();
        let mut card = seeded_card(TEST_HON);
        // Снимок памяти до сида (uwuwu#2487, тест-ревью Low): штамп —
        // единственное изменение ревью-счётчиков; FSRS-состояние после
        // сида — ровно посевное (stability 3.0, difficulty 5.0,
        // Review, срок назавтра), а не состояние настоящего ревью.
        let before_memory = card.binding_memory(1).unwrap().clone();
        let before = chrono::Utc::now();
        card.apply_binding_review(1, crate::domain::memory::Rating::Good)
            .unwrap();

        let memory = card.binding_memory(1).unwrap();
        let stamped = memory
            .last_review_date()
            .expect("seeded binding must carry the answer date");
        assert!(
            stamped >= before,
            "stamp is the moment of the answer, got {stamped}"
        );
        assert_eq!(memory.reps(), before_memory.reps(), "seed is not a review");
        assert_eq!(memory.lapses(), before_memory.lapses());
        assert_eq!(
            memory.good_review_count(),
            before_memory.good_review_count(),
            "seed is not a review: no good-count counted"
        );
        assert_eq!(
            memory.easy_review_count(),
            before_memory.easy_review_count()
        );
        assert_eq!(
            memory.consecutive_again(),
            before_memory.consecutive_again()
        );
        assert_eq!(memory.last_rating(), before_memory.last_rating());
        assert_eq!(memory.last_rating(), None, "seed sets no rating");
        let state = memory
            .memory_state()
            .expect("the seed must leave a seeded FSRS state");
        assert_eq!(state.stability().value(), 3.0, "seeded stability");
        assert_eq!(state.difficulty().value(), 5.0, "seeded difficulty");
        assert_eq!(
            state.card_state(),
            crate::domain::memory::CardState::Review,
            "seeded card state"
        );
        let due = *state.next_review_date();
        assert!(
            due >= before + chrono::Duration::days(1) - chrono::Duration::minutes(1)
                && due <= chrono::Utc::now() + chrono::Duration::days(1),
            "seeded due date is tomorrow, got {due}"
        );
    }

    #[test]
    fn showcase_orders_numerically_without_irregular_grouping() {
        init_test_counters();
        let mut card = seeded_card(TEST_NIN);

        // Равный срок у 6, 4, 3 (засев в обратном порядке): порядок
        // реестра, НЕ нерегулярная группировка (жёсткая подсказка).
        let equal_due = chrono::Utc::now() - chrono::Duration::days(1);
        seed_binding_at(&mut card, 6, equal_due);
        seed_binding_at(&mut card, 4, equal_due);
        seed_binding_at(&mut card, 3, equal_due);

        let showcase = card.binding_showcase();
        assert_eq!(showcase.len(), 11, "due + every newcomer");
        // Равные даты: порядок реестра (3, 4, 6), без группировки.
        assert_eq!(showcase[0], 3, "registry order wins the equal-date tie");
        assert_eq!(showcase[1], 4);
        assert_eq!(showcase[2], 6);
        // Новички — после due, подряд по цифрам реестра (1, 2, 5, 7...).
        assert_eq!(showcase[3], 1);
        assert_eq!(showcase[4], 2);
        // 何 — последней (инвариант реестра).
        assert_eq!(*showcase.last().unwrap(), 0);
    }

    #[test]
    fn merge_bindings_combines_memories_pairwise_by_number() {
        init_test_counters();
        let mut device_a = seeded_card(TEST_HON);
        let mut device_b = seeded_card(TEST_HON);
        seed_binding(&mut device_a, 3);
        seed_binding(&mut device_b, 6);

        device_a.merge_bindings(&device_b);
        assert!(!device_a.binding_memory(3).unwrap().is_new());
        assert!(!device_a.binding_memory(6).unwrap().is_new());
        assert!(device_a.binding_memory(1).unwrap().is_new());
        assert_eq!(device_a.bindings().len(), 11);

        // Разные суффиксы не мержатся
        let mut hon = seeded_card(TEST_HON);
        let nin = seeded_card(TEST_NIN);
        hon.merge_bindings(&nin);
        assert_eq!(hon.bindings().len(), 11);
    }

    #[test]
    fn serde_roundtrip_preserves_suffix_and_binding_memories() {
        init_test_counters();
        let mut card = seeded_card(TEST_HON);
        seed_binding(&mut card, 1);

        let json = serde_json::to_string(&card).unwrap();
        let restored: CounterCard = serde_json::from_str(&json).unwrap();
        assert_eq!(restored, card);
        assert!(json.contains("\"suffix\""));
    }

    #[test]
    fn study_card_with_counter_survives_serde_roundtrip() {
        init_test_counters();
        let study = crate::domain::StudyCard::new(Card::Counter(seeded_card(TEST_HON)));
        let json = serde_json::to_string(&study).unwrap();
        let restored: crate::domain::StudyCard = serde_json::from_str(&json).unwrap();
        assert_eq!(restored, study);
        assert!(matches!(restored.card(), Card::Counter(_)));
    }

    #[test]
    fn empty_registry_degrades_to_card_without_bindings() {
        init_test_counters();
        let mut card = CounterCard::new("虚");
        card.ensure_registry_bindings();
        assert!(card.bindings().is_empty());
        assert!(card.all_bindings_new());
    }
}
