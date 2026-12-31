use super::*;
use crate::corpus::real_dictionaries_or_skip;
use crate::domain::StudyCard;
use crate::domain::knowledge::KanjiCard;
use crate::domain::knowledge::lesson::types::LessonCardView;
use crate::domain::memory::{Difficulty, MemoryState, Rating, Stability};
use chrono::Utc;
use rand::{SeedableRng, rngs::StdRng};

use super::super::LessonViewGenerator;
use crate::dictionary::example::{EXAMPLE_INDEX_TEST_LOCK, reset_example_index_for_test};

mod grammar_card_view_tests {
    use super::*;

    fn make_ks() -> KnowledgeSet {
        let mut ks = KnowledgeSet::new();
        for w in ["猫", "犬", "鳥"] {
            ks.create_card(Card::Vocabulary(VocabularyCard::new(
                Question::new(w.to_string()).unwrap(),
            )))
            .unwrap();
        }
        ks
    }

    #[test]
    fn grammar_new_card_always_normal() {
        let rule_id = ulid::Ulid::from_string("01KJ9AVWBGC2BT0DMFPDYYFEWB").unwrap();
        let sc = StudyCard::new(Card::Grammar(GrammarRuleCard::new_test_with_id(rule_id)));
        let ks = make_ks();
        let mut generator = LessonViewGenerator::new(&ks, NativeLanguage::Russian);
        for seed in 0u64..50 {
            let mut rng = StdRng::seed_from_u64(seed);
            assert!(matches!(
                generator.apply_view(&sc, true, &mut rng),
                LessonCardView::Normal(_)
            ));
        }
    }

    #[test]
    fn grammar_review_card_always_normal() {
        let rule_id = ulid::Ulid::from_string("01KJ9AVWBGC2BT0DMFPDYYFEWB").unwrap();
        let sc = StudyCard::new(Card::Grammar(GrammarRuleCard::new_test_with_id(rule_id)));
        let ks = make_ks();
        let mut generator = LessonViewGenerator::new(&ks, NativeLanguage::Russian);
        for seed in 0u64..50 {
            let mut rng = StdRng::seed_from_u64(seed);
            assert!(matches!(
                generator.apply_view(&sc, false, &mut rng),
                LessonCardView::Normal(_)
            ));
        }
    }
}

mod kanji_view_tests {
    use super::*;
    use crate::domain::QuizMode;

    fn make_ks() -> KnowledgeSet {
        let mut ks = KnowledgeSet::new();
        for k in ["日", "月", "水", "火", "木"] {
            ks.create_card(Card::Kanji(KanjiCard::new_test(k.to_string())))
                .unwrap();
        }
        ks
    }

    fn make_reviewed_kanji(
        kanji: &str,
        stability: f64,
        difficulty: f64,
        rating: Rating,
    ) -> StudyCard {
        let card = Card::Kanji(KanjiCard::new_test(kanji.to_string()));
        let mut sc = StudyCard::new(card);
        let mem = MemoryState::new(
            Stability::new(stability).unwrap(),
            Difficulty::new(difficulty).unwrap(),
            Utc::now(),
        );
        sc.apply_review(mem, rating);
        sc
    }

    /// uwuwu #3447 (US-1, US-5): a kanji review is the same format on
    /// every seed — the meaning quiz. No random draw, no reading quiz, no
    /// yes/no, no plain question card, no sensor writing.
    #[test]
    fn kanji_review_is_a_meaning_quiz_under_every_seed() {
        real_dictionaries_or_skip!();
        let ks = make_ks();
        let sc = make_reviewed_kanji("日", 5.0, 3.0, Rating::Good);
        let mut generator = LessonViewGenerator::new(&ks, NativeLanguage::Russian);

        for seed in 0..300 {
            let mut rng = StdRng::seed_from_u64(seed);
            match generator.apply_view(&sc, false, &mut rng) {
                LessonCardView::KanjiMeaning(meaning) => {
                    assert_eq!(meaning.quiz().mode(), QuizMode::Single, "seed {seed}");
                    assert_eq!(meaning.quiz().options().len(), 4, "seed {seed}");
                    assert_eq!(meaning.contrast().len(), 3, "seed {seed}");
                },
                other => panic!("seed {seed}: a kanji review is a meaning quiz, got {other:?}"),
            }
        }
    }

