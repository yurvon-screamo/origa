use super::*;
use crate::corpus::real_dictionaries_or_skip;
use crate::domain::RatingContext;
use crate::domain::knowledge::KanjiCard;
use crate::domain::knowledge::LessonRandomizer;
use crate::domain::knowledge::lesson::types::LessonCardView;
use crate::domain::value_objects::NativeLanguage;
use ulid::Ulid;

mod grammar_quiz {
    use super::*;

    fn get_first_grammar_rule_id() -> Ulid {
        crate::test_support::init_real_dictionaries();
        Ulid::from_string("01KJ9AVWBGC2BT0DMFPDYYFEWB").expect("Invalid ULID")
    }

    #[test]
    fn grammar_card_generates_quiz_with_sufficient_distinct_cards() {
        real_dictionaries_or_skip!();

        let grammar_rule_id = get_first_grammar_rule_id();
        let grammar_card = create_grammar_card(grammar_rule_id);

        let rule_ids = vec![
            "01G00000000000000004000000",
            "01G00000000000000008000000",
            "01G0000000000000000C000000",
        ];
        let other_cards: Vec<Card> = rule_ids
            .into_iter()
            .map(|id| create_grammar_card(Ulid::from_string(id).expect("Invalid ULID")))
            .collect();

        let lang = NativeLanguage::Russian;

        let result = generation::generate_quiz(
            grammar_card,
            &other_cards,
            &lang,
            &mut LessonRandomizer::from_seed(42),
        );

        assert!(result.is_ok());

        match result.unwrap() {
            LessonCardView::Quiz(quiz) => {
                assert_eq!(quiz.options().len(), 4);
                assert!(quiz.options().iter().any(|o| o.is_correct()));
            },
            _ => panic!("Expected Quiz view for grammar card with sufficient distractors"),
        }
    }

    #[test]
    fn grammar_card_returns_normal_with_insufficient_distinct_cards() {
        real_dictionaries_or_skip!();

        let grammar_rule_id = get_first_grammar_rule_id();
        let grammar_card = create_grammar_card(grammar_rule_id);

        let other_cards: Vec<Card> = vec![];

        let lang = NativeLanguage::Russian;

        let result = generation::generate_quiz(
            grammar_card.clone(),
            &other_cards,
            &lang,
            &mut LessonRandomizer::from_seed(42),
        );

        assert!(result.is_ok());

        match result.unwrap() {
            LessonCardView::Normal(card) => {
                assert_eq!(card, grammar_card);
            },
            _ => panic!("Expected Normal view for grammar card with insufficient distractors"),
        }
    }

    #[test]
    fn grammar_quiz_options_contain_correct_answer() {
        real_dictionaries_or_skip!();

        let grammar_rule_id = get_first_grammar_rule_id();
        let grammar_card = create_grammar_card(grammar_rule_id);

        let rule_ids = vec![
            "01G00000000000000004000000",
            "01G00000000000000008000000",
            "01G0000000000000000C000000",
        ];
        let other_cards: Vec<Card> = rule_ids
            .into_iter()
            .map(|id| create_grammar_card(Ulid::from_string(id).expect("Invalid ULID")))
            .collect();

        let lang = NativeLanguage::Russian;

        let result = generation::generate_quiz(
            grammar_card.clone(),
            &other_cards,
            &lang,
            &mut LessonRandomizer::from_seed(42),
        );

        assert!(result.is_ok());

        match result.unwrap() {
            LessonCardView::Quiz(quiz) => {
                let correct_answer = grammar_card.answer(&lang).unwrap();
                let correct_text = correct_answer.text_projection();
                assert!(
                    quiz.options().iter().any(|o| o.text() == correct_text),
                    "Quiz options should contain the correct answer"
                );
            },
            _ => panic!("Expected Quiz view"),
        }
    }
}

mod generate_grammar_quiz_tests {
    use super::*;
    use crate::domain::RateMode;

    fn get_verb_rule_id() -> Ulid {
        crate::test_support::init_real_dictionaries();
        Ulid::from_string("01G00000000000000024000000").expect("Invalid ULID")
    }

    fn get_non_format_map_rule_id() -> Ulid {
        crate::test_support::init_real_dictionaries();
        Ulid::from_string("01KJ9AVWBGC2BT0DMFPDYYFEWB").expect("Invalid ULID")
    }

