//! Контент по ступеням (uwuwu#3164): что на какой ступени шкалы Origa.
//! Заменяет `JlptContent` в механике приложения: прогресс, выдача, фильтры.
//! `JlptContent` остаётся для онбординга и бэкенда.
//!
//! Единица слов — идентичность по замороженной таблице `WORD_ALIASES`
//! (`word_key`), не написание: у семьи написаний одна ступень (правило
//! [`crate::dictionary::vocabulary::word_steps::WordStepTable::identity_step`]).
//! Исключённые и безступенные единицы в контент не входят: для бейджей и
//! фильтров они попадают в группу «прочее».

use std::collections::HashMap;

use crate::dictionary::grammar::GrammarRule;
use crate::dictionary::kanji::KanjiDatabase;
use crate::dictionary::vocabulary::word_steps::WordStepTable;

use super::{Card, CardType, Step, canonical_surface};

/// Номер ступени минус частотная поправка: больше — раньше в выдаче.
/// Частотность квантуется в 0,001: `(freq_z + 20) * 1000`, без частоты — 0.
pub fn issue_priority(step: Option<Step>, freq_z: Option<f32>) -> u32 {
    let Some(step) = step else {
        return 0;
    };
    let frequency = freq_z
        .map(|value| ((value + 20.0).clamp(0.0, 60.0) * 1000.0) as u32)
        .unwrap_or(0);
    ((Step::ALL.len() - step.index()) as u32) << 20 | frequency.min((1 << 20) - 1)
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct StepContent {
    /// Каноническое написание идентичности → ступень (чистые, 70 140 в корпусе).
    words: HashMap<Box<str>, Step>,
    /// Идентичность → частотность (для порядка выдачи внутри ступени).
    word_freq: HashMap<Box<str>, f32>,
    kanji: HashMap<Box<str>, Step>,
    /// `rule_id` → ступень.
    grammar: HashMap<Box<str>, Step>,
    word_totals: [usize; Step::N],
    kanji_totals: [usize; Step::N],
    grammar_totals: [usize; Step::N],
}

/// Три категории уровня; счётчики входят в слова (решение владельца).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StepCategory {
    Words,
    Kanji,
    Grammar,
}

impl StepCategory {
    pub const ALL: [StepCategory; 3] = [
        StepCategory::Words,
        StepCategory::Kanji,
        StepCategory::Grammar,
    ];
}

impl StepContent {
    pub fn new() -> Self {
        Self::default()
    }

    /// Собирает контент из загруженных словарей; незагруженный словарь даёт
    /// пустую категорию.
    pub fn from_dictionaries(
        words: &WordStepTable,
        kanji: Option<&KanjiDatabase>,
        grammar: impl IntoIterator<Item = &'static GrammarRule>,
    ) -> Self {
        let mut content = Self::new();
        for (surface, level) in words.iter() {
            if level.clean_step().is_none() {
                continue;
            }
            let key = canonical_surface(surface);
            if content.words.contains_key(key) {
                continue;
            }
            let Some(step) = words.identity_step(key) else {
                continue;
            };
            let _ = content
                .word_freq
                .insert(key.into(), level.freq_z.unwrap_or(0.0));
            content.insert_word(key, step);
        }
        if let Some(db) = kanji {
            for info in db.all_kanji_info() {
                if let Some(step) = info.step() {
                    content.insert_kanji(&info.kanji().to_string(), step);
                }
            }
        }
        for rule in grammar {
            if let Some(step) = rule.step() {
                content.insert_grammar(&rule.rule_id().to_string(), step);
            }
        }
        content
    }

    fn bump(total: &mut [usize; Step::N], step: Step) {
        total[step.index()] += 1;
    }

    /// Чистая идентичность слова; `surface` любого члена семьи.
    pub fn insert_word(&mut self, surface: &str, step: Step) {
        let key = canonical_surface(surface);
        if self.words.insert(key.into(), step).is_none() {
            Self::bump(&mut self.word_totals, step);
        }
        self.word_freq.entry(key.into()).or_insert(0.0);
    }

    pub fn insert_word_with_freq(&mut self, surface: &str, step: Step, freq_z: f32) {
        self.insert_word(surface, step);
        self.word_freq
            .insert(canonical_surface(surface).into(), freq_z);
    }

    pub fn insert_kanji(&mut self, kanji: &str, step: Step) {
        if self.kanji.insert(kanji.into(), step).is_none() {
            Self::bump(&mut self.kanji_totals, step);
        }
    }

    pub fn insert_grammar(&mut self, rule_id: &str, step: Step) {
        if self.grammar.insert(rule_id.into(), step).is_none() {
            Self::bump(&mut self.grammar_totals, step);
        }
    }

    /// Число чистых идентичностей ступени.
    pub fn total(&self, category: StepCategory, step: Step) -> usize {
        self.totals(category)[step.index()]
    }

    pub fn totals(&self, category: StepCategory) -> [usize; Step::N] {
        match category {
            StepCategory::Words => self.word_totals,
            StepCategory::Kanji => self.kanji_totals,
            StepCategory::Grammar => self.grammar_totals,
        }
    }

    pub fn total_identities(&self, category: StepCategory) -> usize {
        self.totals(category).iter().sum()
    }

    /// Ступень единицы контента по ключу карты. Слова и суффиксы счётчиков —
    /// по идентичности (`key` может быть любым написанием семьи).
    pub fn step_of(&self, key: &str, card_type: CardType) -> Option<Step> {
        match card_type {
            CardType::Vocabulary | CardType::Phrase => {
                self.words.get(super::word_key(key).as_str()).copied()
            },
            CardType::Kanji => self.kanji.get(key).copied(),
            CardType::Grammar => self.grammar.get(key).copied(),
            // Суффикс счётчика — единица таблицы слов (решение владельца:
            // счётчики входят в слова), двойного счёта нет: карта счётчика и
            // словарная карта одного суффикса закрывают одну идентичность.
            CardType::Counter => self.words.get(super::word_key(key).as_str()).copied(),
            CardType::Example => None,
        }
    }

