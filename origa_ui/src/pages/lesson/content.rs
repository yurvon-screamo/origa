#[allow(unused_imports)]
pub use self::part_a::*;
#[allow(unused_imports)]
use self::part_b::*;
use super::acquaintance_slides::build_acquaintance_slides;
use super::acquaintance_state::{
    AcquaintanceContext, AcquaintanceSlideData, AcquaintanceStage, AcquaintanceState,
};
use super::acquaintance_view::AcquaintanceView;
use super::complete_screen::LessonCompleteScreen;
use super::empty_state_view::LessonEmptyState;
use super::header::LessonHeader;
use super::lesson_card_container::LessonCardContainer;
use super::lesson_state::{LessonContext, LessonMode, LessonState};
use crate::i18n::*;
use crate::repository::HybridUserRepository;
use crate::repository::lesson_content::LoaderLessonContentSource;
use crate::store::auth_store::AuthStore;
use crate::ui_components::{Spinner, Text, TextSize, TypographyVariant};
use leptos::prelude::*;
use leptos::task::spawn_local;
use origa::domain::{LessonEmptyDiagnosis, diagnose_empty_lesson};
use origa::traits::UserRepository;
use origa::use_cases::{BuildLessonUseCase, SelectAcquaintanceHandUseCase};
use std::collections::HashSet;
use ulid::Ulid;
#[allow(unused_imports)]
mod part_b;
mod part_c;
mod part_d;

#[allow(unused_imports)]
mod part_a;

#[cfg(all(test, feature = "grammar_practice_lesson_mode"))]
mod grammar_practice_query_tests {
    use super::*;
    use rstest::rstest;

    #[test]
    fn parse_grammar_practice_query_full_mode_and_id_yields_grammar_practice_mode() {
        // Arrange
        let query = "?mode=grammar_practice&grammar_id=01ARZ3NDEKTSV4RRFFQ69G5FAV";
        let expected = Ulid::from_string("01ARZ3NDEKTSV4RRFFQ69G5FAV").unwrap();

        // Act
        let parsed = parse_grammar_practice_query(query);

        // Assert
        assert_eq!(
            parsed,
            Some(LessonMode::GrammarPractice {
                grammar_rule_id: expected
            })
        );
    }

    #[rstest]
    #[case::missing_mode("?grammar_id=01ARZ3NDEKTSV4RRFFQ69G5FAV")]
    #[case::wrong_mode("?mode=vocabulary&grammar_id=01ARZ3NDEKTSV4RRFFQ69G5FAV")]
    #[case::missing_grammar_id("?mode=grammar_practice")]
    #[case::invalid_ulid("?mode=grammar_practice&grammar_id=not-a-ulid")]
    #[case::empty_query("")]
    fn parse_grammar_practice_query_incomplete_input_returns_none(#[case] query: &str) {
        assert_eq!(parse_grammar_practice_query(query), None);
    }

    #[test]
    fn parse_grammar_practice_query_ignores_unrelated_params() {
        // Arrange
        let query = "?foo=1&mode=grammar_practice&bar=2&grammar_id=01ARZ3NDEKTSV4RRFFQ69G5FAV";
        let expected = Ulid::from_string("01ARZ3NDEKTSV4RRFFQ69G5FAV").unwrap();

        // Act
        let parsed = parse_grammar_practice_query(query);

        // Assert
        assert_eq!(
            parsed,
            Some(LessonMode::GrammarPractice {
                grammar_rule_id: expected
            })
        );
    }
}