    fn create_known_vocab_set(word: &str) -> crate::domain::knowledge::KnowledgeSet {
        let mut ks = crate::domain::knowledge::KnowledgeSet::new();
        let card = Card::Vocabulary(crate::domain::VocabularyCard::new(
            crate::domain::value_objects::Question::new(word.to_string()).unwrap(),
        ));
        let study_card = ks.create_card(card).unwrap();
        let id = *study_card.card_id();
        ks.rate_card(
            id,
            Rating::Easy,
            RateMode::StandardLesson,
            RatingContext::Explicit,
        )
        .unwrap();
        ks.rate_card(
            id,
            Rating::Easy,
            RateMode::StandardLesson,
            RatingContext::Explicit,
        )
        .unwrap();
        ks
    }

    #[test]
    fn grammar_quiz_falls_back_to_normal_without_format_map() {
        real_dictionaries_or_skip!();

        let rule_id = get_non_format_map_rule_id();
        let grammar_card = create_grammar_card(rule_id);

        let ks = crate::domain::knowledge::KnowledgeSet::new();
        let result = generation::generate_grammar_quiz(
            grammar_card.clone(),
            &ks,
            &NativeLanguage::Russian,
            &mut LessonRandomizer::from_seed(42),
        );

        match result.unwrap() {
            LessonCardView::Normal(card) => assert_eq!(card, grammar_card),
            other => panic!("Expected Normal, got {:?}", other),
        }
    }

    #[test]
    fn grammar_quiz_generates_quiz_with_format_map() {
        real_dictionaries_or_skip!();

        let rule_id = get_verb_rule_id();
        let grammar_card = create_grammar_card(rule_id);

        let ks = create_known_vocab_set("食べる");

        let result = generation::generate_grammar_quiz(
            grammar_card,
            &ks,
            &NativeLanguage::Russian,
            &mut LessonRandomizer::from_seed(42),
        );
        let view = result.expect("should succeed");

        match &view {
            LessonCardView::GrammarQuiz(gq) => {
                assert_eq!(gq.quiz().options().len(), 4);
                assert_eq!(
                    gq.quiz()
                        .options()
                        .iter()
                        .filter(|o| o.is_correct())
                        .count(),
                    1
                );
                assert!(!gq.word_text().is_empty());
                assert!(gq.grammar_info().rule_id().is_some());
            },
            other => panic!("Expected GrammarQuiz, got {:?}", other),
        }
    }

    #[test]
    fn grammar_quiz_falls_back_without_known_vocab() {
        real_dictionaries_or_skip!();

        let rule_id = get_verb_rule_id();
        let grammar_card = create_grammar_card(rule_id);

        let ks = crate::domain::knowledge::KnowledgeSet::new();
        let result = generation::generate_grammar_quiz(
            grammar_card.clone(),
            &ks,
            &NativeLanguage::Russian,
            &mut LessonRandomizer::from_seed(42),
        );

        match result.unwrap() {
            LessonCardView::Normal(card) => assert_eq!(card, grammar_card),
            other => panic!("Expected Normal, got {:?}", other),
        }
    }

    #[test]
    fn grammar_quiz_view_carries_word_and_rule_title_for_renderer() {
        real_dictionaries_or_skip!();
        // Arrange
        real_dictionaries_or_skip!();

        let rule_id = get_verb_rule_id();
        let grammar_card = create_grammar_card(rule_id);
        let ks = create_known_vocab_set("食べる");

        // Act
        let view = generation::generate_grammar_quiz(
            grammar_card,
            &ks,
            &NativeLanguage::Russian,
            &mut LessonRandomizer::from_seed(42),
        )
        .expect("should succeed");

        // Assert: the lesson renderer forwards only gq.quiz() to QuizCardView
        // (rule title as question, inflected forms as options), so the full
        // view must carry the base word + rule title alongside it.
        // Regression guard for #502: renderer showed bare "～ます" with no word.
        let LessonCardView::GrammarQuiz(gq) = &view else {
            panic!("Expected GrammarQuiz, got {:?}", view);
        };
        assert_eq!(gq.word_text(), "食べる");
        assert_eq!(gq.grammar_info().pattern(), "～ます");
        assert!(!gq.grammar_info().description().is_empty());
        // The inner quiz card intentionally keeps the bare rule title as its
        // question — the word travels via word_text(), which the container
        // forwards as QuizCardView::grammar_base_word. Pin both sides.
        let forwarded_question = gq
            .quiz()
            .card()
            .question(&NativeLanguage::Russian)
            .expect("grammar card has a title")
            .text()
            .to_string();
        assert_eq!(forwarded_question, "～ます");
    }
}

mod generate_quiz_vocab_kanji_tests {
    use super::*;

