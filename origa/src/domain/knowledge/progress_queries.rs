use std::collections::HashMap;

use chrono::{DateTime, NaiveDate, Utc};
use ulid::Ulid;

use super::{Card, CardType, KnowledgeSet, StudyCard};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct StudyTotals {
    pub total: usize,
    pub new_remaining: usize,
}

impl KnowledgeSet {
    /// Карты, которые пользователь изучал в локальные сутки `today`
    /// (uwuwu#3102, пункт 9 аудита): семантический отзыв карты или отзыв
    /// любой связки счётчика. Фразы не входят. Сортировка — по дате отзыва,
    /// свежие первыми; «сейчас» не читается, дата передаётся вызывающим.
    pub fn studied_today(&self, today: NaiveDate) -> Vec<&StudyCard> {
        let mut cards: Vec<(DateTime<Utc>, &StudyCard)> = self
            .study_cards
            .values()
            .filter(|study_card| CardType::from(study_card.card()) != CardType::Phrase)
            .filter_map(|study_card| {
                latest_review_on(study_card, today).map(|date| (date, study_card))
            })
            .collect();
        cards.sort_by_key(|(date, _)| std::cmp::Reverse(*date));
        cards
            .into_iter()
            .map(|(_, study_card)| study_card)
            .collect()
    }

    /// Число карт без фраз и сколько из них ещё новые.
    pub fn study_totals(&self) -> StudyTotals {
        let mut totals = StudyTotals::default();
        for study_card in self.study_cards.values() {
            if CardType::from(study_card.card()) == CardType::Phrase {
                continue;
            }
            totals.total += 1;
            if study_card.memory().is_new() {
                totals.new_remaining += 1;
            }
        }
        totals
    }

    /// Все не фразовые карты хотя бы раз показаны: набор не пуст и новых
    /// карт не осталось.
    pub fn is_all_studied(&self) -> bool {
        let totals = self.study_totals();
        totals.total > 0 && totals.new_remaining == 0
    }

    /// Словарная карта с точно таким текстом слова (uwuwu#3102): поиск по
    /// поверхности, не по семейству (`User::is_word_known`).
    pub fn vocabulary_card_by_word(&self, word: &str) -> Option<(&Ulid, &StudyCard)> {
        find_vocabulary_card_by_word(&self.study_cards, word)
    }
}

/// Словарная карта с точно таким текстом слова среди `study_cards`.
pub fn find_vocabulary_card_by_word<'a>(
    study_cards: &'a HashMap<Ulid, StudyCard>,
    word: &str,
) -> Option<(&'a Ulid, &'a StudyCard)> {
    study_cards
        .iter()
        .find_map(|(id, study_card)| match study_card.card() {
            Card::Vocabulary(vocab) if vocab.word().text() == word => Some((id, study_card)),
            _ => None,
        })
}

