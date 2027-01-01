//! Part of `tests.rs`, extracted without behavior change (uwuwu#3493).

use super::*;

#[test]
pub(super) fn merge_lessons_completed_takes_max() {
    let mut local = KnowledgeSet::new();
    let card1 = local.create_card(create_vocab_card("猫")).unwrap();
    local
        .rate_card(
            *card1.card_id(),
            Rating::Good,
            RateMode::StandardLesson,
            RatingContext::Explicit,
        )
        .unwrap();
    local
        .rate_card(
            *card1.card_id(),
            Rating::Good,
            RateMode::StandardLesson,
            RatingContext::Explicit,
        )
        .unwrap();

    let history_item = &local.lesson_history()[0];
    assert_eq!(history_item.lessons_completed(), 2);

    let mut remote = KnowledgeSet::new();
    let card2 = remote.create_card(create_vocab_card("犬")).unwrap();
    remote
        .rate_card(
            *card2.card_id(),
            Rating::Good,
            RateMode::StandardLesson,
            RatingContext::Explicit,
        )
        .unwrap();
    remote
        .rate_card(
            *card2.card_id(),
            Rating::Good,
            RateMode::StandardLesson,
            RatingContext::Explicit,
        )
        .unwrap();
    remote
        .rate_card(
            *card2.card_id(),
            Rating::Good,
            RateMode::StandardLesson,
            RatingContext::Explicit,
        )
        .unwrap();

    let remote_history_item = &remote.lesson_history()[0];
    assert_eq!(remote_history_item.lessons_completed(), 3);

    local.merge(&remote);

    let merged_history = &local.lesson_history()[0];
    assert_eq!(
        merged_history.lessons_completed(),
        3,
        "lessons_completed должен использовать max для идемпотентности"
    );
}
#[test]
pub(super) fn recalculate_daily_stats_preserves_new_cards_on_create_card() {
    let mut knowledge_set = KnowledgeSet::new();

    let mut studied_ids = Vec::new();
    for i in 0..5 {
        let card = create_vocab_card(&format!("word{i}"));
        let study_card = knowledge_set.create_card(card).unwrap();
        studied_ids.push(*study_card.card_id());
    }

    for id in studied_ids {
        knowledge_set
            .rate_card(
                id,
                Rating::Good,
                RateMode::StandardLesson,
                RatingContext::Explicit,
            )
            .unwrap();
    }

    assert_eq!(knowledge_set.new_cards_studied_today(), 5);

    knowledge_set
        .create_card(create_vocab_card("extra"))
        .unwrap();

    assert_eq!(
        knowledge_set.new_cards_studied_today(),
        5,
        "new_cards_studied_today should be preserved after create_card"
    );

    for i in 0..10 {
        knowledge_set
            .create_card(create_vocab_card(&format!("new{i}")))
            .unwrap();
    }

    let lesson_cards = knowledge_set.cards_to_lesson_with_policy(
        DailyBudget::with_daily_cards(10),
        &JlptContent::new(),
        NativeLanguage::Russian,
        NewCardPolicy::Inject,
        &mut LessonRandomizer::from_seed(42),
    );
    let new_in_lesson = lesson_cards
        .iter()
        .filter(|(id, _)| knowledge_set.get_card(**id).unwrap().memory().is_new())
        .count();
    assert!(
        new_in_lesson <= 5,
        "Expected at most 5 new cards in lesson, got {new_in_lesson}"
    );
}
#[test]
pub(super) fn new_cards_sorted_by_jlpt_level() {
    let mut jlpt_content = JlptContent::new();
    jlpt_content.words_by_level.insert(
        JapaneseLevel::N5,
        ["食べる".to_string()].into_iter().collect(),
    );
    jlpt_content.words_by_level.insert(
        JapaneseLevel::N4,
        ["走る".to_string()].into_iter().collect(),
    );
    jlpt_content.words_by_level.insert(
        JapaneseLevel::N3,
        ["挑戦する".to_string()].into_iter().collect(),
    );

    let mut knowledge_set = KnowledgeSet::new();
    let study_chousen = knowledge_set
        .create_card(create_vocab_card("挑戦する"))
        .unwrap();
    let study_taberu = knowledge_set
        .create_card(create_vocab_card("食べる"))
        .unwrap();
    let study_hashiru = knowledge_set
        .create_card(create_vocab_card("走る"))
        .unwrap();

    let result = knowledge_set.cards_to_lesson_with_policy(
        DailyBudget::with_daily_cards(2),
        &jlpt_content,
        NativeLanguage::Russian,
        NewCardPolicy::Inject,
        &mut LessonRandomizer::from_seed(42),
    );

    assert!(
        result.contains_key(study_taberu.card_id()),
        "食べる (N5) should be selected — highest JLPT priority"
    );
    assert!(
        result.contains_key(study_hashiru.card_id()),
        "走る (N4) should be selected — second highest JLPT priority"
    );
    assert!(
        !result.contains_key(study_chousen.card_id()),
        "挑戦する (N3) should not be selected — daily limit reached"
    );
}
#[test]
pub(super) fn new_cards_jlpt_sort_does_not_affect_other_categories() {
    let mut jlpt_content = JlptContent::new();
    jlpt_content.words_by_level.insert(
        JapaneseLevel::N5,
        ["食べる".to_string()].into_iter().collect(),
    );
    jlpt_content.words_by_level.insert(
        JapaneseLevel::N4,
        ["走る".to_string()].into_iter().collect(),
    );
    jlpt_content
        .kanji_by_level
        .insert(JapaneseLevel::N5, ["日".to_string()].into_iter().collect());

    let mut knowledge_set = KnowledgeSet::new();
    let study_taberu = knowledge_set
        .create_card(create_vocab_card("食べる"))
        .unwrap();
    let study_hashiru = knowledge_set
        .create_card(create_vocab_card("走る"))
        .unwrap();
    let study_nichi = knowledge_set
        .create_card(Card::Kanji(KanjiCard::new_test("日".to_string())))
        .unwrap();

    knowledge_set
        .rate_card(
            *study_taberu.card_id(),
            Rating::Again,
            RateMode::ShortTerm,
            RatingContext::Explicit,
        )
        .unwrap();
    knowledge_set
        .toggle_favorite(*study_nichi.card_id())
        .unwrap();

    let result = knowledge_set.cards_to_lesson_with_policy(
        DailyBudget::with_daily_cards(10),
        &jlpt_content,
        NativeLanguage::Russian,
        NewCardPolicy::Inject,
        &mut LessonRandomizer::from_seed(42),
    );

    assert!(
        result.contains_key(study_taberu.card_id()),
        "食べる (due, high difficulty) should be in lesson"
    );
    assert!(
        result.contains_key(study_hashiru.card_id()),
        "走る (new, N4) should be in lesson"
    );
    assert!(
        result.contains_key(study_nichi.card_id()),
        "日 (favorite) should be in lesson"
    );
}
#[test]
pub(super) fn new_cards_interleaved_by_type_within_jlpt_level() {
    let grammar_rule_id_1 = Ulid::new();
    let grammar_rule_id_2 = Ulid::new();

    let mut jlpt_content = JlptContent::new();
    jlpt_content.words_by_level.insert(
        JapaneseLevel::N5,
        ["w1", "w2", "w3", "w4", "w5", "w6"]
            .into_iter()
            .map(|s| s.to_string())
            .collect(),
    );
    jlpt_content.kanji_by_level.insert(
        JapaneseLevel::N5,
        ["k1", "k2"].into_iter().map(|s| s.to_string()).collect(),
    );
    jlpt_content.grammar_by_level.insert(
        JapaneseLevel::N5,
        [grammar_rule_id_1.to_string(), grammar_rule_id_2.to_string()]
            .into_iter()
            .collect(),
    );

    let mut knowledge_set = KnowledgeSet::new();
    for word in ["w1", "w2", "w3", "w4", "w5", "w6"] {
        knowledge_set.create_card(create_vocab_card(word)).unwrap();
    }
    knowledge_set
        .create_card(Card::Kanji(KanjiCard::new_test("k1".to_string())))
        .unwrap();
    knowledge_set
        .create_card(Card::Kanji(KanjiCard::new_test("k2".to_string())))
        .unwrap();
    knowledge_set
        .create_card(Card::Grammar(GrammarRuleCard::new_test_with_id(
            grammar_rule_id_1,
        )))
        .unwrap();
    knowledge_set
        .create_card(Card::Grammar(GrammarRuleCard::new_test_with_id(
            grammar_rule_id_2,
        )))
        .unwrap();

    let result = knowledge_set.cards_to_lesson_with_policy(
        DailyBudget::with_daily_cards(15),
        &jlpt_content,
        NativeLanguage::Russian,
        NewCardPolicy::Inject,
        &mut LessonRandomizer::from_seed(42),
    );

    let distinct_card_ids: HashSet<Ulid> = result.values().map(|lc| lc.card_id()).collect();
    assert_eq!(
        distinct_card_ids.len(),
        10,
        "Should return all 10 underlying cards (6 vocab + 2 kanji + 2 grammar); \
         expansion may add extra showings but not new card ids"
    );

    let has_kanji = result.values().any(|lc| {
        matches!(
            knowledge_set.get_card(lc.card_id()).unwrap().card(),
            Card::Kanji(_)
        )
    });
    let has_grammar = result.values().any(|lc| {
        matches!(
            knowledge_set.get_card(lc.card_id()).unwrap().card(),
            Card::Grammar(_)
        )
    });

    assert!(
        has_kanji,
        "Should contain at least one kanji — interleaving distributes types"
    );
    assert!(
        has_grammar,
        "Should contain at least one grammar — interleaving distributes types"
    );
}
#[test]
pub(super) fn new_cards_interleave_across_jlpt_levels() {
    let mut jlpt_content = JlptContent::new();
    jlpt_content.words_by_level.insert(
        JapaneseLevel::N5,
        ["n5w1", "n5w2", "n5w3"]
            .into_iter()
            .map(|s| s.to_string())
            .collect(),
    );
    jlpt_content.kanji_by_level.insert(
        JapaneseLevel::N5,
        ["n5k1"].into_iter().map(|s| s.to_string()).collect(),
    );
    jlpt_content.words_by_level.insert(
        JapaneseLevel::N4,
        ["n4w1", "n4w2", "n4w3"]
            .into_iter()
            .map(|s| s.to_string())
            .collect(),
    );
    jlpt_content.kanji_by_level.insert(
        JapaneseLevel::N4,
        ["n4k1"].into_iter().map(|s| s.to_string()).collect(),
    );

    let mut knowledge_set = KnowledgeSet::new();
    for word in ["n5w1", "n5w2", "n5w3"] {
        knowledge_set.create_card(create_vocab_card(word)).unwrap();
    }
    knowledge_set
        .create_card(Card::Kanji(KanjiCard::new_test("n5k1".to_string())))
        .unwrap();
    for word in ["n4w1", "n4w2", "n4w3"] {
        knowledge_set.create_card(create_vocab_card(word)).unwrap();
    }
    knowledge_set
        .create_card(Card::Kanji(KanjiCard::new_test("n4k1".to_string())))
        .unwrap();

    let result = knowledge_set.cards_to_lesson_with_policy(
        DailyBudget::with_daily_cards(4),
        &jlpt_content,
        NativeLanguage::Russian,
        NewCardPolicy::Inject,
        &mut LessonRandomizer::from_seed(42),
    );

    let distinct_card_ids: HashSet<Ulid> = result.values().map(|lc| lc.card_id()).collect();
    assert_eq!(
        distinct_card_ids.len(),
        4,
        "Should select exactly 4 underlying cards (limit=4)"
    );

    let n5_words: HashSet<&str> = ["n5w1", "n5w2", "n5w3"].into_iter().collect();
    let n5_kanji: &str = "n5k1";
    let n4_words: HashSet<&str> = ["n4w1", "n4w2", "n4w3"].into_iter().collect();
    let n4_kanji: &str = "n4k1";

    for lc in result.values() {
        let card = knowledge_set.get_card(lc.card_id()).unwrap().card();
        match card {
            Card::Vocabulary(v) => {
                let word = v.word().text();
                assert!(n5_words.contains(word), "{word} should be N5");
                assert!(!n4_words.contains(word), "{word} should not be N4");
            },
            Card::Kanji(k) => {
                let kanji = k.kanji().text();
                assert_eq!(kanji, n5_kanji, "Only N5 kanji should be selected");
                assert_ne!(kanji, n4_kanji, "N4 kanji should not be selected");
            },
            Card::Grammar(_) => panic!("No grammar cards in this test"),
            Card::Phrase(_) => panic!("No phrase cards in this test"),
            Card::Counter(_) => panic!("No counter cards in this test"),
            Card::Example(_) => panic!("No example cards in this test"),
        }
    }

    let has_n5_kanji = result
        .keys()
        .any(|id| matches!(knowledge_set.get_card(*id).unwrap().card(), Card::Kanji(_)));
    assert!(
        has_n5_kanji,
        "N5 group should include at least one kanji via interleaving"
    );
}
#[test]
pub(super) fn new_cards_interleave_preserves_jlpt_priority() {
    let mut jlpt_content = JlptContent::new();
    jlpt_content.words_by_level.insert(
        JapaneseLevel::N5,
        ["n5w1"].into_iter().map(|s| s.to_string()).collect(),
    );
    jlpt_content.words_by_level.insert(
        JapaneseLevel::N4,
        ["n4w1", "n4w2", "n4w3", "n4w4", "n4w5"]
            .into_iter()
            .map(|s| s.to_string())
            .collect(),
    );

    let mut knowledge_set = KnowledgeSet::new();
    let study_n5 = knowledge_set
        .create_card(create_vocab_card("n5w1"))
        .unwrap();
    for word in ["n4w1", "n4w2", "n4w3", "n4w4", "n4w5"] {
        knowledge_set.create_card(create_vocab_card(word)).unwrap();
    }

    let result = knowledge_set.cards_to_lesson_with_policy(
        DailyBudget::with_daily_cards(3),
        &jlpt_content,
        NativeLanguage::Russian,
        NewCardPolicy::Inject,
        &mut LessonRandomizer::from_seed(42),
    );

    assert!(
        result.contains_key(study_n5.card_id()),
        "N5 card (n5w1) should be selected — highest JLPT priority"
    );

    let n4_count = result
        .keys()
        .filter(|id| {
            let card = knowledge_set.get_card(**id).unwrap().card();
            matches!(card, Card::Vocabulary(v) if v.word().text().starts_with("n4"))
        })
        .count();

    assert_eq!(
        n4_count, 2,
        "Should contain exactly 2 N4 cards (limit=3 minus 1 N5)"
    );
}
#[test]
pub(super) fn phrase_new_cards_limited() {
    ensure_test_phrase_index();

    // Four known anchor words (each a unique token of one fixture phrase) and
    // the four matching NEW phrase cards. Known anchors enter the core without
    // consuming the daily new-card allowance, so every phrase competes only for
    // the shared new-phrase budget.
    //
    // The known vocabulary pool built from the knowledge_set is exactly
    // {hello, bye, morning, thanks} — it does NOT contain "test", which is the
    // shared first token of every fixture phrase. Therefore `phrase_tail_eligible`
    // rejects all of them (every phrase leans on the unknown "test" token), the
    // tail stays empty, and only the interleaved fallback-to-known path yields
    // a phrase — one of them, capped by the budget. That is why the phrase
    // lands in the core and `tail_phrases == 0` here.
    let mut knowledge_set = KnowledgeSet::new();
    for word in ["hello", "bye", "morning", "thanks"] {
        let study = knowledge_set.create_card(create_vocab_card(word)).unwrap();
        knowledge_set.mark_card_as_known(*study.card_id()).unwrap();
    }
    for phrase_id in [
        phrase_id_hello(),
        phrase_id_bye(),
        phrase_id_morning(),
        phrase_id_thanks(),
    ] {
        knowledge_set
            .create_card(Card::Phrase(PhraseCard::new_test_with_id(phrase_id)))
            .unwrap();
    }

    // DailyBudget::with_daily_cards(1) -> per-lesson phrase cap = 1 * 1.
    // Four phrases are available, so the cap must be the binding constraint.
    let result = knowledge_set.cards_to_lesson_with_policy(
        DailyBudget::with_daily_cards(1),
        &JlptContent::new(),
        NativeLanguage::Russian,
        NewCardPolicy::Inject,
        &mut LessonRandomizer::from_seed(42),
    );

    let (core_phrases, tail_phrases) = count_phrases(&result);
    let total_phrases = core_phrases + tail_phrases;

    assert_eq!(
        total_phrases, 1,
        "New phrase cards must be capped at new_phrases_per_lesson (1 × 1), got {total_phrases}"
    );
    assert_eq!(
        core_phrases, 1,
        "The budget-bound phrase lands in the interleaved core section, got {core_phrases}"
    );
}
#[test]
pub(super) fn phrase_new_cards_zero_when_limit_below_ratio() {
    let mut knowledge_set = KnowledgeSet::new();
    for _ in 0..20 {
        let phrase_id = Ulid::new();
        knowledge_set
            .create_card(Card::Phrase(PhraseCard::new_test_with_id(phrase_id)))
            .unwrap();
    }
    for i in 0..5 {
        knowledge_set
            .create_card(create_vocab_card(&format!("vocab{i}")))
            .unwrap();
    }

    // DailyBudget::with_daily_cards(0) → new_phrases_per_lesson = 0
    let result = knowledge_set.cards_to_lesson_with_policy(
        DailyBudget::with_daily_cards(0),
        &JlptContent::new(),
        NativeLanguage::Russian,
        NewCardPolicy::Inject,
        &mut LessonRandomizer::from_seed(42),
    );

    let phrase_count = result
        .keys()
        .filter(|id| {
            matches!(
                knowledge_set.get_card(**id).unwrap().card(),
                Card::Phrase(_)
            )
        })
        .count();

    assert_eq!(
        phrase_count, 0,
        "Phrase cards should be 0 when new_phrases_per_lesson is 0, got {phrase_count}"
    );
}
#[test]
pub(super) fn limited_types_still_respect_daily_limit() {
    let mut knowledge_set = KnowledgeSet::new();
    for i in 0..10 {
        knowledge_set
            .create_card(create_vocab_card(&format!("vocab{i}")))
            .unwrap();
    }
    for i in 0..10 {
        knowledge_set
            .create_card(Card::Kanji(KanjiCard::new_test(format!("kanji{i}"))))
            .unwrap();
    }

    let result = knowledge_set.cards_to_lesson_with_policy(
        DailyBudget::with_daily_cards(5),
        &JlptContent::new(),
        NativeLanguage::Russian,
        NewCardPolicy::Inject,
        &mut LessonRandomizer::from_seed(42),
    );

    // daily_new_limit bounds the count of distinct NEW cards introduced per
    // day. Each card shows at most once per lesson (the multi-show
    // expansion is gone), so the limit is checked against distinct
    // card_ids, which here equals the raw slot count of new cards.
    let distinct_new_count: usize = result
        .values()
        .map(|lc| lc.card_id())
        .collect::<HashSet<_>>()
        .len();

    assert!(
        distinct_new_count <= 5,
        "Distinct new cards should respect daily limit of 5, got {distinct_new_count}"
    );
}
#[test]
pub(super) fn high_difficulty_cards_respect_max_lesson_size() {
    let mut knowledge_set = KnowledgeSet::new();

    // 100 карточек — все high-difficulty и due (rated Again + ShortTerm)
    for i in 0..100 {
        let study_card = knowledge_set
            .create_card(create_vocab_card(&format!("hard{i}")))
            .unwrap();
        knowledge_set
            .rate_card(
                *study_card.card_id(),
                Rating::Again,
                RateMode::ShortTerm,
                RatingContext::Explicit,
            )
            .unwrap();
    }

    let result = knowledge_set.cards_to_lesson_with_policy(
        DailyBudget::with_daily_cards(10),
        &JlptContent::new(),
        NativeLanguage::Russian,
        NewCardPolicy::Inject,
        &mut LessonRandomizer::from_seed(42),
    );

    // Every card shows at most once per lesson, so the lesson cap holds
    // both for distinct cards and for raw slots.
    let distinct_cards: std::collections::HashSet<Ulid> =
        result.values().map(|lc| lc.card_id()).collect();

    assert!(
        distinct_cards.len() <= MAX_LESSON_SIZE,
        "Distinct cards should be capped at MAX_LESSON_SIZE, got {}",
        distinct_cards.len()
    );
    assert!(
        result.len() <= MAX_LESSON_SIZE,
        "Lesson slot count must stay within MAX_LESSON_SIZE, got {}",
        result.len()
    );
}
#[test]
pub(super) fn phrases_added_after_core_cards_learning() {
    let mut knowledge_set = KnowledgeSet::new();

    for i in 0..20 {
        let study_card = knowledge_set
            .create_card(create_vocab_card(&format!("core{i}")))
            .unwrap();
        knowledge_set
            .rate_card(
                *study_card.card_id(),
                Rating::Again,
                RateMode::ShortTerm,
                RatingContext::Explicit,
            )
            .unwrap();
    }

    for _ in 0..10 {
        let phrase_id = Ulid::new();
        let study_card = knowledge_set
            .create_card(Card::Phrase(PhraseCard::new_test_with_id(phrase_id)))
            .unwrap();
        knowledge_set
            .rate_card(
                *study_card.card_id(),
                Rating::Again,
                RateMode::ShortTerm,
                RatingContext::Explicit,
            )
            .unwrap();
    }

    let result = knowledge_set.cards_to_lesson_with_policy(
        DailyBudget::with_daily_cards(5),
        &JlptContent::new(),
        NativeLanguage::Russian,
        NewCardPolicy::Inject,
        &mut LessonRandomizer::from_seed(42),
    );

    // Multi-show expansion adds extra SLOTS for the same card; counting
    // distinct card ids (resolved through the study deck, not slot keys)
    // keeps the assertion about unique cards, not repeated showings.
    let mut distinct_core_ids: std::collections::HashSet<Ulid> = std::collections::HashSet::new();
    for lesson_card in result.values() {
        let study_card = knowledge_set
            .get_card(lesson_card.card_id())
            .expect("lesson card id must resolve to a study card");
        if !matches!(study_card.card(), Card::Phrase(_)) {
            distinct_core_ids.insert(lesson_card.card_id());
        }
    }

    assert!(
        distinct_core_ids.len() >= 15,
        "Core cards should reach at least MIN_LESSON_SIZE, got {}",
        distinct_core_ids.len()
    );
}
#[test]
pub(super) fn phrases_added_after_core_cards_review() {
    let mut knowledge_set = KnowledgeSet::new();

    for i in 0..20 {
        let study_card = knowledge_set
            .create_card(create_vocab_card(&format!("core{i}")))
            .unwrap();
        knowledge_set
            .mark_card_as_known(*study_card.card_id())
            .unwrap();
    }

    for _ in 0..10 {
        let phrase_id = Ulid::new();
        let study_card = knowledge_set
            .create_card(Card::Phrase(PhraseCard::new_test_with_id(phrase_id)))
            .unwrap();
        knowledge_set
            .mark_card_as_known(*study_card.card_id())
            .unwrap();
    }

    let result = knowledge_set.cards_to_lesson_with_policy(
        DailyBudget::with_daily_cards(5),
        &JlptContent::new(),
        NativeLanguage::Russian,
        NewCardPolicy::Inject,
        &mut LessonRandomizer::from_seed(42),
    );

    let core_count = result
        .keys()
        .filter(|id| {
            !matches!(
                knowledge_set.get_card(**id).unwrap().card(),
                Card::Phrase(_)
            )
        })
        .count();

    assert!(
        core_count >= 15,
        "Core cards should reach at least MIN_LESSON_SIZE, got {core_count}"
    );
}
#[test]
pub(super) fn onboarding_scoring_does_not_consume_daily_limit() {
    let mut knowledge_set = KnowledgeSet::new();
    let mut all_ids = Vec::new();

    for i in 0..20 {
        let card = create_vocab_card(&format!("word{i}"));
        let study_card = knowledge_set.create_card(card).unwrap();
        all_ids.push(*study_card.card_id());
    }

    for id in &all_ids[..13] {
        knowledge_set
            .rate_card(
                *id,
                Rating::Easy,
                RateMode::OnboardingScoring,
                RatingContext::Explicit,
            )
            .unwrap();
    }

    assert_eq!(
        knowledge_set.new_cards_studied_today(),
        0,
        "OnboardingScoring should not increment new_cards_studied_today"
    );

    let result = knowledge_set.cards_to_lesson_with_policy(
        DailyBudget::with_daily_cards(15),
        &JlptContent::new(),
        NativeLanguage::Russian,
        NewCardPolicy::Inject,
        &mut LessonRandomizer::from_seed(42),
    );

    let new_in_lesson = result
        .iter()
        .filter(|(id, _)| knowledge_set.get_card(**id).unwrap().memory().is_new())
        .count();

    assert_eq!(
        new_in_lesson, 7,
        "All 7 remaining new cards should be in lesson (not limited by onboarding), got {new_in_lesson}"
    );
}
// --- Bulk-import mode (begin_bulk_import / end_bulk_import) ---