    #[test]
    fn generate_quiz_vocab_with_distinct_answers() {
        real_dictionaries_or_skip!();
        let words = ["猫", "犬", "鳥", "魚"];
        let cards: Vec<Card> = words.iter().map(|w| create_vocab_card(w)).collect();

        let result = generation::generate_quiz(
            cards[0].clone(),
            &cards[1..],
            &NativeLanguage::Russian,
            &mut LessonRandomizer::from_seed(42),
        );

        match result.expect("should succeed") {
            LessonCardView::Quiz(quiz) => {
                assert_eq!(quiz.options().len(), 4);
                assert_eq!(quiz.options().iter().filter(|o| o.is_correct()).count(), 1);
            },
            other => panic!("Expected Quiz, got {:?}", other),
        }
    }

    #[test]
    fn generate_quiz_vocab_fallback_no_cards() {
        real_dictionaries_or_skip!();
        let card = create_vocab_card("猫");
        let result = generation::generate_quiz(
            card.clone(),
            &[],
            &NativeLanguage::Russian,
            &mut LessonRandomizer::from_seed(42),
        );
        match result.unwrap() {
            LessonCardView::Normal(c) => assert_eq!(c, card),
            other => panic!("Expected Normal, got {:?}", other),
        }
    }

    #[test]
    fn generate_quiz_vocab_fallback_insufficient_distinct() {
        real_dictionaries_or_skip!();
        let card = create_vocab_card("猫");
        let same = vec![card.clone()];
        let result = generation::generate_quiz(
            card.clone(),
            &same,
            &NativeLanguage::Russian,
            &mut LessonRandomizer::from_seed(42),
        );
        match result.unwrap() {
            LessonCardView::Normal(c) => assert_eq!(c, card),
            other => panic!("Expected Normal, got {:?}", other),
        }
    }

    #[test]
    fn generate_quiz_kanji_with_distinct_answers() {
        real_dictionaries_or_skip!();
        let kanji_cards: Vec<Card> = ["日", "月", "水", "火"]
            .iter()
            .map(|k| Card::Kanji(KanjiCard::new_test(k.to_string())))
            .collect();

        let result = generation::generate_quiz(
            kanji_cards[0].clone(),
            &kanji_cards[1..],
            &NativeLanguage::Russian,
            &mut LessonRandomizer::from_seed(42),
        );

        match result.expect("should succeed") {
            LessonCardView::Quiz(quiz) => {
                assert_eq!(quiz.options().len(), 4);
                assert_eq!(quiz.options().iter().filter(|o| o.is_correct()).count(), 1);
            },
            other => panic!("Expected Quiz for kanji, got {:?}", other),
        }
    }

    #[test]
    fn generate_quiz_uses_english_translations_for_english_locale() {
        real_dictionaries_or_skip!();
        let words = ["猫", "犬", "鳥", "魚"];
        let cards: Vec<Card> = words.iter().map(|w| create_vocab_card(w)).collect();

        let english_text = answer_text(&cards[0], NativeLanguage::English);
        let russian_text = answer_text(&cards[0], NativeLanguage::Russian);
        assert_ne!(
            english_text, russian_text,
            "test fixture: EN and RU translations must differ for {:?}",
            words[0]
        );

        let result = generation::generate_quiz(
            cards[0].clone(),
            &cards[1..],
            &NativeLanguage::English,
            &mut LessonRandomizer::from_seed(42),
        );

        match result.expect("English-locale quiz must be generated") {
            LessonCardView::Quiz(quiz) => {
                let correct = quiz
                    .options()
                    .iter()
                    .find(|o| o.is_correct())
                    .expect("quiz must have a correct option");
                assert_eq!(
                    correct.text(),
                    english_text,
                    "correct option must be the ENGLISH translation"
                );
                assert_ne!(
                    correct.text(),
                    russian_text,
                    "regression guard: option must not be the Russian translation"
                );
            },
            other => panic!("Expected Quiz, got {:?}", other),
        }
    }
}

mod generate_quiz_pos_filter_tests {
    use super::*;
    use crate::corpus::real_dictionaries_or_skip;
    use crate::domain::knowledge::lesson::types::LessonCardView;
    use crate::domain::value_objects::NativeLanguage;
    use std::collections::HashSet;

