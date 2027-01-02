use super::*;
use crate::corpus::real_dictionaries_or_skip;
use crate::dictionary::kanji::{get_all_kanji, get_kanji_info};
use crate::dictionary::kanji_components::kanji_tiles;
use crate::domain::knowledge::KanjiCard;
use crate::domain::knowledge::lesson::types::LessonCardView;
use crate::domain::memory::{Difficulty, MemoryState, Rating, Stability};
use crate::domain::{ConstructorZone, StudyCard};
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

    /// uwuwu #3484: a kun reading enters a word distractor as its segment
    /// only — the body before its own okurigana. The corpus stores full
    /// kun forms without a segment dot, so the body comes from the
    /// furigana span at position 0; a dot, when present, cuts first. An
    /// ambiguous or missing span drops the candidate instead of guessing.
    #[rstest::rstest]
    #[case::segment_from_span('見', "みる", Some("み"))]
    #[case::ambiguous_span_is_skipped('下', "さがる", None)]
    #[case::no_entry_is_skipped('飲', "のむ", None)]
    #[case::dot_reading_gives_body('集', "あつ.まる", Some("あつ"))]
    #[case::leading_dot_is_skipped('集', ".まる", None)]
    #[case::katakana_span_is_normalized('検', "けんしょう", Some("けん"))]
    fn kun_segment_is_the_body_before_the_kanjis_own_okurigana(
        #[case] kanji: char,
        #[case] full_reading: &str,
        #[case] expected: Option<&str>,
    ) {
        // Arrange
        let dict = crate::dictionary::furigana_dict::FuriganaDictionary::from_text(
            "見る|みる|0:み\n下がる|さがる|0:さが\n下りる|さがる|0:さ\n検証|ケンショウ|0:ケン",
        )
        .unwrap();
        let entries = dict.lookup_prefixed(&kanji.to_string());

        // Act
        let segment = generation::kun_reading::kun_segment(kanji, full_reading, &entries);

        // Assert
        assert_eq!(segment.as_deref(), expected);
    }

    /// uwuwu #3484 (plan review Low-2, code review Low): the production
    /// candidate path converts the extracted segment to the slot script
    /// before splicing — a katakana slot gets `カタ`, a hiragana slot
    /// gets `かた`, never the raw segment from the dictionary span.
    #[rstest::rstest]
    #[case::katakana_slot("ゴ", "カタ")]
    #[case::hiragana_slot("ご", "かた")]
    fn reading_candidates_segment_follows_the_slot_script(
        #[case] slot_reading: &str,
        #[case] expected_segment: &str,
    ) {
        // Arrange
        real_dictionaries_or_skip!();
        if !furigana_dict_with("語る") {
            return;
        }
        let dict = crate::dictionary::furigana_dict::get_furigana_dict()
            .expect("the furigana dictionary is loaded by furigana_dict_with");
        let info =
            crate::dictionary::kanji::get_kanji_info("語").expect("語 is in the kanji dictionary");

        // Act
        let candidates =
            generation::kun_reading::target_reading_candidates('語', info, slot_reading, dict);

        // Assert
        assert!(
            candidates.iter().any(|c| c == expected_segment),
            "slot {slot_reading}: segment converted to {expected_segment}, got {candidates:?}"
        );
    }

    /// uwuwu #3484: for `集まる` no distractor glues the full kun reading
    /// onto the word okurigana; every option carries `まる` exactly once.
    #[test]
    fn reading_distractors_for_atsumaru_keep_the_word_okurigana_once() {
        real_dictionaries_or_skip!();
        if !furigana_dict_with("集まる") {
            return;
        }
        let mut ks = make_ks();
        ks.create_card(crate::domain::Card::Vocabulary(
            crate::domain::VocabularyCard::from_known_word("集まる", &NativeLanguage::Russian)
                .expect("集まる is in the dictionary"),
        ))
        .unwrap();
        let card = Card::Kanji(KanjiCard::new_test("集".to_string()));
        let mut rng = StdRng::seed_from_u64(42);

        let view =
            generation::generate_kanji_reading_word(card, &ks, &NativeLanguage::Russian, &mut rng)
                .unwrap();

        let LessonCardView::KanjiWordReading(reading) = view else {
            panic!("a kanji reading step is a word reading, got {view:?}");
        };
        assert_eq!(reading.word(), "集まる");
        assert_eq!(reading.options().len(), 4);
        let correct: Vec<&str> = reading
            .options()
            .iter()
            .filter(|o| o.is_correct())
            .map(|o| o.text())
            .collect();
        assert_eq!(
            correct,
            ["あつまる"],
            "the dictionary reading is the answer"
        );
        for option in reading.options() {
            assert_ne!(
                option.text(),
                "あつまるまる",
                "full kun reading glued to okurigana"
            );
            assert_eq!(
                option.text().matches("まる").count(),
                1,
                "word okurigana kept exactly once: {}",
                option.text()
            );
            assert!(
                option.text().ends_with("まる"),
                "distractor differs only in the kanji segment: {}",
                option.text()
            );
        }
    }

    /// uwuwu #3484: for `語る` the full kun reading `かたる` never enters
    /// as a segment — `げんかたる` and friends cannot arise.
    #[test]
    fn reading_distractors_for_kataru_never_insert_the_full_kun_reading() {
        real_dictionaries_or_skip!();
        if !furigana_dict_with("語る") {
            return;
        }
        let mut ks = make_ks();
        ks.create_card(crate::domain::Card::Vocabulary(
            crate::domain::VocabularyCard::from_known_word("語る", &NativeLanguage::Russian)
                .expect("語る is in the dictionary"),
        ))
        .unwrap();
        let card = Card::Kanji(KanjiCard::new_test("語".to_string()));
        let mut rng = StdRng::seed_from_u64(42);

        let view =
            generation::generate_kanji_reading_word(card, &ks, &NativeLanguage::Russian, &mut rng)
                .unwrap();

        let LessonCardView::KanjiWordReading(reading) = view else {
            panic!("a kanji reading step is a word reading, got {view:?}");
        };
        assert_eq!(reading.word(), "語る");
        assert_eq!(reading.options().len(), 4);
        let correct: Vec<&str> = reading
            .options()
            .iter()
            .filter(|o| o.is_correct())
            .map(|o| o.text())
            .collect();
        assert_eq!(correct, ["かたる"], "the dictionary reading is the answer");
        for option in reading.options().iter().filter(|o| !o.is_correct()) {
            assert_ne!(
                option.text(),
                "げんかたる",
                "full kun reading glued to okurigana"
            );
            let segment = option
                .text()
                .strip_suffix('る')
                .expect("every option keeps the word okurigana");
            assert_ne!(
                segment,
                "かたる",
                "full kun reading inserted as the segment: {}",
                option.text()
            );
        }
    }

    /// uwuwu #3484: corpus table of twelve (kanji, okurigana word) pairs.
    /// Wherever a reading step is generated, every option keeps the word
    /// okurigana exactly once; at most two of the twelve may degrade to
    /// Normal for lack of resolvable segments (the plan's deficit bound).
    #[test]
    fn reading_steps_for_okurigana_words_keep_the_suffix_once_across_the_corpus_table() {
        real_dictionaries_or_skip!();
        const TABLE: &[(&str, &str, &str, &str)] = &[
            ("集", "集まる", "あつまる", "まる"),
            ("語", "語る", "かたる", "る"),
            ("食", "食べる", "たべる", "べる"),
            ("飲", "飲む", "のむ", "む"),
            ("書", "書く", "かく", "く"),
            ("話", "話す", "はなす", "す"),
            ("読", "読む", "よむ", "む"),
            ("買", "買う", "かう", "う"),
            ("帰", "帰る", "かえる", "る"),
            ("行", "行く", "いく", "く"),
            ("会", "会う", "あう", "う"),
            ("知", "知る", "しる", "る"),
        ];
        let mut generated = 0usize;
        let mut attempted = 0usize;
        for (kanji, word, correct, suffix) in TABLE {
            if !furigana_dict_with(word) {
                continue;
            }
            attempted += 1;
            let mut ks = make_ks();
            ks.create_card(crate::domain::Card::Vocabulary(
                crate::domain::VocabularyCard::from_known_word(word, &NativeLanguage::Russian)
                    .expect("table word is in the dictionary"),
            ))
            .unwrap();
            let card = Card::Kanji(KanjiCard::new_test((*kanji).to_string()));
            let mut rng = StdRng::seed_from_u64(42);
            let view = generation::generate_kanji_reading_word(
                card,
                &ks,
                &NativeLanguage::Russian,
                &mut rng,
            )
            .unwrap();
            let LessonCardView::KanjiWordReading(reading) = view else {
                continue;
            };
            generated += 1;
            assert_eq!(reading.word(), *word);
            assert_eq!(reading.options().len(), 4);
            let corrects: Vec<&str> = reading
                .options()
                .iter()
                .filter(|o| o.is_correct())
                .map(|o| o.text())
                .collect();
            assert_eq!(corrects, [*correct], "the dictionary reading is the answer");
            // Structural invariant: the word okurigana tail is kept
            // exactly once and only the kanji segment in front of it
            // changes. A substring count would misfire on one-kana
            // suffixes that also occur inside a segment.
            let correct_segment = correct
                .strip_suffix(suffix)
                .expect("the table suffix tails the correct reading");
            for option in reading.options() {
                let segment = option.text().strip_suffix(suffix).unwrap_or_else(|| {
                    panic!(
                        "{word}: distractor keeps the word okurigana: {}",
                        option.text()
                    )
                });
                if !option.is_correct() {
                    assert_ne!(
                        segment,
                        correct_segment,
                        "{word}: distractor differs in the kanji segment: {}",
                        option.text()
                    );
                }
            }
        }
        // A fixture dictionary installed by a parallel test may lack
        // most table words; the deficit bound then proves nothing and
        // the test skips, like its siblings.
        if attempted < TABLE.len() {
            return;
        }
        assert!(
            generated >= TABLE.len() - 2,
            "at most two of the twelve table words may degrade to Normal, got {generated}"
        );
    }

    fn writing_view(kanji: char) -> Option<LessonCardView> {
        crate::test_support::init_real_dictionaries();
        if !crate::test_support::real_dictionaries_ready()
            || !crate::dictionary::kanji::is_kanji_loaded()
            || get_kanji_info(&kanji.to_string()).is_err()
        {
            return None;
        }
        crate::test_support::init_kanji_components_from_cdn();
        if !crate::dictionary::kanji_components::is_kanji_components_loaded() {
            return None;
        }
        let card = Card::Kanji(KanjiCard::new_test(kanji.to_string()));
        Some(
            generation::generate_kanji_writing(
                card,
                &NativeLanguage::Russian,
                &mut StdRng::seed_from_u64(42),
            )
            .unwrap(),
        )
    }

    /// uwuwu #3481 (US-1): the writing step assembles 語 from 言, 五 and
    /// 口 into zones at the place and size of each part; a zone is right
    /// when its strokes are placed, per zone.
    #[test]
    fn kanji_writing_zones_match_the_tiles_and_check_per_zone() {
        let Some(LessonCardView::KanjiWriting(writing)) = writing_view('語') else {
            return;
        };

        let elements: Vec<char> = writing
            .zones()
            .iter()
            .filter_map(ConstructorZone::element)
            .collect();
        assert_eq!(elements, ['言', '五', '口'], "the Stitch layout of 語");
        let frames: Vec<[f32; 4]> = writing.zones().iter().map(ConstructorZone::frame).collect();
        // 言 on the left, 五 top right, 口 bottom right: the left zone ends
        // within a stroke width of the right ones (the strokes of neighbours
        // may touch); 五 sits above 口.
        assert!(
            frames[0][0] + frames[0][2] <= frames[1][0] + 4.0,
            "{frames:?}"
        );
        assert!(
            frames[1][1] + frames[1][3] <= frames[2][1] + 4.0,
            "{frames:?}"
        );
        assert!(
            frames[1][0] >= frames[0][0] + frames[0][2] / 2.0,
            "{frames:?}"
        );
        assert!(writing.tiles().len() <= 8, "the bank stays small");
        for element in elements {
            assert!(
                writing
                    .tiles()
                    .iter()
                    .any(|tile| tile.element == Some(element)),
                "{element} is in the bank"
            );
        }

        let placed = |pick: &[char]| -> Vec<Option<usize>> {
            pick.iter()
                .map(|element| {
                    writing
                        .tiles()
                        .iter()
                        .position(|tile| tile.element == Some(*element))
                })
                .collect()
        };
        assert!(writing.is_correct(&placed(&['言', '五', '口'])));
        assert!(!writing.is_correct(&placed(&['言', '口', '五'])));
        assert_eq!(
            writing.zone_correct(&placed(&['言', '口', '五'])),
            [true, false, false]
        );
        assert_eq!(
            writing.placement_labels(&placed(&['言', '五', '口'])),
            ["言", "五", "口"]
        );
        // A partial placement names the placed tile and `?` for the rest;
        // the bank index is looked up because the bank is shuffled.
        let left = writing
            .tiles()
            .iter()
            .position(|tile| tile.element == Some('言'))
            .unwrap_or_else(|| panic!("言 is in the bank"));
        assert_eq!(writing.placement_labels(&[Some(left)]), ["言", "?", "?"]);
    }

    /// uwuwu #3481 (US-2): fewer than two tiles means no constructor. The
    /// sign itself is the component (長), or it is cut into one tile.
    #[rstest::rstest]
    #[case::atomic('長')]
    #[case::no_entry('人')]
    #[case::no_entry_too('日')]
    #[case::one_tile_or_none('一')]
    fn kanji_writing_drops_kanji_without_two_tiles(#[case] kanji: char) {
        let Some(view) = writing_view(kanji) else {
            return;
        };
        assert!(
            matches!(view, LessonCardView::Normal(_)),
            "{kanji} gets no constructor"
        );
    }

    /// The constructor builds for kanji with two or more tiles, and every
    /// zone's strokes are also a bank tile.
    #[test]
    fn kanji_writing_builds_for_multi_tile_kanji() {
        real_dictionaries_or_skip!();
        crate::test_support::init_kanji_components_from_cdn();
        if !crate::dictionary::kanji_components::is_kanji_components_loaded() {
            return;
        }
        for kanji in "語持時駅題国門州".chars() {
            let Some(LessonCardView::KanjiWriting(writing)) = writing_view(kanji) else {
                panic!("{kanji} gets the constructor");
            };
            assert!(writing.zones().len() >= 2, "{kanji}: zones");
            for zone in writing.zones() {
                assert!(
                    writing
                        .tiles()
                        .iter()
                        .any(|tile| tile.strokes == zone.strokes()),
                    "{kanji}: the strokes of every zone are in the bank"
                );
            }
        }
    }

    /// Across the whole corpus the rule holds: a constructor exactly for
    /// the kanji with two or more tiles, and the count is the designed
    /// distribution (57/33/1775/225/39/5/1).
    #[test]
    fn kanji_writing_follows_the_tile_count_on_the_corpus() {
        real_dictionaries_or_skip!();
        crate::test_support::init_kanji_components_from_cdn();
        if !crate::dictionary::kanji_components::is_kanji_components_loaded() {
            return;
        }
        let mut built = 0;
        let mut multi = 0;
        let mut dist = [0usize; 7];
        for kanji in get_all_kanji() {
            let tiles = kanji_tiles(kanji).len();
            dist[tiles] += 1;
            let Some(view) = writing_view(kanji) else {
                panic!("{kanji}: corpus absent mid-run");
            };
            assert_eq!(
                matches!(view, LessonCardView::KanjiWriting(_)),
                tiles >= 2,
                "{kanji}: {tiles} tiles"
            );
            built += usize::from(tiles >= 2);
            multi += usize::from(tiles >= 2);
        }
        assert_eq!(built, multi, "every multi-tile kanji builds");
        assert_eq!(dist, [57, 33, 1775, 225, 39, 5, 1]);
    }

    /// uwuwu #3481 (review round 1, High): the whole bank is shuffled.
    /// Taking the bank tiles in order — or the QWERTY row after a digit —
    /// must not solve the kanji. Over many seeds the identity placement
    /// (`Some(0), Some(1), Some(2)`) is right only as often as a random
    /// permutation makes it; before the fix it was right for every seed.
    #[test]
    fn kanji_writing_bank_is_shuffled_so_the_zones_are_not_dealt_in_order() {
        if writing_view('語').is_none() {
            return;
        }
        let seeds = 0..400u64;
        let mut solved = 0;
        let mut first_positions = std::collections::HashSet::new();
        let mut runs = 0;
        for seed in seeds {
            let card = Card::Kanji(KanjiCard::new_test("語".to_string()));
            let LessonCardView::KanjiWriting(writing) = generation::generate_kanji_writing(
                card,
                &NativeLanguage::Russian,
                &mut StdRng::seed_from_u64(seed),
            )
            .unwrap() else {
                panic!("語 gets the constructor");
            };
            runs += 1;
            assert!(writing.tiles().len() >= 3, "the bank holds every zone tile");
            for zone in writing.zones() {
                assert!(
                    writing
                        .tiles()
                        .iter()
                        .any(|tile| tile.strokes == zone.strokes()),
                    "seed {seed}: the strokes of every zone are in the bank"
                );
            }
            // The bank index of the tile that solves zone 0.
            let first = writing
                .tiles()
                .iter()
                .position(|tile| tile.strokes == writing.zones()[0].strokes())
                .unwrap_or_else(|| panic!("seed {seed}: zone 0 has its tile"));
            first_positions.insert(first);
            let identity: Vec<Option<usize>> = (0..writing.zones().len()).map(Some).collect();
            solved += usize::from(writing.is_correct(&identity));
        }
        let share = solved as f32 / runs as f32;
        assert!(
            share <= 0.3,
            "the identity placement solved {solved} of {runs} runs (share {share:.3}): the bank deals the zones in order"
        );
        assert!(
            first_positions.len() >= 3,
            "the first zone's tile moves around the bank"
        );
    }

    /// uwuwu #3447 (US-2): the wrong options are orthographic neighbours,
    /// and each carries the components that tell it from the target, so
    /// the answer card can show the difference after a mistake.
    #[test]
    fn kanji_meaning_distractors_are_lookalike_neighbours_with_differing_components() {
        real_dictionaries_or_skip!();
        crate::test_support::init_kanji_components_from_cdn();
        if !crate::dictionary::kanji_components::is_kanji_components_loaded() {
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