    /// Loads the real furigana dictionary when the process slot is still
    /// empty; skips (returns false) when a fixture without the word under
    /// test already owns the slot.
    fn furigana_dict_with(word: &str) -> bool {
        if crate::dictionary::furigana_dict::get_furigana_dict()
            .is_some_and(|dict| !dict.lookup_word(word).is_empty())
        {
            return true;
        }
        if crate::dictionary::furigana_dict::is_furigana_dict_loaded() {
            return false;
        }
        let path = crate::corpus::cdn_dir()
            .join("dictionaries")
            .join("JmdictFurigana.txt");
        if crate::corpus::corpus_absent(&path, "furigana dictionary") {
            return false;
        }
        let Ok(content) = std::fs::read_to_string(&path) else {
            return false;
        };
        let _ = crate::dictionary::furigana_dict::init_furigana_dict(&content);
        crate::dictionary::furigana_dict::get_furigana_dict()
            .is_some_and(|dict| !dict.lookup_word(word).is_empty())
    }

    /// uwuwu #3447 (US-3): the reading step checks one deck word read
    /// without furigana over the studied kanji; the options are whole-word
    /// readings with the target's reading swapped.
    #[test]
    fn kanji_reading_word_picks_the_deck_word_and_swaps_the_target_reading() {
        real_dictionaries_or_skip!();
        if !furigana_dict_with("相手") {
            return;
        }
        let mut ks = make_ks();
        ks.create_card(crate::domain::Card::Vocabulary(
            crate::domain::VocabularyCard::from_known_word("相手", &NativeLanguage::Russian)
                .expect("相手 is in the dictionary"),
        ))
        .unwrap();
        let card = Card::Kanji(KanjiCard::new_test("相".to_string()));
        let mut rng = StdRng::seed_from_u64(42);

        let view =
            generation::generate_kanji_reading_word(card, &ks, &NativeLanguage::Russian, &mut rng)
                .unwrap();

        let LessonCardView::KanjiWordReading(reading) = view else {
            panic!("a kanji reading step is a word reading, got {view:?}");
        };
        assert_eq!(reading.word(), "相手");
        assert_eq!(reading.options().len(), 4);
        let correct: Vec<&str> = reading
            .options()
            .iter()
            .filter(|o| o.is_correct())
            .map(|o| o.text())
            .collect();
        assert_eq!(correct, ["あいて"], "the dictionary reading is the answer");
        for option in reading.options().iter().filter(|o| !o.is_correct()) {
            assert!(
                option.text().ends_with('手') || option.text().contains('て'),
                "distractor keeps the rest of the word: {}",
                option.text()
            );
        }
    }

    /// uwuwu #3447 (US-4): the writing step assembles the kanji from
    /// tiles into structure zones; a wrong zone is reported per zone.
    #[test]
    fn kanji_writing_zones_match_the_structure_and_check_per_zone() {
        real_dictionaries_or_skip!();
        crate::test_support::init_kanji_structures_from_cdn();
        if !crate::dictionary::kanji_structure::is_kanji_structure_loaded() {
            return;
        }
        let card = Card::Kanji(KanjiCard::new_test("語".to_string()));
        let mut rng = StdRng::seed_from_u64(42);

        let view =
            generation::generate_kanji_writing(card, &NativeLanguage::Russian, &mut rng).unwrap();

        let LessonCardView::KanjiWriting(writing) = view else {
            panic!("a kanji writing step is the constructor, got {view:?}");
        };
        // 語 = ⿰言吾 in the IDS data: two zones.
        assert_eq!(writing.zones().len(), 2);
        assert_eq!(writing.zones()[0].answer(), "言");
        assert_eq!(writing.zones()[1].answer(), "吾");
        for tile in ['言', '吾'] {
            assert!(
                writing.tiles().contains(&tile),
                "tile {tile} is in the bank"
            );
        }
        assert!(writing.tiles().len() <= 8, "the bank stays small");
        assert!(writing.is_correct(&[vec!['言'], vec!['吾']],));
        assert!(!writing.is_correct(&[vec!['吾'], vec!['言']]));
        assert_eq!(
            writing.zone_correct(&[vec!['言'], vec!['五']]),
            [true, false]
        );
    }

    /// uwuwu #3447 (decision 5, review round 1 High/Common 2): no
    /// constructor from strokes (人, 十 — the owner's «шаг выпадает») and
    /// none when a component is outside the font (言 = 亠 + 𠄠 + 口, SIP).
    #[rstest::rstest]
    #[case::strokes('人')]
    #[case::strokes_with_dictionary_leaf('十')]
    #[case::sip_component('言')]
    fn kanji_writing_drops_stroke_and_unrenderable_decompositions(#[case] kanji: char) {
        real_dictionaries_or_skip!();
        crate::test_support::init_kanji_structures_from_cdn();
        if !crate::dictionary::kanji_structure::is_kanji_structure_loaded() {
            return;
        }
        let card = Card::Kanji(KanjiCard::new_test(kanji.to_string()));
        let mut rng = StdRng::seed_from_u64(42);

        let view =
            generation::generate_kanji_writing(card.clone(), &NativeLanguage::Russian, &mut rng)
                .unwrap();

        assert_eq!(
            view,
            LessonCardView::Normal(card),
            "{kanji} gets no constructor"
        );
    }