    #[test]
    fn generate_quiz_prefers_same_pos_distractors() {
        real_dictionaries_or_skip!();

        let verbs: Vec<Card> = ["食べる", "飲む", "読む", "書く"]
            .iter()
            .map(|w| create_vocab_card(w))
            .collect();

        let nouns: Vec<Card> = ["猫", "犬", "鳥"]
            .iter()
            .map(|w| create_vocab_card(w))
            .collect();

        let mut pool: Vec<Card> = verbs[1..].to_vec();
        pool.extend(nouns.clone());

        let verb_answers: HashSet<String> = verbs[1..]
            .iter()
            .filter_map(|c| c.answer(&NativeLanguage::Russian).ok())
            .map(|a| a.text_projection())
            .collect();

        let noun_answers: HashSet<String> = nouns
            .iter()
            .filter_map(|c| c.answer(&NativeLanguage::Russian).ok())
            .map(|a| a.text_projection())
            .collect();

        for _ in 0..20 {
            let result = generation::generate_quiz(
                verbs[0].clone(),
                &pool,
                &NativeLanguage::Russian,
                &mut LessonRandomizer::from_seed(42),
            );

            match result.expect("should succeed") {
                LessonCardView::Quiz(quiz) => {
                    for option in quiz.options().iter().filter(|o| !o.is_correct()) {
                        assert!(
                            verb_answers.contains(option.text()),
                            "Distractor '{}' should be a verb translation, got noun",
                            option.text()
                        );
                        assert!(
                            !noun_answers.contains(option.text()),
                            "Distractor '{}' should not be a noun translation",
                            option.text()
                        );
                    }
                },
                other => panic!("Expected Quiz, got {:?}", other),
            }
        }
    }

    #[test]
    fn generate_quiz_falls_back_to_other_pos() {
        real_dictionaries_or_skip!();

        let verb = create_vocab_card("食べる");
        let nouns: Vec<Card> = ["猫", "犬", "鳥"]
            .iter()
            .map(|w| create_vocab_card(w))
            .collect();

        let result = generation::generate_quiz(
            verb,
            &nouns,
            &NativeLanguage::Russian,
            &mut LessonRandomizer::from_seed(42),
        );

        match result.expect("should succeed") {
            LessonCardView::Quiz(quiz) => {
                assert_eq!(quiz.options().len(), 4);
                assert_eq!(quiz.options().iter().filter(|o| o.is_correct()).count(), 1);
            },
            other => panic!("Expected Quiz with fallback, got {:?}", other),
        }
    }

    #[test]
    fn generate_quiz_all_same_pos() {
        real_dictionaries_or_skip!();

        let verbs: Vec<Card> = ["食べる", "飲む", "読む", "書く"]
            .iter()
            .map(|w| create_vocab_card(w))
            .collect();

        let result = generation::generate_quiz(
            verbs[0].clone(),
            &verbs[1..],
            &NativeLanguage::Russian,
            &mut LessonRandomizer::from_seed(42),
        );

        match result.expect("should succeed") {
            LessonCardView::Quiz(quiz) => {
                assert_eq!(quiz.options().len(), 4);
                assert_eq!(quiz.options().iter().filter(|o| o.is_correct()).count(), 1);
            },
            other => panic!("Expected Quiz, got {:?}", other),
        }
    }

    #[test]
    fn generate_yesno_prefers_same_pos_distractor() {
        real_dictionaries_or_skip!();
        use rand::{SeedableRng, rngs::StdRng};

        let verbs: Vec<Card> = ["食べる", "飲む", "読む"]
            .iter()
            .map(|w| create_vocab_card(w))
            .collect();

        let nouns: Vec<Card> = ["猫", "犬", "鳥"]
            .iter()
            .map(|w| create_vocab_card(w))
            .collect();

        let mut pool: Vec<Card> = verbs[1..].to_vec();
        pool.extend(nouns.clone());

        let noun_answers: HashSet<String> = nouns
            .iter()
            .filter_map(|c| c.answer(&NativeLanguage::Russian).ok())
            .map(|a| a.text_projection())
            .collect();

        let mut noun_used_count = 0;
        let iterations = 100;

        for seed in 0..iterations {
            let mut rng = StdRng::seed_from_u64(seed);
            let result = generation::generate_yesno(
                verbs[0].clone(),
                &pool,
                &NativeLanguage::Russian,
                &mut rng,
            );

            if let Ok(LessonCardView::YesNo(yn)) = result {
                if !yn.is_correct() {
                    let uses_noun = noun_answers.iter().any(|na| yn.statement().contains(na));
                    if uses_noun {
                        noun_used_count += 1;
                    }
                }
            }
        }

        assert!(
            noun_used_count == 0,
            "No noun distractors when same-POS verbs available, got {}",
            noun_used_count
        );
    }

