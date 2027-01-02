use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use ulid::Ulid;

use super::{DailyHistoryItem, StudyCard};
use crate::domain::local_day::{DayClock, StudyDay};
use crate::domain::{RateMode, Rating};

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct StatsTracker {
    lesson_history: Vec<DailyHistoryItem>,
}

impl StatsTracker {
    pub fn new() -> Self {
        Self {
            lesson_history: Vec::new(),
        }
    }

    pub fn history(&self) -> &[DailyHistoryItem] {
        &self.lesson_history
    }

    pub fn new_cards_studied_today(&self) -> usize {
        self.new_cards_studied_today_at(&DayClock::ambient())
    }

    /// Новые карты текущего учебного дня: последний айтем дня «сегодня»
    /// (при легаси-дублях — тот же, в который пишет инкремент).
    pub fn new_cards_studied_today_at(&self, clock: &DayClock) -> usize {
        self.today_item(clock)
            .map(|item| item.new_cards_studied_today() as usize)
            .unwrap_or(0)
    }

    pub fn phrase_cards_studied_today(&self) -> usize {
        self.phrase_cards_studied_today_at(&DayClock::ambient())
    }

    pub fn phrase_cards_studied_today_at(&self, clock: &DayClock) -> usize {
        self.today_item(clock)
            .map(|item| item.phrase_cards_studied_today() as usize)
            .unwrap_or(0)
    }

    fn today_item(&self, clock: &DayClock) -> Option<&DailyHistoryItem> {
        self.lesson_history
            .iter()
            .rev()
            .find(|item| clock.day_of(item.timestamp()) == clock.day())
    }

    pub fn update(
        &mut self,
        study_cards: &HashMap<Ulid, StudyCard>,
        rating: Rating,
        was_new: bool,
        is_phrase: bool,
        mode: RateMode,
    ) {
        self.update_at(
            study_cards,
            rating,
            was_new,
            is_phrase,
            mode,
            &DayClock::ambient(),
        );
    }

    pub fn update_at(
        &mut self,
        study_cards: &HashMap<Ulid, StudyCard>,
        rating: Rating,
        was_new: bool,
        is_phrase: bool,
        mode: RateMode,
        clock: &DayClock,
    ) {
        super::stats_updater::update_history(
            study_cards,
            &mut self.lesson_history,
            rating,
            was_new,
            is_phrase,
            mode,
            clock,
        );
    }

    /// Закрытие руки знакомства: списывает дневной лимит за `count` карт
    /// одной операцией, без рейтингового пути.
    pub fn register_acquaintance_completions(
        &mut self,
        study_cards: &HashMap<Ulid, StudyCard>,
        count: usize,
    ) {
        self.register_acquaintance_completions_at(study_cards, count, &DayClock::ambient());
    }

    pub fn register_acquaintance_completions_at(
        &mut self,
        study_cards: &HashMap<Ulid, StudyCard>,
        count: usize,
        clock: &DayClock,
    ) {
        super::stats_updater::register_new_cards_without_rating(
            study_cards,
            &mut self.lesson_history,
            count,
            clock,
        );
    }

    pub fn recalculate(&mut self, study_cards: &HashMap<Ulid, StudyCard>) {
        self.recalculate_at(study_cards, &DayClock::ambient());
    }

    pub fn recalculate_at(&mut self, study_cards: &HashMap<Ulid, StudyCard>, clock: &DayClock) {
        super::stats_updater::recalculate_daily_stats(study_cards, &mut self.lesson_history, clock);
    }

    pub fn merge(&mut self, other: &StatsTracker) {
        self.merge_at(other, &DayClock::ambient());
    }

    /// Ключ слияния — учебный день: одна зона на устройство юзера,
    /// инстанты одного учебного дня сливаются в один айтем.
    pub fn merge_at(&mut self, other: &StatsTracker, clock: &DayClock) {
        for item in &other.lesson_history {
            let date: StudyDay = clock.day_of(item.timestamp());
            if let Some(existing_item) = self
                .lesson_history
                .iter_mut()
                .rev()
                .find(|h| clock.day_of(h.timestamp()) == date)
            {
                existing_item.merge_with(item);
            } else {
                self.lesson_history.push(item.clone());
            }
        }

        self.lesson_history.sort_by_key(|h| h.timestamp());
    }
}

#[cfg(test)]
#[path = "stats_tracker_tests.rs"]
mod tests;