    /// Every tile of a rendered constructor is a glyph the JP font
    /// carries: nothing above the BMP.
    #[test]
    fn kanji_writing_tiles_stay_on_the_bmp() {
        real_dictionaries_or_skip!();
        crate::test_support::init_kanji_structures_from_cdn();
        if !crate::dictionary::kanji_structure::is_kanji_structure_loaded() {
            return;
        }
        let mut rng = StdRng::seed_from_u64(42);
        let mut built = 0;
        for kanji in ["長", "語", "持", "時", "駅", "題"] {
            let card = Card::Kanji(KanjiCard::new_test(kanji.to_string()));
            let view = generation::generate_kanji_writing(card, &NativeLanguage::Russian, &mut rng)
                .unwrap();
            let LessonCardView::KanjiWriting(writing) = view else {
                continue;
            };
            built += 1;
            for tile in writing.tiles() {
                assert!(
                    generation::is_renderable_component(*tile),
                    "{kanji}: tile {tile} is not drawable"
                );
            }
        }
        assert!(built >= 5, "fixture sanity: {built} of the six kanji build");
    }

    /// uwuwu #3447 (decision 5): a kanji without a decomposition record
    /// (一) has no constructor step.
    #[test]
    fn kanji_writing_falls_back_without_a_structure_record() {
        real_dictionaries_or_skip!();
        crate::test_support::init_kanji_structures_from_cdn();
        if !crate::dictionary::kanji_structure::is_kanji_structure_loaded() {
            return;
        }
        let card = Card::Kanji(KanjiCard::new_test("一".to_string()));
        let mut rng = StdRng::seed_from_u64(42);

        let view =
            generation::generate_kanji_writing(card.clone(), &NativeLanguage::Russian, &mut rng)
                .unwrap();

        assert_eq!(view, LessonCardView::Normal(card));
    }

    /// uwuwu #3447 (US-2): the wrong options are orthographic neighbours,
    /// and each carries the components that tell it from the target, so
    /// the answer card can show the difference after a mistake.
    #[test]
    fn kanji_meaning_distractors_are_lookalike_neighbours_with_differing_components() {
        real_dictionaries_or_skip!();
        crate::test_support::init_kanji_structures_from_cdn();
        if !crate::dictionary::kanji_structure::is_kanji_structure_loaded() {
            return;
        }
        let ks = make_ks();
        let sc = make_reviewed_kanji("持", 5.0, 3.0, Rating::Good);
        let mut generator = LessonViewGenerator::new(&ks, NativeLanguage::Russian);

        let mut rng = StdRng::seed_from_u64(42);
        let LessonCardView::KanjiMeaning(meaning) = generator.apply_view(&sc, false, &mut rng)
        else {
            panic!("a kanji review is a meaning quiz");
        };

        let tai = meaning
            .contrast()
            .iter()
            .find(|o| o.kanji() == '待')
            .expect("待 is a look-alike distractor of 持");
        assert_eq!(tai.target_differing(), ["扌"]);
        assert_eq!(tai.own_differing(), ["彳"]);
        for option in meaning.contrast() {
            assert_ne!(option.kanji(), '持', "the target is not its own distractor");
        }
    }
}

mod defensive_new_vocab_view_tests {
    use super::*;

    #[test]
    fn new_vocab_slipping_into_lesson_gets_defensive_normal() {
        real_dictionaries_or_skip!();
        let ks = create_knowledge_set_with_vocab(&["猫", "犬", "鳥", "魚"]);
        let sc = StudyCard::new(create_vocab_card("猫"));
        let mut generator = LessonViewGenerator::new(&ks, NativeLanguage::Russian);

        for seed in 0..50 {
            let mut rng = StdRng::seed_from_u64(seed);
            assert!(
                matches!(
                    generator.apply_view(&sc, true, &mut rng),
                    LessonCardView::Normal(_)
                ),
                "a new word slipping past the Exclude policy must get a defensive Normal showing"
            );
        }
    }
}