/// Самая поздняя дата отзыва карты, попавшая в локальные сутки `today`
/// или позже.
fn latest_review_on(study_card: &StudyCard, today: NaiveDate) -> Option<DateTime<Utc>> {
    let is_today = |ts: DateTime<Utc>| crate::domain::local_day::local_date(ts) >= today;
    let mut latest: Option<DateTime<Utc>> = None;
    let consider = |ts: DateTime<Utc>, latest: &mut Option<DateTime<Utc>>| {
        if is_today(ts) && latest.is_none_or(|current| ts > current) {
            *latest = Some(ts);
        }
    };
    if let Some(ts) = study_card.memory().last_review_date() {
        consider(ts, &mut latest);
    }
    if let Card::Counter(counter) = study_card.card() {
        for binding in counter.bindings() {
            if let Some(ts) = binding.memory().last_review_date() {
                consider(ts, &mut latest);
            }
        }
    }
    latest
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::knowledge::{CounterCard, PhraseCard, VocabularyCard};
    use crate::domain::value_objects::Question;
    use chrono::Duration;

    fn today() -> NaiveDate {
        crate::domain::local_day::local_date(Utc::now())
    }

    fn vocab(word: &str) -> Card {
        Card::Vocabulary(VocabularyCard::new(
            Question::new(word.to_string()).unwrap(),
        ))
    }

    fn set_with(cards: Vec<Card>) -> KnowledgeSet {
        let mut set = KnowledgeSet::new();
        for card in cards {
            set.create_card(card).expect("card");
        }
        set
    }

    #[test]
    fn totals_ignore_phrases_and_count_new_cards() {
        let set = set_with(vec![
            vocab("あ"),
            vocab("い"),
            Card::Phrase(PhraseCard::new_test_with_id(Ulid::new())),
        ]);
        let totals = set.study_totals();
        assert_eq!((totals.total, totals.new_remaining), (2, 2));
        assert!(!set.is_all_studied());
        let mut ids: Vec<Ulid> = set.study_cards().keys().copied().collect();
        ids.retain(|id| !matches!(set.get_card(*id).unwrap().card(), Card::Phrase(_)));
        let mut set = set;
        for id in ids {
            set.mark_card_as_known(id).unwrap();
        }
        assert_eq!(set.study_totals().new_remaining, 0);
        assert!(set.is_all_studied());
    }

    #[test]
    fn empty_set_is_not_all_studied() {
        assert!(!KnowledgeSet::new().is_all_studied());
    }

    #[test]
    fn studied_today_keeps_reviewed_word_and_drops_phrases_and_unreviewed() {
        let mut set = set_with(vec![
            vocab("あ"),
            vocab("い"),
            Card::Phrase(PhraseCard::new_test_with_id(Ulid::new())),
        ]);
        let review_at = |set: &mut KnowledgeSet, id: Ulid| {
            let memory = crate::domain::MemoryState::new(
                crate::domain::Stability::new(1.0).unwrap(),
                crate::domain::Difficulty::new(3.0).unwrap(),
                Utc::now(),
            );
            set.study_cards_mut_for_test()
                .get_mut(&id)
                .unwrap()
                .apply_review(memory, crate::domain::Rating::Good);
        };
        let reviewed_id = *set.vocabulary_card_by_word("あ").expect("fixture word").0;
        review_at(&mut set, reviewed_id);

        let studied = set.studied_today(today());
        let tomorrow = set.studied_today(today() + Duration::days(1));

        // The phrase and the unreviewed word are absent from both lists.
        assert_eq!(studied.len(), 1, "only the reviewed word, phrase excluded");
        assert_eq!(*studied[0].card_id(), reviewed_id);
        assert!(tomorrow.is_empty(), "a future day sees no review");
    }

    #[test]
    fn studied_today_takes_a_counter_once_by_its_bindings() {
        crate::dictionary::counters::init_minimal_counters();
        let mut counter = CounterCard::new("本");
        counter.ensure_registry_bindings();
        let mut set = set_with(vec![Card::Counter(counter)]);
        let card_id = *set.study_cards().values().next().unwrap().card_id();
        set.complete_acquaintance_hand(&[card_id], Utc::now() - Duration::days(1))
            .expect("hand completion");
        assert!(
            set.studied_today(today()).is_empty(),
            "training is not a review"
        );

        let numbers: Vec<u8> = match set.study_cards()[&card_id].card() {
            Card::Counter(c) => c.bindings().iter().map(|b| b.number()).collect(),
            other => panic!("expected counter, got {other:?}"),
        };
        for number in numbers {
            set.rate_counter_binding(card_id, number, crate::domain::Rating::Good)
                .expect("binding rated");
        }
        let studied = set.studied_today(today());
        assert_eq!(
            studied.len(),
            1,
            "the counter appears once, by its bindings"
        );
        assert_eq!(*studied[0].card_id(), card_id);
    }

    #[test]
    fn daily_new_remaining_spend_limited_to_budget() {
        use crate::domain::{DailyBudget, User};
        let mut user = User::new(
            "a@b.c".to_string(),
            crate::domain::NativeLanguage::English,
            None,
        );
        user.set_daily_load(crate::domain::DailyLoad::Light);
        let budget = DailyBudget::from_load(crate::domain::DailyLoad::Light).new_cards_per_day();
        assert_eq!(user.daily_new_remaining(), budget, "nothing studied yet");

        let id = *user.create_card(vocab("あ")).unwrap().card_id();
        user.rate_card(
            id,
            crate::domain::Rating::Good,
            crate::domain::RateMode::StandardLesson,
            crate::domain::RatingContext::Explicit,
        )
        .unwrap();
        assert_eq!(user.daily_new_remaining(), budget - 1, "one new card spent");
    }

    #[test]
    fn vocabulary_card_by_exact_word_text() {
        let set = set_with(vec![
            vocab("猫"),
            Card::Phrase(PhraseCard::new_test_with_id(Ulid::new())),
        ]);
        let (id, _) = set
            .vocabulary_card_by_word("猫")
            .expect("found by exact text");
        assert!(set.get_card(*id).is_some());
        assert!(
            set.vocabulary_card_by_word("ねこ").is_none(),
            "no family match"
        );
    }
}