    /// Ступень карты; пример живёт по ступени своего слова-владельца.
    pub fn find_step(&self, card: &Card) -> Option<Step> {
        match card {
            Card::Example(example) => self.step_of(example.word(), CardType::Vocabulary),
            Card::Counter(counter) => self.step_of(counter.suffix(), CardType::Counter),
            _ => self.step_of(&card.content_key(), CardType::from(card)),
        }
    }

    /// Частотность идентичности слова (0, когда не замерена).
    pub fn word_freq(&self, surface: &str) -> Option<f32> {
        self.word_freq
            .get(super::word_key(surface).as_str())
            .copied()
    }

    /// Приоритет выдачи: A1-1 первым, внутри ступени частотные раньше,
    /// без ступени — в конце пула.
    pub fn issue_priority(&self, card: &Card) -> u32 {
        let step = self.find_step(card);
        let freq = match card {
            Card::Vocabulary(_) => self.word_freq(&card.content_key()),
            _ => None,
        };
        issue_priority(step, freq)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dictionary::vocabulary::word_steps::WordStepTable;
    use crate::domain::{VocabularyCard, value_objects::Question};

    fn vocab(word: &str) -> Card {
        Card::Vocabulary(VocabularyCard::new(
            Question::new(word.to_string()).expect("question"),
        ))
    }

    fn content() -> StepContent {
        let mut content = StepContent::new();
        content.insert_word_with_freq("猫", Step::A1_1, 3.0);
        content.insert_word("犬", Step::A1_2);
        content.insert_word("鳥", Step::A1_2);
        // 茶色 → 茶色い: одно написание семьи, одна идентичность.
        content.insert_word("茶色", Step::B1_1);
        content.insert_kanji("日", Step::A1_1);
        content.insert_grammar("01G000000000000000WG000000", Step::A2_2);
        content.insert_word("本", Step::A1_1);
        content
    }

    #[test]
    fn step_content_counts_identities_not_surfaces() {
        let mut content = content();
        content.insert_word("茶色い", Step::B1_1);
        assert_eq!(
            content.total_identities(StepCategory::Words),
            5,
            "猫, 犬, 鳥, 茶色 и суффикс 本"
        );
        assert_eq!(content.total(StepCategory::Words, Step::A1_2), 2);
        assert_eq!(content.total(StepCategory::Words, Step::A1_1), 2);
        assert_eq!(content.total(StepCategory::Kanji, Step::A1_1), 1);
        assert_eq!(content.total(StepCategory::Grammar, Step::A2_2), 1);
        assert_eq!(content.totals(StepCategory::Words)[Step::C2.index()], 0);
    }

    #[test]
    fn step_content_resolves_family_members_and_card_types() {
        let content = content();
        assert_eq!(
            content.step_of("茶色い", CardType::Vocabulary),
            Some(Step::B1_1)
        );
        assert_eq!(
            content.step_of("猫", CardType::Vocabulary),
            Some(Step::A1_1)
        );
        assert_eq!(content.step_of("ない", CardType::Vocabulary), None);
        assert_eq!(content.step_of("日", CardType::Kanji), Some(Step::A1_1));
        assert_eq!(
            content.step_of("01G000000000000000WG000000", CardType::Grammar),
            Some(Step::A2_2)
        );
        assert_eq!(content.step_of("本", CardType::Counter), Some(Step::A1_1));
        assert_eq!(content.find_step(&vocab("茶色い")), Some(Step::B1_1));
    }

    #[test]
    fn step_content_issue_priority_orders_step_then_frequency() {
        let content = content();
        assert!(content.issue_priority(&vocab("猫")) > content.issue_priority(&vocab("犬")));
        assert_eq!(
            content.issue_priority(&vocab("犬")),
            content.issue_priority(&vocab("鳥"))
        );
        assert!(content.issue_priority(&vocab("鳥")) > content.issue_priority(&vocab("茶色")));
        assert_eq!(content.issue_priority(&vocab("ない")), 0);
        assert_eq!(issue_priority(Some(Step::A1_1), None) >> 20, 16);
        assert_eq!(issue_priority(Some(Step::C2), None) >> 20, 1);
        assert!(
            issue_priority(Some(Step::C2), Some(5.0)) > issue_priority(Some(Step::C2), Some(1.0))
        );
        assert!(
            issue_priority(Some(Step::C2), Some(90.0)) < 1 << 21,
            "frequency stays inside its bits"
        );
    }

    #[test]
    fn step_content_from_dictionaries_skips_excluded_and_unmarked() {
        let words = WordStepTable::parse(
            r#"{"猫":{"s":"A1-1","f":2.0,"x":null},"あぁ":{"s":"A1-3","f":null,"x":"trash"},
                "東京":{"s":null,"f":null,"x":"no_model_score"},"茶色い":{"s":"B1-2","f":0.1,"x":null},
                "茶色":{"s":"B1-2","f":0.1,"x":null}}"#,
        )
        .expect("table");
        let content = StepContent::from_dictionaries(&words, None, []);
        assert_eq!(content.total_identities(StepCategory::Words), 2);
        assert_eq!(content.word_freq("茶色"), Some(0.1));
        assert_eq!(content.step_of("猫", CardType::Counter), Some(Step::A1_1));
        assert_eq!(content.step_of("あぁ", CardType::Vocabulary), None);
        assert_eq!(content.totals(StepCategory::Kanji), [0; Step::N]);
    }
}