mod defensive_new_kanji_view_tests {
    use super::*;

    #[test]
    fn new_kanji_slipping_into_lesson_gets_defensive_normal() {
        real_dictionaries_or_skip!();
        let mut ks = KnowledgeSet::new();
        for k in ["日", "月", "水", "火", "木"] {
            ks.create_card(Card::Kanji(KanjiCard::new_test(k.to_string())))
                .unwrap();
        }
        let sc = StudyCard::new(Card::Kanji(KanjiCard::new_test("日".to_string())));
        let mut generator = LessonViewGenerator::new(&ks, NativeLanguage::Russian);

        for seed in 0..50 {
            let mut rng = StdRng::seed_from_u64(seed);
            assert!(
                matches!(
                    generator.apply_view(&sc, true, &mut rng),
                    LessonCardView::Normal(_)
                ),
                "a new kanji slipping past the Exclude policy must get a defensive Normal showing"
            );
        }
    }
}

/// Review-vocabulary view distribution fixtures. The late-stage fixture
/// needs a studied grammar rule applicable to the verb under test so that
/// GrammarMutated is reachable; distractor words cover QUIZ_OPTIONS_COUNT.
/// Shared by the strict-recall and repeat-pool test modules below.
const VERB_RULE_ID: &str = "01G00000000000000024000000";
const DISTRACTOR_WORDS: &[&str] = &["食べる", "飲む", "行く", "読む", "書く", "話す"];

fn make_review_vocab_ks() -> KnowledgeSet {
    crate::test_support::init_real_dictionaries();
    let mut ks = create_knowledge_set_with_vocab(DISTRACTOR_WORDS);
    let rule_id = ulid::Ulid::from_string(VERB_RULE_ID).expect("valid ULID");
    let grammar_sc = ks.create_card(create_grammar_card(rule_id)).unwrap();
    // Only studied (non-new) rules participate in mutations.
    ks.mark_card_as_known(*grammar_sc.card_id()).unwrap();
    ks
}

mod review_vocab_strict_recall_tests {
    use super::*;

    const ITERATIONS: u64 = 500;

    fn make_late_stage_card(word: &str) -> StudyCard {
        create_study_card_with_memory(word, 5.0, 3.0, Rating::Good)
    }

    fn make_known_card(word: &str) -> StudyCard {
        create_study_card_with_memory(word, 25.0, 3.0, Rating::Easy)
    }

    fn make_high_difficulty_card(word: &str) -> StudyCard {
        // Four Good reviews keep the card high-difficulty (difficulty 8,
        // stability 3) while making it eligible for the Reversed format.
        let card = create_vocab_card(word);
        let mut study_card = StudyCard::new(card);
        for _ in 0..4 {
            study_card.apply_review(
                MemoryState::new(
                    Stability::new(3.0).unwrap(),
                    Difficulty::new(8.0).unwrap(),
                    Utc::now(),
                ),
                Rating::Good,
            );
        }
        assert!(study_card.memory().is_high_difficulty());
        assert_eq!(study_card.memory().good_review_count(), 4);
        study_card
    }