#[test]
pub(super) fn bulk_import_creates_same_daily_stats_as_one_by_one_creation() {
    // Arrange
    let mut one_by_one = KnowledgeSet::new();
    let mut bulk = KnowledgeSet::new();
    let words: Vec<Card> = (0..30)
        .map(|i| create_vocab_card(&format!("word_{i}")))
        .collect();
    for card in &words {
        one_by_one.create_card(card.clone()).unwrap();
    }

    // Act
    bulk.begin_bulk_import();
    for card in &words {
        bulk.create_card(card.clone()).unwrap();
    }
    bulk.end_bulk_import();

    // Assert — deferred recalculation must land on exactly the history
    // item the per-card recalcs would have produced.
    assert_eq!(bulk.study_cards().len(), one_by_one.study_cards().len());
    assert_eq!(
        bulk.lesson_history().len(),
        one_by_one.lesson_history().len()
    );
    let (individual, batched) = (&one_by_one.lesson_history()[0], &bulk.lesson_history()[0]);
    assert_eq!(batched.total_words(), individual.total_words());
    assert_eq!(batched.new_words(), individual.new_words());
    assert_eq!(batched.known_words(), individual.known_words());
    assert_eq!(batched.in_progress_words(), individual.in_progress_words());
    assert_eq!(
        batched.high_difficulty_words(),
        individual.high_difficulty_words()
    );
    assert_eq!(batched.avg_stability(), individual.avg_stability());
    assert_eq!(batched.avg_difficulty(), individual.avg_difficulty());
}
#[test]
pub(super) fn bulk_import_after_same_day_reviews_preserves_counters_and_ratings() {
    // Arrange — both sets start with one already-reviewed card, so the
    // today-item carries preserved counters and recomputed ratings before
    // the batch runs (the realistic shape: an import into an active day).
    let set_with_reviewed_base_card = || {
        let mut knowledge_set = KnowledgeSet::new();
        let base = knowledge_set
            .create_card(create_vocab_card("base"))
            .unwrap();
        knowledge_set
            .rate_card(
                *base.card_id(),
                Rating::Good,
                RateMode::StandardLesson,
                RatingContext::Explicit,
            )
            .unwrap();
        knowledge_set
    };
    let mut one_by_one = set_with_reviewed_base_card();
    let mut bulk = set_with_reviewed_base_card();
    let words: Vec<Card> = (0..10)
        .map(|i| create_vocab_card(&format!("extra_{i}")))
        .collect();
    for card in &words {
        one_by_one.create_card(card.clone()).unwrap();
    }

    // Act
    bulk.begin_bulk_import();
    for card in &words {
        bulk.create_card(card.clone()).unwrap();
    }
    bulk.end_bulk_import();

    // Assert — preserved day counters and rating aggregates must match
    // the per-card path exactly.
    let (individual, batched) = (&one_by_one.lesson_history()[0], &bulk.lesson_history()[0]);
    assert_eq!(
        batched.new_cards_studied_today(),
        individual.new_cards_studied_today()
    );
    assert_eq!(
        batched.phrase_cards_studied_today(),
        individual.phrase_cards_studied_today()
    );
    assert_eq!(batched.positive_ratings(), individual.positive_ratings());
    assert_eq!(batched.negative_ratings(), individual.negative_ratings());
    assert_eq!(batched.total_ratings(), individual.total_ratings());
    assert_eq!(batched.total_words(), individual.total_words());
}
// --- Отметка «знаю» [marked_known_at]: ветвление домена mark_as_known ---
#[test]
pub(super) fn mark_card_as_known_seeds_counter_bindings_too() {
    crate::dictionary::counters::tests::init_test_counters();
    let mut ks = KnowledgeSet::new();
    let mut counter = crate::domain::CounterCard::new(crate::dictionary::counters::tests::TEST_HON);
    counter.ensure_registry_bindings();
    let sc = ks.create_card(Card::Counter(counter)).unwrap();
    let card_id = *sc.card_id();

    ks.mark_card_as_known(card_id).unwrap();

    match ks.get_card(card_id).unwrap().card() {
        Card::Counter(counter) => {
            for binding in counter.bindings() {
                assert!(
                    !binding.memory().is_new(),
                    "knowing the suffix must seed every binding (binding {})",
                    binding.number()
                );
                assert!(binding.memory().is_known_card());
            }
        },
        other => panic!("expected counter, got {other:?}"),
    }
}
#[test]
pub(super) fn knowledge_set_merge_combines_insights_via_max() {
    // Arrange: у левого провал, у правого успех в том же бакете
    let mut left = KnowledgeSet::new();
    let left_card = *left.create_card(create_vocab_card("猫")).unwrap().card_id();
    left.rate_card(
        left_card,
        Rating::Again,
        RateMode::StandardLesson,
        RatingContext::Explicit,
    )
    .unwrap();

    let mut right = KnowledgeSet::new();
    let right_card = *right
        .create_card(create_vocab_card("犬"))
        .unwrap()
        .card_id();
    right
        .rate_card(
            right_card,
            Rating::Good,
            RateMode::StandardLesson,
            RatingContext::Explicit,
        )
        .unwrap();

    // Act
    left.merge(&right);

    // Assert: попытки max(1,1)=1, верные max(0,1)=1
    let total_attempts: u32 = left
        .insights()
        .hour_buckets()
        .iter()
        .map(|(attempts, _)| attempts)
        .sum();
    let total_correct: u32 = left
        .insights()
        .hour_buckets()
        .iter()
        .map(|(_, correct)| correct)
        .sum();
    assert_eq!(total_attempts, 1);
    assert_eq!(total_correct, 1);
}
// --- ВРЕМЕННЫЙ шаблон сериализации для e2e seed (#749) — удалить после использования ---

