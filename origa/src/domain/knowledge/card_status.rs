use serde::{Deserialize, Serialize};

use super::card::StudyCard;

/// Статус карточки для списков и счётчиков (uwuwu#3102, пункт 10 аудита).
/// Правило живёт в домене; подпись и цвет тега выбирает UI.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum CardStatus {
    #[default]
    New,
    Hard,
    InProgress,
    Learned,
}

impl StudyCard {
    /// Новая → `New`; высокая сложность → `Hard`; известная → `Learned`;
    /// иначе `InProgress`. Порядок проверок часть контракта: «известная, но
    /// сложная» показывается как `Hard`.
    pub fn status(&self) -> CardStatus {
        let memory = self.memory();
        if memory.is_new() {
            CardStatus::New
        } else if memory.is_high_difficulty() {
            CardStatus::Hard
        } else if memory.is_known_card() {
            CardStatus::Learned
        } else {
            CardStatus::InProgress
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::knowledge::{Card, VocabularyCard};
    use crate::domain::value_objects::Question;

    fn card() -> StudyCard {
        StudyCard::new(Card::Vocabulary(VocabularyCard::new(
            Question::new("猫".to_string()).unwrap(),
        )))
    }

    fn reviewed(stability: f64, difficulty: f64) -> StudyCard {
        let mut study_card = card();
        let memory = crate::domain::MemoryState::new(
            crate::domain::Stability::new(stability).unwrap(),
            crate::domain::Difficulty::new(difficulty).unwrap(),
            chrono::Utc::now() - chrono::Duration::days(1),
        );
        study_card.apply_review(memory, crate::domain::Rating::Good);
        study_card
    }

    #[test]
    fn fresh_card_is_new() {
        assert_eq!(card().status(), CardStatus::New);
    }

    #[test]
    fn reviewed_card_below_known_threshold_without_high_difficulty_is_in_progress() {
        let study_card = reviewed(1.0, 3.0);
        assert!(
            !study_card.memory().is_known_card(),
            "fixture must stay below the known threshold"
        );
        assert!(
            !study_card.memory().is_high_difficulty(),
            "fixture is not hard"
        );
        assert_eq!(study_card.status(), CardStatus::InProgress);
    }

    #[test]
    fn stable_card_is_learned() {
        let mut study_card = card();
        study_card.apply_review(
            crate::domain::MemoryState::new(
                crate::domain::Stability::new(
                    crate::domain::memory::KNOWN_CARD_STABILITY_THRESHOLD + 5.0,
                )
                .unwrap(),
                crate::domain::Difficulty::new(3.0).unwrap(),
                chrono::Utc::now() - chrono::Duration::days(1),
            ),
            crate::domain::Rating::Good,
        );
        assert!(study_card.memory().is_known_card(), "fixture must be known");
        assert_eq!(study_card.status(), CardStatus::Learned);
    }

    #[test]
    fn reviewed_card_with_high_difficulty_and_low_stability_is_hard() {
        let study_card = reviewed(1.0, 9.0);
        assert!(
            study_card.memory().is_high_difficulty(),
            "fixture must be hard"
        );
        assert_eq!(study_card.status(), CardStatus::Hard);
    }

    #[test]
    fn reviewed_card_with_high_difficulty_past_stability_cap_is_learned() {
        // `is_high_difficulty` requires stability below its cap, so a
        // stable card with a high difficulty is Learned, never Hard.
        let study_card = reviewed(
            crate::domain::memory::KNOWN_CARD_STABILITY_THRESHOLD + 5.0,
            9.0,
        );
        assert!(
            !study_card.memory().is_high_difficulty(),
            "fixture is past the cap"
        );
        assert_eq!(study_card.status(), CardStatus::Learned);
    }
}