    fn count_views(
        study_card: &StudyCard,
        ks: &KnowledgeSet,
    ) -> std::collections::HashMap<&'static str, usize> {
        let mut generator = LessonViewGenerator::new(ks, NativeLanguage::Russian);
        let mut counts = std::collections::HashMap::<&'static str, usize>::new();
        for seed in 0..ITERATIONS {
            let mut rng = StdRng::seed_from_u64(seed);
            let key = match generator.apply_view(study_card, false, &mut rng) {
                LessonCardView::Normal(_) => "normal",
                LessonCardView::Quiz(_) => "quiz",
                LessonCardView::YesNo(_) => "yesno",
                LessonCardView::Reversed(_) => "reversed",
                LessonCardView::GrammarMutated { .. } => "mutated",
                LessonCardView::AudioRecall(_) => "audio",
                LessonCardView::Example { .. } => "example",
                other => panic!("unexpected view for review vocab: {other:?}"),
            };
            *counts.entry(key).or_default() += 1;
        }
        counts
    }

    #[test]
    fn in_progress_vocab_never_gets_quiz_or_yesno() {
        real_dictionaries_or_skip!();
        // Parallel sibling tests install an examples index into the shared
        // global store: isolate this test from it (empty index = no
        // example-view slots in the ladder).
        let _index_guard = EXAMPLE_INDEX_TEST_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        reset_example_index_for_test();
        let ks = make_review_vocab_ks();
        let study_card = make_late_stage_card("食べる");
        assert!(study_card.memory().is_in_progress());

        let counts = count_views(&study_card, &ks);
        assert_eq!(
            counts.get("quiz").copied().unwrap_or(0),
            0,
            "late-stage (in_progress) vocab must never get a recognition Quiz"
        );
        assert_eq!(
            counts.get("yesno").copied().unwrap_or(0),
            0,
            "late-stage (in_progress) vocab must never get a YesNo card"
        );
    }

    #[test]
    fn known_vocab_never_gets_quiz_or_yesno() {
        real_dictionaries_or_skip!();
        // Parallel sibling tests install an examples index into the shared
        // global store: isolate this test from it (empty index = no
        // example-view slots in the ladder).
        let _index_guard = EXAMPLE_INDEX_TEST_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        reset_example_index_for_test();
        let ks = make_review_vocab_ks();
        let study_card = make_known_card("食べる");
        assert!(study_card.memory().is_known_card());

        let counts = count_views(&study_card, &ks);
        assert_eq!(
            counts.get("quiz").copied().unwrap_or(0),
            0,
            "known vocab must never get a recognition Quiz"
        );
        assert_eq!(
            counts.get("yesno").copied().unwrap_or(0),
            0,
            "known vocab must never get a YesNo card"
        );
    }

    #[test]
    fn late_stage_vocab_produces_all_strict_recall_forms() {
        real_dictionaries_or_skip!();
        // Parallel sibling tests install an examples index into the shared
        // global store: isolate this test from it (empty index = no
        // example-view slots in the ladder).
        let _index_guard = EXAMPLE_INDEX_TEST_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        reset_example_index_for_test();
        let ks = make_review_vocab_ks();
        let study_card = make_late_stage_card("食べる");

        let counts = count_views(&study_card, &ks);
        for form in ["normal", "audio", "reversed", "mutated"] {
            assert!(
                counts.get(form).copied().unwrap_or(0) > 0,
                "late-stage vocab must produce {form} views, got {counts:?}"
            );
        }
    }

    #[test]
    fn high_difficulty_vocab_produces_all_five_forms() {
        real_dictionaries_or_skip!();
        // Parallel sibling tests install an examples index into the shared
        // global store: isolate this test from it (empty index = no
        // example-view slots in the ladder).
        let _index_guard = EXAMPLE_INDEX_TEST_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        reset_example_index_for_test();
        let ks = make_review_vocab_ks();
        let study_card = make_high_difficulty_card("食べる");

        let counts = count_views(&study_card, &ks);
        for form in ["normal", "quiz", "yesno", "audio", "reversed"] {
            assert!(
                counts.get(form).copied().unwrap_or(0) > 0,
                "high-difficulty vocab must produce {form} views, got {counts:?}"
            );
        }
        assert_eq!(
            counts.get("mutated").copied().unwrap_or(0),
            0,
            "high-difficulty vocab is not eligible for GrammarMutated"
        );
    }
}

// ═══════════════════ #528 example-recall slot ═══════════════════

mod example_slot_tests {
    use super::*;
    use crate::dictionary::example::{
        EXAMPLE_INDEX_TEST_LOCK, init_example_index, reset_example_index_for_test,
    };

    fn make_late_stage_card(word: &str) -> StudyCard {
        create_study_card_with_memory(word, 5.0, 3.0, Rating::Good)
    }

    const EXAMPLE_INDEX_JSON: &str = r#"{
        "v": 1, "h": "t", "s": 1,
        "words": { "食べる": {"refs": [[0, 0, 3]]} }
    }"#;

    #[test]
    fn vocab_reviews_never_draw_the_example_view_anymore() {
        real_dictionaries_or_skip!();
        // #528 v2: the example-recall slot is gone from the per-showing
        // ladder — companions are attached by the final layout pass
        // (see `example_companions`). No RNG seed may produce the view.
        let _index_guard = EXAMPLE_INDEX_TEST_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        reset_example_index_for_test();
        init_example_index(EXAMPLE_INDEX_JSON).expect("fixture index");

        let ks = make_review_vocab_ks();
        let study_card = make_late_stage_card("食べる");

        let mut generator = LessonViewGenerator::new(&ks, NativeLanguage::Russian);
        for seed in 0..200u64 {
            let mut rng = StdRng::seed_from_u64(seed);
            assert!(
                !matches!(
                    generator.apply_view(&study_card, false, &mut rng),
                    LessonCardView::Example { .. }
                ),
                "the per-showing ladder must not draw the example view (companions own it)"
            );
        }
        reset_example_index_for_test();
    }
}