#[test]
pub(super) fn print_knowledge_set_template() {
    // Arrange: два слова (одно проблемное) + сегодняшний айтем истории.
    let mut set = KnowledgeSet::new();
    for (i, word) in ["結局", "つまり"].iter().enumerate() {
        let card = Card::Vocabulary(VocabularyCard::new_with_pos(
            Question::new(word.to_string()).unwrap(),
            None,
            Some(Question::new(format!("{word} gloss")).unwrap()),
        ));
        let study_card = set.create_card(card).unwrap();
        let id = *study_card.card_id();
        set.rate_card(
            id,
            Rating::Good,
            RateMode::StandardLesson,
            RatingContext::Explicit,
        )
        .unwrap();
        if i == 0 {
            set.rate_card(
                id,
                Rating::Again,
                RateMode::StandardLesson,
                RatingContext::Explicit,
            )
            .unwrap();
        }
    }
    let mut item = DailyHistoryItem::new();
    item.update(
        DailyStatsUpdate {
            avg_stability: 12.0,
            avg_difficulty: 4.0,
            total_words: 2,
            known_words: 0,
            new_words: 0,
            in_progress_words: 2,
            high_difficulty_words: 0,
            positive_ratings: 9,
            negative_ratings: 2,
            total_ratings: 11,
            new_cards_studied_today: 0,
            phrase_cards_studied_today: 0,
        },
        Rating::Good,
    );

    // Act
    let json = serde_json::to_string_pretty(&set).unwrap();
    let item_json = serde_json::to_string_pretty(&item).unwrap();
    let insights = &set.insights;

    // Assert: печатаем канонический шаблон для seed-скрипта.
    println!("KNOWLEDGE_SET_BEGIN\n{json}\nKNOWLEDGE_SET_END");
    println!("HISTORY_ITEM_BEGIN\n{item_json}\nHISTORY_ITEM_END");
    println!(
        "INSIGHTS_BEGIN\n{}{}\nINSIGHTS_END",
        serde_json::to_string(&insights.hour_buckets()).unwrap(),
        serde_json::to_string(&insights.delay_buckets()).unwrap(),
    );
}
#[test]
pub(super) fn cleanup_merges_reps_and_newest_state_from_different_losers_into_canonical() {
    // Arrange: a historical deck with all four forms, each carrying its own
    // review history. The canonical surface must win regardless of its id.
    let canonical_id = ulid::Ulid::from_bytes([9; 16]);
    let mut set = KnowledgeSet::new();
    // The canonical card is the weakest participant. The highest reps and
    // the newest FSRS state live on DIFFERENT losers, so a one-sided memory
    // transfer cannot satisfy both assertions.
    for (index, (word, reps, stability)) in [
        ("食べる", 1_u32, 2.0),
        ("たべました", 2, 3.0),
        ("食べました", 4, 4.0),
        ("たべる", 3, 5.0),
    ]
    .into_iter()
    .enumerate()
    {
        let id = if word == "食べる" {
            canonical_id
        } else {
            ulid::Ulid::from_bytes([index as u8 + 1; 16])
        };
        let mut study = StudyCard::new(create_vocab_card(word));
        for _ in 0..reps {
            let state = MemoryState::new(
                crate::domain::memory::Stability::new(stability).unwrap(),
                crate::domain::memory::Difficulty::new(2.0).unwrap(),
                chrono::Utc::now(),
            );
            study.apply_review(state, crate::domain::Rating::Good);
        }
        set.study_cards.insert(id, study);
    }

    // Act
    let report = set.cleanup_word_identity();

    // Assert: one canonical card remains, with the merged review history of
    // all four participants and tombstones for the three losers.
    assert_eq!(report.groups_merged, 1);
    assert_eq!(report.kept, vec![(canonical_id, "食べる".to_string())]);
    assert_eq!(report.removed.len(), 3);
    assert_eq!(set.study_cards().len(), 1);
    let winner = set.get_card(canonical_id).unwrap();
    assert_eq!(winner.memory().reps(), 4);
    assert_eq!(winner.memory().good_review_count(), 4);
    assert_eq!(winner.memory().stability().unwrap().value(), 5.0);
    assert_eq!(set.deleted_cards().len(), 3);
}
#[test]
pub(super) fn merge_is_symmetric_for_alias_collisions() {
    fn device(with_review: bool) -> (KnowledgeSet, ulid::Ulid, ulid::Ulid) {
        let mut set = KnowledgeSet::new();
        let canonical_id = ulid::Ulid::new();
        let variant_id = ulid::Ulid::new();
        set.study_cards
            .insert(canonical_id, StudyCard::new(create_vocab_card("祭")));
        let mut variant = StudyCard::new(create_vocab_card("祭り"));
        if with_review {
            variant.apply_review(create_known_memory_state(), crate::domain::Rating::Good);
        }
        set.study_cards.insert(variant_id, variant);
        (set, canonical_id, variant_id)
    }

    for forward in [true, false] {
        let (a_left, left_canonical, left_variant) = device(true);
        let (a_right, right_canonical, right_variant) = device(false);
        let (mut left, right) = if forward {
            (a_left, a_right)
        } else {
            (a_right, a_left)
        };

        // Act
        left.merge(&right);

        // Assert: device order does not choose the winner.
        assert_eq!(left.study_cards().len(), 1);
        let expected_winner = left_canonical.min(right_canonical);
        let expected_loser = left_canonical.max(right_canonical);
        assert!(left.study_cards().contains_key(&expected_winner));
        assert!(left.deleted_cards().contains(&expected_loser));
        assert!(left.deleted_cards().contains(&left_variant));
        assert!(left.deleted_cards().contains(&right_variant));
        assert_eq!(
            left.study_cards().values().next().unwrap().memory().reps(),
            1
        );
    }
}
#[test]
pub(super) fn merge_preserves_reviews_made_on_a_tombstoned_loser() {
    fn devices() -> (KnowledgeSet, KnowledgeSet, ulid::Ulid) {
        let mut a = KnowledgeSet::new();
        let canonical_id = ulid::Ulid::new();
        let loser_id = ulid::Ulid::new();
        a.study_cards
            .insert(canonical_id, StudyCard::new(create_vocab_card("祭")));
        a.study_cards
            .insert(loser_id, StudyCard::new(create_vocab_card("祭り")));
        let report = a.cleanup_word_identity();
        assert_eq!(report.groups_merged, 1);

        let mut b = KnowledgeSet::new();
        b.study_cards
            .insert(canonical_id, StudyCard::new(create_vocab_card("祭")));
        let mut reviewed = StudyCard::new(create_vocab_card("祭り"));
        for _ in 0..3 {
            reviewed.apply_review(create_known_memory_state(), crate::domain::Rating::Good);
        }
        b.study_cards.insert(loser_id, reviewed);
        (a, b, loser_id)
    }

    // Both merge directions must carry the three reviews into the winner.
    for forward in [true, false] {
        let (a, b, loser_id) = devices();
        let (mut left, right) = if forward { (a, b) } else { (b, a) };
        left.merge(&right);
        assert_eq!(left.study_cards().len(), 1);
        assert_eq!(
            left.study_cards().values().next().unwrap().memory().reps(),
            3
        );
        assert!(left.deleted_cards().contains(&loser_id));
    }
}
#[test]
pub(super) fn merge_does_not_mistake_a_deleted_word_for_a_deleted_example() {
    // Arrange: the user deleted the vocabulary word たべる, while the other
    // device has two reviewed examples of the same word with different ids.
    let mut local = KnowledgeSet::new();
    let word = local.create_card(create_vocab_card("たべる")).unwrap();
    local.delete_card(*word.card_id()).unwrap();

    let mut remote = KnowledgeSet::new();
    let mut loser = StudyCard::new(Card::Example(ExampleCard::new("たべる", 7)));
    for _ in 0..3 {
        loser.apply_review(create_known_memory_state(), crate::domain::Rating::Good);
    }
    let winner = StudyCard::new(Card::Example(ExampleCard::new("食べる", 7)));
    let winner_id = *winner.card_id();
    remote.study_cards.insert(winner_id, winner);
    remote.study_cards.insert(ulid::Ulid::new(), loser);

    // Act
    local.merge(&remote);

    // Assert: the example loser's memory is not mistaken for a deleted word.
    assert!(
        local
            .study_cards()
            .values()
            .any(|sc| sc.memory().reps() >= 3)
    );
}
#[test]
pub(super) fn merge_never_moves_reviews_into_a_card_tombstoned_by_the_same_sync() {
    // Arrange: X has one live alias (doomed by Y's tombstone) and a tombstone
    // for the reviewed loser. Y sends that loser with three reviews plus a
    // replacement alias that survives the sync.
    let doomed = ulid::Ulid::nil();
    let loser_id = ulid::Ulid::new();
    let survivor = ulid::Ulid::new();
    let mut local = KnowledgeSet::new();
    local
        .study_cards
        .insert(doomed, StudyCard::new(create_vocab_card("たべる")));
    local.deleted_cards.insert(loser_id);

    let mut remote = KnowledgeSet::new();
    let mut reviewed = StudyCard::new(create_vocab_card("たべました"));
    for _ in 0..3 {
        reviewed.apply_review(create_known_memory_state(), crate::domain::Rating::Good);
    }
    remote.study_cards.insert(loser_id, reviewed);
    remote
        .study_cards
        .insert(survivor, StudyCard::new(create_vocab_card("食べました")));
    remote.deleted_cards.insert(doomed);

    // Act
    local.merge(&remote);

    // Assert: the reviews land on the card that survives the sync.
    assert!(!local.study_cards().contains_key(&doomed));
    assert_eq!(local.get_card(survivor).unwrap().memory().reps(), 3);
    assert_eq!(local.study_cards().len(), 1);
}