    #[test]
    fn generate_yesno_falls_back_to_other_pos() {
        real_dictionaries_or_skip!();
        use rand::{SeedableRng, rngs::StdRng};

        let verb = create_vocab_card("食べる");
        let nouns: Vec<Card> = ["猫", "犬", "鳥"]
            .iter()
            .map(|w| create_vocab_card(w))
            .collect();

        let mut rng = StdRng::seed_from_u64(42);
        let result = generation::generate_yesno(verb, &nouns, &NativeLanguage::Russian, &mut rng);

        match result.expect("should succeed") {
            LessonCardView::YesNo(yn) => {
                assert!(!yn.statement().is_empty());
            },
            other => panic!("Expected YesNo with fallback, got {:?}", other),
        }
    }
}

mod grammar_rule_pos_pin {
    use super::*;
    use crate::corpus::real_dictionaries_or_skip;
    use crate::domain::PartOfSpeech;
    use crate::domain::Question;
    use crate::domain::knowledge::{GrammarRuleCard, KnowledgeSet, VocabularyCard};
    use crate::domain::memory::{Difficulty, MemoryState, Stability};
    use chrono::Utc;
    use ulid::Ulid;

    fn known_word(ks: &mut KnowledgeSet, word: &str, pos: PartOfSpeech) {
        let card = VocabularyCard::new_with_pos(
            Question::new(word.to_string()).expect("word"),
            Some(pos),
            None,
        );
        let study_card = ks.create_card(Card::Vocabulary(card)).expect("create");
        ks.study_cards_mut_for_test()
            .get_mut(study_card.card_id())
            .expect("card")
            .seed_first_review(MemoryState::new(
                Stability::new(30.0).expect("stability"),
                Difficulty::new(4.0).expect("difficulty"),
                Utc::now(),
            ));
    }

    /// Every multi-POS rule of the corpus takes its FIRST part of speech
    /// of `apply_to()` in the lesson quiz — an order fixed by the
    /// declaration order of `PartOfSpeech`, not by a hash layout. One
    /// rule catches a map-walk consumer in about half the processes;
    /// three rules catch it in most.
    #[test]
    fn a_multi_pos_rule_takes_its_first_part_of_speech() {
        real_dictionaries_or_skip!();

        // The three rules of the pinned corpus with more than one part of
        // speech, and the words of their first part of speech in the
        // declaration order of `PartOfSpeech`.
        // Every multi-POS rule of the pinned corpus is covered: a fourth
        // one would slip past this pin.
        let multi_pos = crate::dictionary::grammar::GRAMMAR_RULES
            .get()
            .expect("the corpus is loaded by real_dictionaries_or_skip above")
            .iter()
            .filter(|rule| rule.apply_to().len() > 1)
            .count();
        assert_eq!(multi_pos, 3, "the corpus has three multi-POS rules");

        let cases: [(&str, &[&str]); 3] = [
            ("01G000000000000000SW000000", &["大きい", "高い", "新しい"]),
            ("01G000000000000000W0000000", &["食べる", "飲む", "読む"]),
            ("01G000000000000000WG000000", &["食べる", "飲む", "読む"]),
        ];

        for (rule, expected_words) in cases {
            let rule_id = Ulid::from_string(rule).expect("rule id");
            let corpus_rule = crate::dictionary::grammar::get_rule_by_id(&rule_id)
                .unwrap_or_else(|| panic!("the corpus rule {rule} must be in the pinned corpus"));
            assert!(
                corpus_rule.apply_to().len() > 1,
                "the listed rule {rule} must still have more than one part of speech",
            );
            let mut ks = KnowledgeSet::new();
            for word in ["食べる", "飲む", "読む"] {
                known_word(&mut ks, word, PartOfSpeech::Verb);
            }
            for word in ["大きい", "高い", "新しい"] {
                known_word(&mut ks, word, PartOfSpeech::IAdjective);
            }
            let grammar_card = Card::Grammar(GrammarRuleCard::new_test_with_id(rule_id));

            // Act: the quiz of two seeds over the same hand.
            let word_of = |seed: u64| -> String {
                match generation::generate_grammar_quiz(
                    grammar_card.clone(),
                    &ks,
                    &NativeLanguage::Russian,
                    &mut LessonRandomizer::from_seed(seed),
                )
                .expect("grammar quiz")
                {
                    LessonCardView::GrammarQuiz(quiz) => quiz.word_text().to_string(),
                    other => format!("{other:?}"),
                }
            };
            let first = word_of(7);
            let second = word_of(8);

            // Assert: the words of the FIRST part of speech, both times.
            for word in [&first, &second] {
                assert!(
                    expected_words.contains(&word.as_str()),
                    "rule {rule} takes its first part of speech, got {word}"
                );
            }
        }
    }
}
