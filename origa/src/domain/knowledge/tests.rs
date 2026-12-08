use super::lesson_builder::MAX_LESSON_SIZE;
use super::*;
use crate::corpus::real_dictionaries_or_skip;
use crate::domain::DailyBudget;
use crate::domain::JapaneseLevel;
use crate::domain::JlptContent;
use crate::domain::NativeLanguage;
use crate::domain::memory::{KNOWN_CARD_STABILITY_THRESHOLD, MemoryState};
use crate::domain::value_objects::Question;

fn create_vocab_card(word: &str) -> Card {
    Card::Vocabulary(VocabularyCard::new(
        Question::new(word.to_string()).unwrap(),
    ))
}

fn create_known_memory_state() -> MemoryState {
    MemoryState::new(
        crate::domain::memory::Stability::new(KNOWN_CARD_STABILITY_THRESHOLD + 1.0).unwrap(),
        crate::domain::memory::Difficulty::new(2.0).unwrap(),
        chrono::Utc::now(),
    )
}

// --- Phrase index fixture ---
//
// The phrase index is a process-wide `OnceLock`: only one index can live in a
// test binary. This loads the same 8-phrase fixture used by `lesson_builder`,
// `journeys/phrase` and `seed_ready_phrases`, so the data is identical no matter
// which module wins the initialization race. Tests that assert on phrase
// selection MUST call this so their assertions exercise the real selection path
// rather than silently matching zero phrases (the failure mode flagged in C1).

static PHRASE_INDEX_INIT: std::sync::Once = std::sync::Once::new();

fn ensure_test_phrase_index() {
    PHRASE_INDEX_INIT.call_once(|| {
        if crate::dictionary::phrase::is_phrases_loaded() {
            return;
        }
        let index_json = r#"{"v":1,"h":"test","total":8,"phrases":[
            {"i":"01KPJ5S3N1DRFFD236Z4EZ03HJ","t":["test","hello"],"c":0},
            {"i":"01KPJ5S3N1DRFFD236Z4EZ03HK","t":["test","bye"],"c":0,"g":["01KJ9AVWBGC2BT0DMFPDYYFEWB"]},
            {"i":"01KPJ5S3N1DRFFD236Z4EZ03HN","t":["test","morning"],"c":0,"g":["01KJ9AVWBGC2BT0DMFPDYYFEWB","01G00000000000000024000000"]},
            {"i":"01KPJ5S3N1DRFFD236Z4EZ03HM","t":["test","thanks"],"c":0},
            {"i":"01KPJ5S3N1DRFFD236Z4EZ03HP","t":["test","は"],"c":0},
            {"i":"01KPJ5S3N1DRFFD236Z4EZ03HQ","t":["hello","extra1"],"c":0},
            {"i":"01KPJ5S3N1DRFFD236Z4EZ03HR","t":["hello","extra2"],"c":0},
            {"i":"01KPJ5S3N1DRFFD236Z4EZ03HS","t":["alpha","beta"],"c":0}
        ]}"#;
        crate::dictionary::phrase::init_phrase_index(index_json)
            .expect("Failed to init test phrase index");
    });
}

fn phrase_id_hello() -> Ulid {
    Ulid::from_string("01KPJ5S3N1DRFFD236Z4EZ03HJ").expect("valid ULID")
}

fn phrase_id_bye() -> Ulid {
    Ulid::from_string("01KPJ5S3N1DRFFD236Z4EZ03HK").expect("valid ULID")
}

fn phrase_id_morning() -> Ulid {
    Ulid::from_string("01KPJ5S3N1DRFFD236Z4EZ03HN").expect("valid ULID")
}

fn phrase_id_thanks() -> Ulid {
    Ulid::from_string("01KPJ5S3N1DRFFD236Z4EZ03HM").expect("valid ULID")
}

/// Counts phrase study cards present in a lesson, split by core (interleaved)
/// vs tail. Core phrases sit at indices `< core_count`; tail phrases follow.
fn count_phrases(result: &LessonData) -> (usize, usize) {
    let mut core_phrases = 0usize;
    let mut tail_phrases = 0usize;
    for (index, (_, lc)) in result.cards.iter().enumerate() {
        if matches!(lc.card(), Card::Phrase(_)) {
            if index < result.core_count {
                core_phrases += 1;
            } else {
                tail_phrases += 1;
            }
        }
    }
    (core_phrases, tail_phrases)
}

#[test]
fn cards_to_lesson_includes_favorite_cards() {
    let mut knowledge_set = KnowledgeSet::new();
    let card = create_vocab_card("猫");
    let study_card = knowledge_set.create_card(card).unwrap();
    let card_id = *study_card.card_id();

    knowledge_set.toggle_favorite(card_id).unwrap();

    let result = knowledge_set.cards_to_lesson_with_policy(
        DailyBudget::with_daily_cards(10),
        &JlptContent::new(),
        JapaneseLevel::N5,
        NativeLanguage::Russian,
        NewCardPolicy::Inject,
        &mut LessonRandomizer::from_seed(42),
    );
    assert!(result.contains_key(&card_id));
}

#[test]
fn cards_to_lesson_includes_high_difficulty_cards() {
    let mut knowledge_set = KnowledgeSet::new();

    let card1 = create_vocab_card("猫");
    let card2 = create_vocab_card("犬");

    let study1 = knowledge_set.create_card(card1).unwrap();
    let study2 = knowledge_set.create_card(card2).unwrap();

    knowledge_set
        .rate_card(
            *study1.card_id(),
            Rating::Again,
            RateMode::ShortTerm,
            RatingContext::Explicit,
        )
        .unwrap();

    knowledge_set
        .rate_card(
            *study2.card_id(),
            Rating::Easy,
            RateMode::StandardLesson,
            RatingContext::Explicit,
        )
        .unwrap();

    let result = knowledge_set.cards_to_lesson_with_policy(
        DailyBudget::with_daily_cards(10),
        &JlptContent::new(),
        JapaneseLevel::N5,
        NativeLanguage::Russian,
        NewCardPolicy::Inject,
        &mut LessonRandomizer::from_seed(42),
    );

    assert!(result.contains_key(study1.card_id()));
}

#[test]
fn handle_favorite_rating_easy_increases_streak() {
    let mut knowledge_set = KnowledgeSet::new();
    let card = create_vocab_card("猫");
    let mut study_card = knowledge_set.create_card(card).unwrap();

    let memory = create_known_memory_state();
    study_card.apply_review(memory, Rating::Good);
    study_card.toggle_favorite();

    assert_eq!(study_card.favorite_easy_streak(), 0);
    study_card.handle_favorite_rating(Rating::Easy);
    assert_eq!(study_card.favorite_easy_streak(), 1);
}

#[test]
fn handle_favorite_rating_good_does_not_change_streak() {
    let mut knowledge_set = KnowledgeSet::new();
    let card = create_vocab_card("猫");
    let mut study_card = knowledge_set.create_card(card).unwrap();

    let memory = create_known_memory_state();
    study_card.apply_review(memory, Rating::Good);
    study_card.toggle_favorite();

    study_card.handle_favorite_rating(Rating::Easy);
    assert_eq!(study_card.favorite_easy_streak(), 1);

    study_card.handle_favorite_rating(Rating::Good);
    assert_eq!(study_card.favorite_easy_streak(), 1);
}

#[test]
fn handle_favorite_rating_hard_resets_streak() {
    let mut knowledge_set = KnowledgeSet::new();
    let card = create_vocab_card("猫");
    let mut study_card = knowledge_set.create_card(card).unwrap();

    let memory = create_known_memory_state();
    study_card.apply_review(memory, Rating::Good);
    study_card.toggle_favorite();

    study_card.handle_favorite_rating(Rating::Easy);
    assert_eq!(study_card.favorite_easy_streak(), 1);

    study_card.handle_favorite_rating(Rating::Hard);
    assert_eq!(study_card.favorite_easy_streak(), 0);
}

#[test]
fn handle_favorite_rating_again_resets_streak() {
    let mut knowledge_set = KnowledgeSet::new();
    let card = create_vocab_card("猫");
    let mut study_card = knowledge_set.create_card(card).unwrap();

    let memory = create_known_memory_state();
    study_card.apply_review(memory, Rating::Good);
    study_card.toggle_favorite();

    study_card.handle_favorite_rating(Rating::Easy);
    assert_eq!(study_card.favorite_easy_streak(), 1);

    study_card.handle_favorite_rating(Rating::Again);
    assert_eq!(study_card.favorite_easy_streak(), 0);
}

#[test]
fn handle_favorite_rating_five_easy_removes_favorite() {
    let mut knowledge_set = KnowledgeSet::new();
    let card = create_vocab_card("猫");
    let mut study_card = knowledge_set.create_card(card).unwrap();

    let memory = create_known_memory_state();
    study_card.apply_review(memory, Rating::Good);
    study_card.toggle_favorite();

    assert!(study_card.is_favorite());

    for _ in 0..4 {
        study_card.handle_favorite_rating(Rating::Easy);
        assert!(study_card.is_favorite());
    }

    study_card.handle_favorite_rating(Rating::Easy);
    assert!(!study_card.is_favorite());
    assert_eq!(study_card.favorite_easy_streak(), 0);
}

#[test]
fn handle_favorite_rating_good_does_not_interrupt_accumulation() {
    let mut knowledge_set = KnowledgeSet::new();
    let card = create_vocab_card("猫");
    let mut study_card = knowledge_set.create_card(card).unwrap();

    let memory = create_known_memory_state();
    study_card.apply_review(memory, Rating::Good);
    study_card.toggle_favorite();

    study_card.handle_favorite_rating(Rating::Easy);
    assert_eq!(study_card.favorite_easy_streak(), 1);

    study_card.handle_favorite_rating(Rating::Good);
    assert_eq!(study_card.favorite_easy_streak(), 1);

    study_card.handle_favorite_rating(Rating::Easy);
    assert_eq!(study_card.favorite_easy_streak(), 2);

    study_card.handle_favorite_rating(Rating::Good);
    assert_eq!(study_card.favorite_easy_streak(), 2);

    study_card.handle_favorite_rating(Rating::Easy);
    assert_eq!(study_card.favorite_easy_streak(), 3);

    study_card.handle_favorite_rating(Rating::Good);
    assert_eq!(study_card.favorite_easy_streak(), 3);

    study_card.handle_favorite_rating(Rating::Easy);
    assert_eq!(study_card.favorite_easy_streak(), 4);

    study_card.handle_favorite_rating(Rating::Good);
    assert_eq!(study_card.favorite_easy_streak(), 4);

    study_card.handle_favorite_rating(Rating::Easy);
    assert!(!study_card.is_favorite());
}

#[test]
fn handle_favorite_rating_non_favorited_does_nothing() {
    let mut knowledge_set = KnowledgeSet::new();
    let card = create_vocab_card("猫");
    let mut study_card = knowledge_set.create_card(card).unwrap();

    let memory = create_known_memory_state();
    study_card.apply_review(memory, Rating::Good);

    assert!(!study_card.is_favorite());

    let initial_streak = study_card.favorite_easy_streak();
    study_card.handle_favorite_rating(Rating::Easy);
    assert_eq!(study_card.favorite_easy_streak(), initial_streak);
}

#[test]
fn handle_favorite_rating_new_card_increments_streak() {
    let mut knowledge_set = KnowledgeSet::new();
    let card = create_vocab_card("猫");
    let mut study_card = knowledge_set.create_card(card).unwrap();

    study_card.toggle_favorite();

    assert_eq!(study_card.favorite_easy_streak(), 0);
    study_card.handle_favorite_rating(Rating::Easy);
    assert_eq!(study_card.favorite_easy_streak(), 1);
}

#[test]
fn handle_favorite_rating_new_card_auto_unfavorite_after_five_easy() {
    let mut knowledge_set = KnowledgeSet::new();
    let card = create_vocab_card("猫");
    let mut study_card = knowledge_set.create_card(card).unwrap();

    assert!(study_card.is_new());
    study_card.toggle_favorite();
    assert!(study_card.is_favorite());

    for _ in 0..5 {
        study_card.handle_favorite_rating(Rating::Easy);
    }

    assert!(!study_card.is_favorite());
    assert_eq!(study_card.favorite_easy_streak(), 0);
}

#[test]
fn handle_favorite_rating_high_difficulty_auto_unfavorite_after_five_easy() {
    let mut knowledge_set = KnowledgeSet::new();
    let card = create_vocab_card("猫");
    let mut study_card = knowledge_set.create_card(card).unwrap();

    let memory = MemoryState::new(
        crate::domain::memory::Stability::new(5.0).unwrap(),
        crate::domain::memory::Difficulty::new(7.0).unwrap(),
        chrono::Utc::now(),
    );
    study_card.apply_review(memory, Rating::Good);

    study_card.toggle_favorite();
    assert!(study_card.is_favorite());

    for _ in 0..5 {
        study_card.handle_favorite_rating(Rating::Easy);
    }

    assert!(!study_card.is_favorite());
    assert_eq!(study_card.favorite_easy_streak(), 0);
}

#[test]
fn create_card_updates_daily_stats() {
    let mut knowledge_set = KnowledgeSet::new();

    assert!(knowledge_set.lesson_history().is_empty());

    let card1 = create_vocab_card("猫");
    knowledge_set.create_card(card1).unwrap();

    assert_eq!(knowledge_set.lesson_history().len(), 1);
    let history_item = &knowledge_set.lesson_history()[0];
    assert_eq!(history_item.total_words(), 1);
    assert_eq!(history_item.new_words(), 1);
    assert_eq!(history_item.known_words(), 0);
    assert_eq!(history_item.lessons_completed(), 0);

    let card2 = create_vocab_card("犬");
    knowledge_set.create_card(card2).unwrap();

    assert_eq!(knowledge_set.lesson_history().len(), 1);
    let history_item = &knowledge_set.lesson_history()[0];
    assert_eq!(history_item.total_words(), 2);
    assert_eq!(history_item.new_words(), 2);
    assert_eq!(history_item.lessons_completed(), 0);
}

#[test]
fn merge_respects_tombstones() {
    let mut local = KnowledgeSet::new();
    local.create_card(create_vocab_card("猫")).unwrap();
    let study2 = local.create_card(create_vocab_card("犬")).unwrap();
    local.create_card(create_vocab_card("鳥")).unwrap();

    let remote = local.clone();

    let card2_id = *study2.card_id();
    local.delete_card(card2_id).unwrap();

    assert_eq!(local.study_cards().len(), 2);
    assert!(local.deleted_cards().contains(&card2_id));

    local.merge(&remote);

    assert_eq!(
        local.study_cards().len(),
        2,
        "card2 не должна восстановиться"
    );
    assert!(
        local.deleted_cards().contains(&card2_id),
        "tombstone должен сохраниться"
    );
}

#[test]
fn rate_card_increments_lessons_completed() {
    let mut knowledge_set = KnowledgeSet::new();
    let card = create_vocab_card("猫");
    let study_card = knowledge_set.create_card(card).unwrap();

    knowledge_set
        .rate_card(
            *study_card.card_id(),
            Rating::Good,
            RateMode::StandardLesson,
            RatingContext::Explicit,
        )
        .unwrap();

    let history_item = &knowledge_set.lesson_history()[0];
    assert_eq!(history_item.lessons_completed(), 1);
}

#[test]
fn merge_study_cards_updates_existing() {
    let mut local = KnowledgeSet::new();
    let study_card = local.create_card(create_vocab_card("猫")).unwrap();
    let card_id = *study_card.card_id();

    assert!(
        local.get_card(card_id).unwrap().is_new(),
        "карточка должна быть новой до merge"
    );

    let mut remote = local.clone();
    remote
        .rate_card(
            card_id,
            Rating::Good,
            RateMode::StandardLesson,
            RatingContext::Explicit,
        )
        .unwrap();

    local.merge(&remote);

    let merged_card = local.get_card(card_id).unwrap();
    assert!(
        !merged_card.is_new(),
        "карточка не должна быть новой после merge"
    );
}

#[test]
fn merge_lessons_completed_takes_max() {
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
fn merge_stats_recalculated_from_actual() {
    let mut local = KnowledgeSet::new();
    for i in 0..100 {
        local
            .create_card(create_vocab_card(&format!("word{i}")))
            .unwrap();
    }

    let mut remote = local.clone();

    for i in 0..50 {
        local
            .create_card(create_vocab_card(&format!("known{i}")))
            .unwrap();
    }

    for i in 0..150 {
        remote
            .create_card(create_vocab_card(&format!("remote{i}")))
            .unwrap();
    }

    local.merge(&remote);

    let history_item = &local.lesson_history()[0];
    assert_eq!(history_item.total_words(), 300);
}

#[test]
fn recalculate_daily_stats_preserves_new_cards_on_create_card() {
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
        JapaneseLevel::N5,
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
fn recalculate_daily_stats_preserves_new_cards_on_delete_card() {
    let mut knowledge_set = KnowledgeSet::new();

    let card1 = knowledge_set.create_card(create_vocab_card("a")).unwrap();
    let card2 = knowledge_set.create_card(create_vocab_card("b")).unwrap();
    knowledge_set.create_card(create_vocab_card("c")).unwrap();

    knowledge_set
        .rate_card(
            *card1.card_id(),
            Rating::Good,
            RateMode::StandardLesson,
            RatingContext::Explicit,
        )
        .unwrap();
    knowledge_set
        .rate_card(
            *card2.card_id(),
            Rating::Good,
            RateMode::StandardLesson,
            RatingContext::Explicit,
        )
        .unwrap();

    assert_eq!(knowledge_set.new_cards_studied_today(), 2);

    knowledge_set.delete_card(*card1.card_id()).unwrap();

    assert_eq!(
        knowledge_set.new_cards_studied_today(),
        2,
        "new_cards_studied_today should be preserved after delete_card"
    );
}

#[test]
fn new_cards_sorted_by_jlpt_level() {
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
        JapaneseLevel::N5,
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
fn new_cards_unknown_level_go_last() {
    let mut jlpt_content = JlptContent::new();
    jlpt_content.words_by_level.insert(
        JapaneseLevel::N5,
        ["食べる".to_string()].into_iter().collect(),
    );

    let mut knowledge_set = KnowledgeSet::new();
    let study_michigo = knowledge_set
        .create_card(create_vocab_card("未知語"))
        .unwrap();
    let study_taberu = knowledge_set
        .create_card(create_vocab_card("食べる"))
        .unwrap();

    let result = knowledge_set.cards_to_lesson_with_policy(
        DailyBudget::with_daily_cards(1),
        &jlpt_content,
        JapaneseLevel::N5,
        NativeLanguage::Russian,
        NewCardPolicy::Inject,
        &mut LessonRandomizer::from_seed(42),
    );

    assert!(
        result.contains_key(study_taberu.card_id()),
        "食べる (N5) should be selected — known JLPT level"
    );
    assert!(
        !result.contains_key(study_michigo.card_id()),
        "未知語 (Unknown) should not be selected — unknown level has lowest priority"
    );
}

#[test]
fn new_cards_jlpt_sort_does_not_affect_other_categories() {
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
        JapaneseLevel::N5,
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
fn new_cards_interleaved_by_type_within_jlpt_level() {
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
        JapaneseLevel::N5,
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
fn new_cards_interleave_handles_missing_type() {
    let mut jlpt_content = JlptContent::new();
    jlpt_content.words_by_level.insert(
        JapaneseLevel::N5,
        ["w1", "w2", "w3", "w4", "w5"]
            .into_iter()
            .map(|s| s.to_string())
            .collect(),
    );

    let mut knowledge_set = KnowledgeSet::new();
    for word in ["w1", "w2", "w3", "w4", "w5"] {
        knowledge_set.create_card(create_vocab_card(word)).unwrap();
    }

    let result = knowledge_set.cards_to_lesson_with_policy(
        DailyBudget::with_daily_cards(5),
        &jlpt_content,
        JapaneseLevel::N5,
        NativeLanguage::Russian,
        NewCardPolicy::Inject,
        &mut LessonRandomizer::from_seed(42),
    );

    assert_eq!(
        result.len(),
        5,
        "All 5 vocab cards should be included when no kanji/grammar exist"
    );
}

#[test]
fn new_cards_interleave_across_jlpt_levels() {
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
        JapaneseLevel::N5,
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
fn new_cards_interleave_preserves_jlpt_priority() {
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
        JapaneseLevel::N5,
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
fn phrase_new_cards_limited() {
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
    // phrases — two of them, capped by the budget. That is why both phrases
    // land in the core and `tail_phrases == 0` here.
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

    // DailyBudget::with_daily_cards(1) -> per-lesson phrase cap = 1 * 2.
    // Four phrases are available, so the cap must be the binding constraint.
    let result = knowledge_set.cards_to_lesson_with_policy(
        DailyBudget::with_daily_cards(1),
        &JlptContent::new(),
        JapaneseLevel::N5,
        NativeLanguage::Russian,
        NewCardPolicy::Inject,
        &mut LessonRandomizer::from_seed(42),
    );

    let (core_phrases, tail_phrases) = count_phrases(&result);
    let total_phrases = core_phrases + tail_phrases;

    assert_eq!(
        total_phrases, 2,
        "New phrase cards must be capped at new_phrases_per_lesson (1 × 2), got {total_phrases}"
    );
    assert_eq!(
        core_phrases, 2,
        "Both budget-bound phrases land in the interleaved core section, got {core_phrases}"
    );
}

#[test]
fn phrase_does_not_increment_new_cards_studied() {
    let mut knowledge_set = KnowledgeSet::new();
    let mut phrase_ids = Vec::new();
    for _ in 0..5 {
        let phrase_id = Ulid::new();
        let study_card = knowledge_set
            .create_card(Card::Phrase(PhraseCard::new_test_with_id(phrase_id)))
            .unwrap();
        phrase_ids.push(*study_card.card_id());
    }

    for id in phrase_ids {
        knowledge_set
            .rate_card(
                id,
                Rating::Good,
                RateMode::StandardLesson,
                RatingContext::Explicit,
            )
            .unwrap();
    }

    assert_eq!(
        knowledge_set.new_cards_studied_today(),
        0,
        "Phrase cards should not increment new_cards_studied_today"
    );
}

#[test]
fn phrase_new_cards_zero_when_limit_below_ratio() {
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
        JapaneseLevel::N5,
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
fn phrase_excluded_from_stats() {
    let mut knowledge_set = KnowledgeSet::new();
    let phrase_id = Ulid::new();
    let phrase_study = knowledge_set
        .create_card(Card::Phrase(PhraseCard::new_test_with_id(phrase_id)))
        .unwrap();
    let vocab_study = knowledge_set.create_card(create_vocab_card("猫")).unwrap();

    knowledge_set
        .rate_card(
            *phrase_study.card_id(),
            Rating::Good,
            RateMode::StandardLesson,
            RatingContext::Explicit,
        )
        .unwrap();
    knowledge_set
        .rate_card(
            *vocab_study.card_id(),
            Rating::Good,
            RateMode::StandardLesson,
            RatingContext::Explicit,
        )
        .unwrap();

    let history_item = &knowledge_set.lesson_history()[0];
    assert_eq!(
        history_item.total_words(),
        1,
        "Only vocab should be counted in total_words"
    );
    assert_eq!(
        history_item.lessons_completed(),
        1,
        "Only vocab should increment lessons_completed"
    );
}

#[test]
fn limited_types_still_respect_daily_limit() {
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
        JapaneseLevel::N5,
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
fn lesson_size_respects_max_limit() {
    let mut knowledge_set = KnowledgeSet::new();

    for i in 0..100 {
        let study_card = knowledge_set
            .create_card(create_vocab_card(&format!("word{i}")))
            .unwrap();
        knowledge_set
            .rate_card(
                *study_card.card_id(),
                Rating::Easy,
                RateMode::StandardLesson,
                RatingContext::Explicit,
            )
            .unwrap();
    }

    let result = knowledge_set.cards_to_lesson_with_policy(
        DailyBudget::with_daily_cards(100),
        &JlptContent::new(),
        JapaneseLevel::N5,
        NativeLanguage::Russian,
        NewCardPolicy::Inject,
        &mut LessonRandomizer::from_seed(42),
    );

    assert!(
        result.len() <= MAX_LESSON_SIZE,
        "Total lesson size should not exceed MAX_LESSON_SIZE, got {}",
        result.len()
    );
}

#[test]
fn high_difficulty_cards_respect_max_lesson_size() {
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
        JapaneseLevel::N5,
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
fn phrases_added_after_core_cards_learning() {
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
        JapaneseLevel::N5,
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
fn phrases_added_after_core_cards_review() {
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
        JapaneseLevel::N5,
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
fn onboarding_scoring_does_not_consume_daily_limit() {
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
        JapaneseLevel::N5,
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

#[test]
fn favorite_card_appears_once_when_due_high_difficulty() {
    let mut knowledge_set = KnowledgeSet::new();
    let card = create_vocab_card("猫");
    let study_card = knowledge_set.create_card(card).unwrap();
    let card_id = *study_card.card_id();

    knowledge_set
        .rate_card(
            card_id,
            Rating::Again,
            RateMode::ShortTerm,
            RatingContext::Explicit,
        )
        .unwrap();

    knowledge_set.toggle_favorite(card_id).unwrap();

    let result = knowledge_set.cards_to_lesson_with_policy(
        DailyBudget::with_daily_cards(10),
        &JlptContent::new(),
        JapaneseLevel::N5,
        NativeLanguage::Russian,
        NewCardPolicy::Inject,
        &mut LessonRandomizer::from_seed(42),
    );

    let count = result
        .card_ids()
        .iter()
        .filter(|id| **id == card_id)
        .count();
    assert_eq!(
        count, 1,
        "Favorite card should appear exactly once, got {count}"
    );
}

#[test]
fn favorite_card_appears_once_when_new() {
    let mut knowledge_set = KnowledgeSet::new();

    for i in 0..5 {
        knowledge_set
            .create_card(create_vocab_card(&format!("filler{i}")))
            .unwrap();
    }

    let card = create_vocab_card("犬");
    let study_card = knowledge_set.create_card(card).unwrap();
    let card_id = *study_card.card_id();

    knowledge_set.toggle_favorite(card_id).unwrap();

    let result = knowledge_set.cards_to_lesson_with_policy(
        DailyBudget::with_daily_cards(10),
        &JlptContent::new(),
        JapaneseLevel::N5,
        NativeLanguage::Russian,
        NewCardPolicy::Inject,
        &mut LessonRandomizer::from_seed(42),
    );

    let count = result
        .card_ids()
        .iter()
        .filter(|id| **id == card_id)
        .count();
    assert_eq!(
        count, 1,
        "Favorite new card should appear exactly once, got {count}"
    );
}

#[test]
fn favorite_card_appears_once_when_due_known() {
    let mut knowledge_set = KnowledgeSet::new();
    let card = create_vocab_card("鳥");
    let study_card = knowledge_set.create_card(card).unwrap();
    let card_id = *study_card.card_id();

    knowledge_set
        .rate_card(
            card_id,
            Rating::Good,
            RateMode::StandardLesson,
            RatingContext::Explicit,
        )
        .unwrap();

    knowledge_set.toggle_favorite(card_id).unwrap();

    let result = knowledge_set.cards_to_lesson_with_policy(
        DailyBudget::with_daily_cards(10),
        &JlptContent::new(),
        JapaneseLevel::N5,
        NativeLanguage::Russian,
        NewCardPolicy::Inject,
        &mut LessonRandomizer::from_seed(42),
    );

    let count = result
        .card_ids()
        .iter()
        .filter(|id| **id == card_id)
        .count();
    assert_eq!(
        count, 1,
        "Favorite due+known card should appear exactly once, got {count}"
    );
}

mod companion_vocab_cards {
    use super::*;
    use crate::corpus::real_dictionaries_or_skip;
    use crate::domain::NativeLanguage;

    #[test]
    fn create_companion_vocab_cards_creates_cards_for_known_kanji() {
        real_dictionaries_or_skip!();

        let mut knowledge_set = KnowledgeSet::new();
        let created = knowledge_set.create_companion_vocab_cards("日", &NativeLanguage::Russian);

        assert!(
            !created.is_empty(),
            "Should create at least one companion card for 日"
        );
        assert!(
            created.len() <= 3,
            "Should create at most MAX_COMPANION_WORDS (3) cards, got {}",
            created.len()
        );

        for study_card in &created {
            assert!(
                matches!(study_card.card(), Card::Vocabulary(_)),
                "All companion cards should be vocabulary cards"
            );
        }
    }

    /// Редкая い-форма позже в списке не вытесняет существительное из
    /// топ-3: у 煙 [煙突, 煙, 禁煙, 煙い] картой остаётся 煙, а не 煙い.
    #[test]
    fn rare_iform_does_not_displace_the_noun_from_the_top_three() {
        real_dictionaries_or_skip!();

        let mut knowledge_set = KnowledgeSet::new();
        let created = knowledge_set.create_companion_vocab_cards("煙", &NativeLanguage::Russian);
        let words: Vec<&str> = created
            .iter()
            .filter_map(|card| match card.card() {
                Card::Vocabulary(vocab) => Some(vocab.word().text()),
                _ => None,
            })
            .collect();

        assert_eq!(words, vec!["煙突", "煙", "禁煙"]);
    }

    #[test]
    fn create_companion_vocab_cards_returns_empty_for_unknown_kanji() {
        real_dictionaries_or_skip!();

        let mut knowledge_set = KnowledgeSet::new();
        let created = knowledge_set.create_companion_vocab_cards("∃", &NativeLanguage::Russian);

        assert!(
            created.is_empty(),
            "Should return empty vec for unknown kanji"
        );
    }

    #[test]
    fn create_companion_vocab_cards_skips_audit_removed_words() {
        real_dictionaries_or_skip!();

        // Фикстура: единственное популярное слово кандзи 拷 — 拷問 —
        // входит в removal-список аудита словаря
        let kanji_info = crate::dictionary::kanji::get_kanji_info("拷").unwrap();
        assert!(
            kanji_info
                .popular_words()
                .iter()
                .take(3)
                .any(|word| word.as_str() == "拷問"),
            "fixture: 拷問 должно быть в топ-популярных словах 拷"
        );
        assert!(super::super::is_removed_companion_word("拷問"));

        let mut knowledge_set = KnowledgeSet::new();

        // Act
        let created = knowledge_set.create_companion_vocab_cards("拷", &NativeLanguage::Russian);

        // Assert: removed-слово не создаётся ни в одном пайплайне
        assert!(
            created.is_empty(),
            "единственное популярное слово 拷 — removal-слово 拷問, компаньоны не создаются"
        );
    }

    #[test]
    fn create_companion_vocab_cards_skips_duplicates() {
        real_dictionaries_or_skip!();

        let mut knowledge_set = KnowledgeSet::new();
        let first = knowledge_set.create_companion_vocab_cards("日", &NativeLanguage::Russian);
        let second = knowledge_set.create_companion_vocab_cards("日", &NativeLanguage::Russian);

        assert!(
            !first.is_empty(),
            "First call should create companion cards"
        );
        assert!(
            second.is_empty(),
            "Second call should return empty vec (all duplicates)"
        );
    }

    #[test]
    fn create_companion_vocab_cards_does_not_duplicate_an_existing_lemma_card() {
        real_dictionaries_or_skip!();

        // Arrange
        let mut knowledge_set = KnowledgeSet::new();
        let lemma_card =
            VocabularyCard::from_known_word("食べる", &NativeLanguage::Russian).unwrap();
        knowledge_set
            .create_card(Card::Vocabulary(lemma_card))
            .unwrap();

        // Act
        let created = knowledge_set.create_companion_vocab_cards("食", &NativeLanguage::Russian);

        // Assert
        assert!(!created.is_empty());
        let matching = knowledge_set
            .study_cards()
            .values()
            .filter(|study| matches!(study.card(), Card::Vocabulary(card) if card.word().text() == "食べる"))
            .count();
        assert_eq!(matching, 1);
    }

    #[test]
    fn create_card_accepts_canonical_next_to_historical_variant() {
        // Arrange
        let mut knowledge_set = KnowledgeSet::new();
        knowledge_set
            .study_cards
            .insert(ulid::Ulid::new(), StudyCard::new(create_vocab_card("祭り")));

        // Act
        let canonical = create_vocab_card("祭");
        let added = knowledge_set.create_card(canonical.clone());
        let variant = knowledge_set.create_card(create_vocab_card("祭り"));

        // Assert
        assert!(
            added.is_ok(),
            "canonical word must not be blocked by a variant"
        );
        assert!(matches!(variant, Err(OrigaError::DuplicateCard { .. })));
    }

    #[test]
    fn create_companion_vocab_cards_skips_alias_of_existing_canonical() {
        real_dictionaries_or_skip!();

        // Arrange
        let mut knowledge_set = KnowledgeSet::new();
        let canonical = VocabularyCard::from_known_word("祭", &NativeLanguage::Russian).unwrap();
        knowledge_set
            .create_card(Card::Vocabulary(canonical))
            .unwrap();

        // Act
        knowledge_set.create_companion_vocab_cards("祭", &NativeLanguage::Russian);

        // Assert
        let festival_cards = knowledge_set
            .study_cards()
            .values()
            .filter(|study| {
                matches!(study.card(), Card::Vocabulary(card) if crate::domain::word_key(card.word().text()).as_str() == "祭")
            })
            .count();
        assert_eq!(festival_cards, 1);
    }

    #[test]
    fn create_companion_vocab_cards_creates_fewer_than_max() {
        real_dictionaries_or_skip!();

        let mut knowledge_set = KnowledgeSet::new();

        let kanji_info = crate::dictionary::kanji::get_kanji_info("一").unwrap();
        let popular_count = kanji_info.popular_words().len();

        let created = knowledge_set.create_companion_vocab_cards("一", &NativeLanguage::Russian);

        assert!(
            created.len() <= popular_count.min(3),
            "Should create at most min(popular_words, MAX_COMPANION_WORDS) cards"
        );
    }
}

mod deleted_companion_words {
    use super::*;
    use crate::corpus::real_dictionaries_or_skip;
    use crate::domain::{NativeLanguage, RateMode, Rating};

    fn first_companion_word(created: &[StudyCard]) -> String {
        let sc = created.first().expect("at least one companion created");
        match sc.card() {
            Card::Vocabulary(v) => v.word().text().to_string(),
            _ => panic!("companion card must be Vocabulary"),
        }
    }

    fn vocab_word_of(sc: &StudyCard) -> String {
        match sc.card() {
            Card::Vocabulary(v) => v.word().text().to_string(),
            _ => panic!("card must be Vocabulary"),
        }
    }

    #[test]
    fn delete_vocab_card_records_word_in_blocklist() {
        let mut ks = KnowledgeSet::new();
        let sc = ks.create_card(create_vocab_card("猫")).unwrap();

        ks.delete_card(*sc.card_id()).unwrap();

        assert!(
            ks.deleted_companion_words_for_test().contains("猫"),
            "deleted vocab word must be recorded in the dismissed-companion blocklist"
        );
    }

    #[test]
    fn delete_non_vocab_card_does_not_record() {
        let mut ks = KnowledgeSet::new();
        let sc = ks
            .create_card(Card::Kanji(crate::domain::knowledge::KanjiCard::new_test(
                "日".to_string(),
            )))
            .unwrap();

        ks.delete_card(*sc.card_id()).unwrap();

        assert!(
            ks.deleted_companion_words_for_test().is_empty(),
            "deleting a non-Vocabulary card must not populate the blocklist"
        );
    }

    #[test]
    fn dismissed_companion_word_is_not_recreated() {
        real_dictionaries_or_skip!();

        let mut ks = KnowledgeSet::new();
        let created = ks.create_companion_vocab_cards("日", &NativeLanguage::Russian);
        assert!(!created.is_empty(), "fixture: 日 should yield companions");

        let dismissed = first_companion_word(&created);
        let dismissed_id = *created.first().unwrap().card_id();
        ks.delete_card(dismissed_id).unwrap();
        assert!(ks.deleted_companion_words_for_test().contains(&dismissed));

        let recreated = ks.create_companion_vocab_cards("日", &NativeLanguage::Russian);
        let dismissed_recreated = recreated.iter().any(|sc| vocab_word_of(sc) == dismissed);
        assert!(
            !dismissed_recreated,
            "a companion word the user dismissed must not be re-created on the next run"
        );
    }

    #[test]
    fn manual_create_card_evicts_blocklist_entry() {
        let mut ks = KnowledgeSet::new();
        let sc = ks.create_card(create_vocab_card("猫")).unwrap();
        ks.delete_card(*sc.card_id()).unwrap();
        assert!(ks.deleted_companion_words_for_test().contains("猫"));

        let recreated = ks.create_card(create_vocab_card("猫"));
        assert!(
            recreated.is_ok(),
            "manual create_card of a blocklisted word must succeed (blocklist only blocks companion auto-creation)"
        );
        assert!(
            !ks.deleted_companion_words_for_test().contains("猫"),
            "manual re-creation must evict the word from the blocklist"
        );
    }

    #[test]
    fn old_user_json_without_field_deserializes_empty() {
        let json = r#"{"study_cards":{},"deleted_cards":[],"lesson_history":[]}"#;

        let ks: KnowledgeSet = serde_json::from_str(json).expect("old JSON must deserialize");

        assert!(
            ks.deleted_companion_words_for_test().is_empty(),
            "Users persisted before the blocklist field must deserialize with an empty set"
        );
        assert!(ks.study_cards().is_empty());
    }

    #[test]
    fn serde_roundtrip_preserves_blocklist_and_stats() {
        let mut ks = KnowledgeSet::new();
        let foo = ks.create_card(create_vocab_card("foo")).unwrap();
        ks.rate_card(
            *foo.card_id(),
            Rating::Good,
            RateMode::StandardLesson,
            RatingContext::Explicit,
        )
        .unwrap();
        let bar = ks.create_card(create_vocab_card("bar")).unwrap();
        ks.delete_card(*bar.card_id()).unwrap();

        let json = serde_json::to_string(&ks).unwrap();
        let restored: KnowledgeSet = serde_json::from_str(&json).unwrap();

        assert!(
            restored.deleted_companion_words_for_test().contains("bar"),
            "blocklist must survive the serde round-trip"
        );
        assert!(
            !restored.lesson_history().is_empty(),
            "flattened stats (lesson_history) must survive alongside the blocklist"
        );
        assert_eq!(restored.study_cards().len(), 1);
    }

    #[test]
    fn merge_unions_blocklist_without_evicting_cards() {
        // Device A dismissed word W: blocklist={W}, no W card.
        let mut device_a = KnowledgeSet::new();
        let w_a = device_a.create_card(create_vocab_card("W")).unwrap();
        device_a.delete_card(*w_a.card_id()).unwrap();
        assert!(device_a.deleted_companion_words_for_test().contains("W"));
        assert!(device_a.study_cards().is_empty());

        // Device B legitimately (re)created W under a different ULID: has W card, empty blocklist.
        let mut device_b = KnowledgeSet::new();
        let w_b = device_b.create_card(create_vocab_card("W")).unwrap();
        assert_eq!(vocab_word_of(&w_b), "W");

        device_a.merge(&device_b);

        assert!(
            device_a.deleted_companion_words_for_test().contains("W"),
            "merge must union the blocklist so post-sync auto-creation stays suppressed"
        );
        assert!(
            device_a.study_cards().contains_key(w_b.card_id()),
            "merge must NOT evict a legitimately created card for a blocklisted word"
        );
    }
}

// --- Bulk-import mode (begin_bulk_import / end_bulk_import) ---

#[test]
fn bulk_import_creates_same_daily_stats_as_one_by_one_creation() {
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
fn bulk_import_after_same_day_reviews_preserves_counters_and_ratings() {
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

#[test]
fn bulk_import_rejects_duplicate_created_within_batch() {
    // Arrange
    let mut knowledge_set = KnowledgeSet::new();
    knowledge_set.begin_bulk_import();
    knowledge_set.create_card(create_vocab_card("猫")).unwrap();

    // Act
    let duplicate = knowledge_set.create_card(create_vocab_card("猫"));

    // Assert
    assert!(
        matches!(duplicate, Err(OrigaError::DuplicateCard { .. })),
        "a word created earlier in the same batch must be rejected"
    );
    knowledge_set.end_bulk_import();
    assert_eq!(knowledge_set.study_cards().len(), 1);
}

#[test]
fn bulk_import_rejects_duplicate_of_card_created_before_batch() {
    // Arrange
    let mut knowledge_set = KnowledgeSet::new();
    knowledge_set.create_card(create_vocab_card("猫")).unwrap();
    knowledge_set.begin_bulk_import();

    // Act
    let duplicate = knowledge_set.create_card(create_vocab_card("猫"));

    // Assert
    assert!(
        matches!(duplicate, Err(OrigaError::DuplicateCard { .. })),
        "the dedup index must include cards created before the batch"
    );
}

#[test]
fn bulk_import_allows_same_text_for_vocabulary_and_kanji_cards() {
    // Arrange — "日" as a vocabulary word and as a kanji are distinct
    // cards; the dedup key must not collapse them into one.
    let mut knowledge_set = KnowledgeSet::new();
    knowledge_set.begin_bulk_import();

    // Act
    knowledge_set.create_card(create_vocab_card("日")).unwrap();
    knowledge_set
        .create_card(Card::Kanji(KanjiCard::new_test("日".to_string())))
        .unwrap();
    knowledge_set.end_bulk_import();

    // Assert
    assert_eq!(knowledge_set.study_cards().len(), 2);
}

#[test]
fn bulk_import_delete_then_recreate_same_word_succeeds() {
    // Arrange
    let mut knowledge_set = KnowledgeSet::new();
    knowledge_set.begin_bulk_import();
    let created = knowledge_set.create_card(create_vocab_card("猫")).unwrap();
    knowledge_set.delete_card(*created.card_id()).unwrap();

    // Act
    let recreated = knowledge_set.create_card(create_vocab_card("猫"));

    // Assert — deleting inside the batch must evict the word from the
    // dedup index so it can be re-created.
    assert!(
        recreated.is_ok(),
        "recreating a deleted word inside the batch must succeed"
    );
    knowledge_set.end_bulk_import();
    assert_eq!(knowledge_set.study_cards().len(), 1);
}

#[test]
fn bulk_import_delete_defers_stats_recalc_to_end_of_batch() {
    // Arrange — identical sets; the same delete runs outside vs inside a
    // bulk batch.
    let set_with_two_cards = || {
        let mut knowledge_set = KnowledgeSet::new();
        let doomed = knowledge_set
            .create_card(create_vocab_card("doomed"))
            .unwrap();
        knowledge_set
            .create_card(create_vocab_card("keeper"))
            .unwrap();
        (knowledge_set, doomed)
    };
    let (mut one_by_one, doomed_individual) = set_with_two_cards();
    let (mut batch, doomed_batched) = set_with_two_cards();

    // Act
    one_by_one
        .delete_card(*doomed_individual.card_id())
        .unwrap();

    batch.begin_bulk_import();
    batch.delete_card(*doomed_batched.card_id()).unwrap();
    batch.end_bulk_import();

    // Assert — the deferred recalc must reflect the deletion: the batched
    // path cannot leave a stale (undeleted) word count behind.
    let (individual, batched) = (&one_by_one.lesson_history()[0], &batch.lesson_history()[0]);
    assert_eq!(individual.total_words(), 1);
    assert_eq!(batched.total_words(), individual.total_words());
    assert_eq!(batched.new_words(), individual.new_words());
}

#[test]
fn bulk_import_content_update_drops_index_but_still_rejects_duplicates() {
    // Arrange
    let mut knowledge_set = KnowledgeSet::new();
    knowledge_set.begin_bulk_import();
    let target = knowledge_set.create_card(create_vocab_card("old")).unwrap();
    knowledge_set
        .create_card(create_vocab_card("other"))
        .unwrap();

    // Act — content replacement drops the bulk index (degradation policy,
    // mirrors merge).
    knowledge_set
        .update_card_content(*target.card_id(), create_vocab_card("renamed"))
        .unwrap();
    let duplicate_other = knowledge_set.create_card(create_vocab_card("other"));
    let duplicate_renamed = knowledge_set.create_card(create_vocab_card("renamed"));

    // Assert — the linear fallback must keep rejecting duplicates after the
    // index is dropped.
    assert!(
        matches!(duplicate_other, Err(OrigaError::DuplicateCard { .. })),
        "duplicate of an untouched card must still be rejected"
    );
    assert!(
        matches!(duplicate_renamed, Err(OrigaError::DuplicateCard { .. })),
        "duplicate of the updated card must still be rejected"
    );
    assert_eq!(knowledge_set.study_cards().len(), 2);
}

#[test]
fn bulk_import_merge_drops_index_but_still_rejects_duplicates() {
    // Arrange
    let mut knowledge_set = KnowledgeSet::new();
    knowledge_set.begin_bulk_import();
    knowledge_set
        .create_card(create_vocab_card("base"))
        .unwrap();

    let mut remote = KnowledgeSet::new();
    remote
        .create_card(create_vocab_card("remote_word"))
        .unwrap();

    // Act — merge drops the bulk index (degradation policy).
    knowledge_set.merge(&remote);
    let duplicate = knowledge_set.create_card(create_vocab_card("remote_word"));

    // Assert — the linear fallback must reject a duplicate of the card the
    // merge just inserted.
    assert!(
        matches!(duplicate, Err(OrigaError::DuplicateCard { .. })),
        "duplicate of a merged-in card must still be rejected"
    );
}

// --- Отметка «знаю» [marked_known_at]: ветвление домена mark_as_known ---
#[test]
fn mark_card_as_known_seeds_counter_bindings_too() {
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
fn mark_card_as_known_seeds_memory_and_stamps() {
    // Arrange
    let mut knowledge_set = KnowledgeSet::new();
    let study = knowledge_set.create_card(create_vocab_card("知")).unwrap();

    // Act
    knowledge_set.mark_card_as_known(*study.card_id()).unwrap();

    // Assert
    let marked = knowledge_set.get_card(*study.card_id()).unwrap();
    assert!(marked.memory().is_known_card(), "seed branch must run");
    assert!(
        marked.memory().marked_known_at().is_some(),
        "fresh mark must stamp marked_known_at"
    );
}

#[test]
fn mark_card_as_known_on_known_card_refreshes_stamp_only() {
    // Arrange: карта уже известна, отметка — вчера
    let mut knowledge_set = KnowledgeSet::new();
    let study = knowledge_set.create_card(create_vocab_card("既")).unwrap();
    let card_id = *study.card_id();
    knowledge_set
        .study_cards_mut_for_test()
        .get_mut(&card_id)
        .unwrap()
        .seed_first_review(create_known_memory_state());
    let yesterday = chrono::Utc::now() - chrono::Duration::hours(25);
    knowledge_set
        .study_cards_mut_for_test()
        .get_mut(&card_id)
        .unwrap()
        .memory_history_mut_for_test()
        .set_marked_known_at_for_test(Some(yesterday));
    let before = knowledge_set.get_card(card_id).unwrap().memory().clone();

    // Act
    knowledge_set.mark_card_as_known(card_id).unwrap();

    // Assert: штамп обновлён, память нетронута (без повторного ревью)
    let after = knowledge_set.get_card(card_id).unwrap().memory().clone();
    assert!(
        after.marked_known_at().unwrap() > yesterday,
        "repeat mark must refresh the stamp"
    );
    assert_eq!(after.reps(), before.reps(), "no extra review on repeat");
    assert_eq!(
        after.stability(),
        before.stability(),
        "stability must not be reset"
    );
}

#[test]
fn mark_card_as_known_leaves_active_ghost_intact() {
    // Arrange: изучаемая карта с активным добиванием (окно закрыто)
    let mut knowledge_set = KnowledgeSet::new();
    let study = knowledge_set.create_card(create_vocab_card("幽")).unwrap();
    let card_id = *study.card_id();
    knowledge_set
        .study_cards_mut_for_test()
        .get_mut(&card_id)
        .unwrap()
        .seed_first_review(MemoryState::new(
            crate::domain::memory::Stability::new(5.0).unwrap(),
            crate::domain::memory::Difficulty::new(5.0).unwrap(),
            chrono::Utc::now() - chrono::Duration::days(1),
        ));
    let now = chrono::Utc::now();
    let ghost_before = crate::domain::memory::GhostState::active(
        crate::domain::memory::GhostRung::Second,
        now + chrono::Duration::days(1),
        now - chrono::Duration::hours(2),
    );
    knowledge_set
        .study_cards_mut_for_test()
        .get_mut(&card_id)
        .unwrap()
        .memory_history_mut_for_test()
        .set_ghost_for_test(Some(ghost_before.clone()));

    // Act
    knowledge_set.mark_card_as_known(card_id).unwrap();

    // Assert: память засижена известностью, добивание не тронуто —
    // «Знаю» не шагает лестницу и не списывает её
    let after = knowledge_set.get_card(card_id).unwrap().memory();
    assert!(after.is_known_card(), "seed branch must run");
    assert_eq!(after.ghost(), Some(&ghost_before));
}

// --- InsightsLog capture (#749) ---

#[test]
fn rate_card_on_word_card_writes_insight_buckets() {
    // Arrange: словесная карта с прошедшим расписанием
    let mut knowledge_set = KnowledgeSet::new();
    let card_id = *knowledge_set
        .create_card(create_vocab_card("猫"))
        .unwrap()
        .card_id();
    knowledge_set
        .study_cards_mut_for_test()
        .get_mut(&card_id)
        .unwrap()
        .seed_first_review(create_known_memory_state());

    // Act
    knowledge_set
        .rate_card(
            card_id,
            Rating::Good,
            RateMode::StandardLesson,
            RatingContext::Explicit,
        )
        .unwrap();

    // Assert: часовой бакет записан, группа просрочки — без due (расписание в будущем)
    assert_eq!(knowledge_set.insights().total_reviews(), 1);
    let total_hour_attempts: u32 = knowledge_set
        .insights()
        .hour_buckets()
        .iter()
        .map(|(attempts, _)| attempts)
        .sum();
    assert_eq!(total_hour_attempts, 1);
}

#[test]
fn rate_card_on_phrase_card_skips_insight_log() {
    // Arrange: фразы не входят в словесную популяцию инсайтов
    ensure_test_phrase_index();
    let mut knowledge_set = KnowledgeSet::new();
    let phrase_card = knowledge_set
        .create_card(Card::Phrase(PhraseCard::new(phrase_id_hello())))
        .unwrap();
    let phrase_id = *phrase_card.card_id();

    // Act
    knowledge_set
        .rate_card(
            phrase_id,
            Rating::Good,
            RateMode::PhraseReview,
            RatingContext::Explicit,
        )
        .unwrap();

    // Assert
    assert_eq!(knowledge_set.insights().total_reviews(), 0);
}

#[test]
fn knowledge_set_merge_combines_insights_via_max() {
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
fn print_knowledge_set_template() {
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
fn decode_external_seed_file() {
    let path = std::env::var("SEED_FILE").unwrap_or_default();
    if path.is_empty() {
        return;
    }
    let json = std::fs::read_to_string(&path).unwrap();
    match serde_json::from_str::<KnowledgeSet>(&json) {
        Ok(set) => println!("DECODE_OK cards: {}", set.study_cards().len()),
        Err(e) => println!("DECODE_FAIL: {e}"),
    }
}

#[test]
fn cleanup_merges_alias_memory_and_tombstones_the_loser() {
    // Arrange
    let mut set = KnowledgeSet::new();
    let canonical = StudyCard::new(create_vocab_card("祭"));
    let mut variant = StudyCard::new(create_vocab_card("祭り"));
    let memory = create_known_memory_state();
    variant.apply_review(memory, crate::domain::Rating::Good);
    let winner_id = *canonical.card_id();
    let loser_id = *variant.card_id();
    set.study_cards.insert(winner_id, canonical);
    set.study_cards.insert(loser_id, variant);

    // Act
    let report = set.cleanup_word_identity();

    // Assert
    assert_eq!(report.groups_merged, 1);
    assert_eq!(report.kept, vec![(winner_id, "祭".to_string())]);
    assert_eq!(report.removed, vec![loser_id]);
    assert!(set.study_cards.contains_key(&winner_id));
    assert!(!set.study_cards.contains_key(&loser_id));
    assert!(set.deleted_cards().contains(&loser_id));
    let winner = set.get_card(winner_id).unwrap();
    assert!(winner.memory().is_known_card());
    assert_eq!(winner.memory().reps(), 1);
    assert!(set.deleted_companion_words_for_test().is_empty());
}

#[test]
fn cleanup_is_idempotent_and_leaves_independent_articles_alone() {
    // Arrange
    let mut set = KnowledgeSet::new();
    for word in [
        "たべました",
        "たべる",
        "食べました",
        "食べる",
        "見る",
        "見える",
    ] {
        set.study_cards
            .insert(ulid::Ulid::new(), StudyCard::new(create_vocab_card(word)));
    }

    // Act
    let first = set.cleanup_word_identity();
    let second = set.cleanup_word_identity();

    // Assert
    assert_eq!(first.groups_merged, 1);
    assert_eq!(second.groups_merged, 0);
    assert!(second.removed.is_empty());
    assert_eq!(set.study_cards().len(), 3);
}

#[test]
fn cleanup_merges_reps_and_newest_state_from_different_losers_into_canonical() {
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
fn merge_moves_remote_variant_reviews_into_the_canonical_winner() {
    // Arrange: the pulling device has only the canonical word; the pushed
    // record carries the historical variant with two reviews.
    let mut local = KnowledgeSet::new();
    local
        .study_cards
        .insert(ulid::Ulid::new(), StudyCard::new(create_vocab_card("祭")));
    let mut remote = KnowledgeSet::new();
    let mut variant = StudyCard::new(create_vocab_card("祭り"));
    variant.apply_review(create_known_memory_state(), crate::domain::Rating::Good);
    variant.apply_review(create_known_memory_state(), crate::domain::Rating::Good);
    let variant_id = *variant.card_id();
    remote.study_cards.insert(variant_id, variant);

    // Act
    local.merge(&remote);

    // Assert
    assert_eq!(local.study_cards().len(), 1);
    let winner = local.study_cards().values().next().unwrap();
    assert!(matches!(winner.card(), Card::Vocabulary(v) if v.word().text() == "祭"));
    assert_eq!(winner.memory().reps(), 2);
    assert!(local.deleted_cards().contains(&variant_id));
    assert!(local.deleted_companion_words_for_test().is_empty());
}

#[test]
fn merge_is_symmetric_for_alias_collisions() {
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
fn merge_transfers_loser_memory_when_winner_arrives_with_the_tombstone() {
    // Arrange: the offline device holds only the reviewed variant; the other
    // device cleaned the pair and sends the canonical winner with the tombstone.
    let variant_id = ulid::Ulid::new();
    let mut stale = KnowledgeSet::new();
    let mut variant = StudyCard::new(create_vocab_card("祭り"));
    for _ in 0..3 {
        variant.apply_review(create_known_memory_state(), crate::domain::Rating::Good);
    }
    stale.study_cards.insert(variant_id, variant);

    let mut cleaned = KnowledgeSet::new();
    cleaned
        .study_cards
        .insert(ulid::Ulid::new(), StudyCard::new(create_vocab_card("祭")));
    cleaned
        .study_cards
        .insert(variant_id, StudyCard::new(create_vocab_card("祭り")));
    let report = cleaned.cleanup_word_identity();
    assert_eq!(report.groups_merged, 1);

    // Act
    stale.merge(&cleaned);

    // Assert
    assert_eq!(stale.study_cards().len(), 1);
    let winner = stale.study_cards().values().next().unwrap();
    assert!(matches!(winner.card(), Card::Vocabulary(v) if v.word().text() == "祭"));
    assert_eq!(winner.memory().reps(), 3);
    assert!(stale.deleted_cards().contains(&variant_id));
}

#[test]
fn cleanup_rebases_an_example_card_next_to_its_vocabulary_card() {
    // Arrange: the vocabulary card 祭 exists, so the example 祭り follows it.
    let mut set = KnowledgeSet::new();
    set.study_cards.insert(
        ulid::Ulid::new(),
        StudyCard::new(Card::Vocabulary(VocabularyCard::new(
            Question::new("祭".to_string()).unwrap(),
        ))),
    );
    set.study_cards.insert(
        ulid::Ulid::new(),
        StudyCard::new(Card::Example(ExampleCard::new("祭り", 7))),
    );

    // Act
    let report = set.cleanup_word_identity();

    // Assert
    assert_eq!(report.groups_merged, 0);
    assert_eq!(report.examples_rebased, 1);
    let example = set
        .study_cards()
        .values()
        .find(|sc| matches!(sc.card(), Card::Example(_)))
        .unwrap();
    assert!(
        matches!(example.card(), Card::Example(card) if card.word() == "祭" && card.sentence_id() == 7)
    );
}

/// Без словарной карты под каноном пример не ребазируется: иначе он
/// прицепился бы к слову, которого в колоде нет.
#[test]
fn cleanup_keeps_a_lone_example_card_as_typed() {
    // Arrange
    let mut set = KnowledgeSet::new();
    set.study_cards.insert(
        ulid::Ulid::new(),
        StudyCard::new(Card::Example(ExampleCard::new("祭り", 7))),
    );

    // Act
    let report = set.cleanup_word_identity();

    // Assert
    assert_eq!(report.examples_rebased, 0);
    assert!(report.removed.is_empty());
    let example = set.study_cards().values().next().unwrap();
    assert!(
        matches!(example.card(), Card::Example(card) if card.word() == "祭り" && card.sentence_id() == 7)
    );
}

#[test]
fn cleanup_resolves_duplicate_example_cards_by_key_and_sentence_id() {
    // Arrange: the family vocabulary card makes the examples merge.
    let mut set = KnowledgeSet::new();
    set.study_cards.insert(
        ulid::Ulid::new(),
        StudyCard::new(Card::Vocabulary(VocabularyCard::new(
            Question::new("祭".to_string()).unwrap(),
        ))),
    );
    let first = ulid::Ulid::new();
    let second = ulid::Ulid::new();
    set.study_cards.insert(
        first,
        StudyCard::new(Card::Example(ExampleCard::new("祭り", 7))),
    );
    set.study_cards.insert(
        second,
        StudyCard::new(Card::Example(ExampleCard::new("祭", 7))),
    );

    // Act
    let report = set.cleanup_word_identity();

    // Assert: the example under the family card's surface wins.
    assert_eq!(report.removed.len(), 1);
    let survivor = if set.study_cards().contains_key(&first) {
        first
    } else {
        second
    };
    assert!(set.deleted_cards().contains(&report.removed[0]));
    assert_eq!(
        set.study_cards().len(),
        2,
        "vocabulary card plus one example"
    );
    let example = set.study_cards().get(&survivor).unwrap();
    assert!(
        matches!(example.card(), Card::Example(card) if card.word() == "祭" && card.sentence_id() == 7)
    );
}

#[test]
fn deleting_a_companion_suppresses_its_key_variant_on_recreation() {
    real_dictionaries_or_skip!();

    // Arrange
    let mut ks = KnowledgeSet::new();
    let created = ks.create_companion_vocab_cards("祭", &NativeLanguage::Russian);
    let companion = created
        .iter()
        .find(|sc| matches!(sc.card(), Card::Vocabulary(v) if v.word().text() == "祭り"))
        .expect("祭 has the 祭り companion");
    let companion_id = *companion.card_id();
    ks.delete_card(companion_id).unwrap();

    // Act
    let again = ks.create_companion_vocab_cards("祭", &NativeLanguage::Russian);

    // Assert
    assert!(
        !again
            .iter()
            .any(|sc| matches!(sc.card(), Card::Vocabulary(v) if v.word().text() == "祭り")),
        "dismissed companion must stay suppressed by key"
    );
}

#[test]
fn bulk_import_rejects_variant_when_canonical_exists() {
    // Arrange
    let mut set = KnowledgeSet::new();
    set.begin_bulk_import();
    set.create_card(create_vocab_card("祭")).unwrap();

    // Act
    let variant = set.create_card(create_vocab_card("祭り"));
    let canonical_again = set.create_card(create_vocab_card("祭"));

    // Assert
    assert!(matches!(variant, Err(OrigaError::DuplicateCard { .. })));
    assert!(matches!(
        canonical_again,
        Err(OrigaError::DuplicateCard { .. })
    ));
    set.end_bulk_import();
}

#[test]
fn bulk_import_accepts_canonical_when_only_a_variant_exists() {
    // Arrange
    let mut set = KnowledgeSet::new();
    set.study_cards
        .insert(ulid::Ulid::new(), StudyCard::new(create_vocab_card("祭り")));
    set.begin_bulk_import();

    // Act
    let added = set.create_card(create_vocab_card("祭"));

    // Assert
    assert!(added.is_ok());
    set.end_bulk_import();
    assert_eq!(set.study_cards().len(), 2);
}

#[test]
fn cleanup_reports_unresolved_candidates_present_in_the_deck() {
    // Arrange
    let surface = crate::domain::WORD_CANDIDATES[0];
    let mut set = KnowledgeSet::new();
    set.study_cards.insert(
        ulid::Ulid::new(),
        StudyCard::new(create_vocab_card(surface)),
    );

    // Act
    let report = set.cleanup_word_identity();

    // Assert
    assert!(report.unresolved.iter().any(|word| word == surface));
}

#[test]
fn merge_merges_remote_example_duplicate_by_key_and_sentence_id() {
    fn device(reviews: usize) -> (KnowledgeSet, ulid::Ulid) {
        let mut set = KnowledgeSet::new();
        let id = ulid::Ulid::new();
        let mut card = StudyCard::new(Card::Example(ExampleCard::new("たべる", 7)));
        for _ in 0..reviews {
            card.apply_review(create_known_memory_state(), crate::domain::Rating::Good);
        }
        set.study_cards.insert(id, card);
        (set, id)
    }

    for (left_reviews, right_reviews) in [(1, 3), (3, 1)] {
        let (mut left, left_id) = device(left_reviews);
        let (right, right_id) = device(right_reviews);
        let loser = left_id.max(right_id);

        left.merge(&right);

        assert_eq!(left.study_cards().len(), 1);
        assert_eq!(
            left.study_cards().values().next().unwrap().memory().reps(),
            3
        );
        assert!(left.deleted_cards().contains(&loser));
    }
}

#[test]
fn merge_preserves_reviews_made_on_a_tombstoned_loser() {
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
fn merge_transfers_deferred_loser_reviews_when_winner_arrives_later() {
    // Arrange: local cleanup tombstoned the loser but the winner was removed;
    // the other device still holds both, with reviews on the loser.
    let loser_id = ulid::Ulid::new();
    let winner_id_old = ulid::Ulid::new();
    let mut local = KnowledgeSet::new();
    local
        .study_cards
        .insert(winner_id_old, StudyCard::new(create_vocab_card("祭")));
    local
        .study_cards
        .insert(loser_id, StudyCard::new(create_vocab_card("祭り")));
    assert_eq!(local.cleanup_word_identity().groups_merged, 1);
    local.delete_card(winner_id_old).unwrap();

    let mut remote = KnowledgeSet::new();
    remote
        .study_cards
        .insert(ulid::Ulid::new(), StudyCard::new(create_vocab_card("祭")));
    let mut reviewed = StudyCard::new(create_vocab_card("祭り"));
    for _ in 0..3 {
        reviewed.apply_review(create_known_memory_state(), crate::domain::Rating::Good);
    }
    remote.study_cards.insert(loser_id, reviewed);

    // Act
    local.merge(&remote);

    // Assert
    assert_eq!(local.study_cards().len(), 1);
    assert_eq!(
        local.study_cards().values().next().unwrap().memory().reps(),
        3
    );
}

#[test]
fn merge_does_not_transfer_reviews_of_a_manually_deleted_vocabulary_card() {
    let loser_id = ulid::Ulid::new();
    let mut local = KnowledgeSet::new();
    local
        .study_cards
        .insert(loser_id, StudyCard::new(create_vocab_card("祭り")));
    local.delete_card(loser_id).unwrap();

    let mut remote = KnowledgeSet::new();
    let mut reviewed = StudyCard::new(create_vocab_card("祭り"));
    for _ in 0..3 {
        reviewed.apply_review(create_known_memory_state(), crate::domain::Rating::Good);
    }
    remote.study_cards.insert(loser_id, reviewed);

    local.merge(&remote);

    assert!(local.study_cards().is_empty());
}

#[test]
fn merge_does_not_mistake_a_deleted_word_for_a_deleted_example() {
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
fn merge_manual_vocabulary_deletion_does_not_move_reviews_to_a_live_neighbour() {
    // Arrange: the deleting device keeps the canonical winner alive; the
    // manually removed variant arrives again with three offline reviews.
    let loser_id = ulid::Ulid::new();
    let winner_id = ulid::Ulid::new();
    let mut local = KnowledgeSet::new();
    local
        .study_cards
        .insert(winner_id, StudyCard::new(create_vocab_card("祭")));
    local
        .study_cards
        .insert(loser_id, StudyCard::new(create_vocab_card("祭り")));
    local.delete_card(loser_id).unwrap();

    let mut remote = KnowledgeSet::new();
    let mut reviewed = StudyCard::new(create_vocab_card("祭り"));
    for _ in 0..3 {
        reviewed.apply_review(create_known_memory_state(), crate::domain::Rating::Good);
    }
    remote.study_cards.insert(loser_id, reviewed);

    // Act
    local.merge(&remote);

    // Assert
    assert_eq!(local.get_card(winner_id).unwrap().memory().reps(), 0);
    assert!(!local.study_cards().contains_key(&loser_id));
}

#[test]
fn merge_manual_example_deletion_does_not_move_reviews_to_a_live_neighbour() {
    let loser_id = ulid::Ulid::new();
    let winner_id = ulid::Ulid::new();
    let mut local = KnowledgeSet::new();
    local.study_cards.insert(
        winner_id,
        StudyCard::new(Card::Example(ExampleCard::new("食べる", 7))),
    );
    local.study_cards.insert(
        loser_id,
        StudyCard::new(Card::Example(ExampleCard::new("たべる", 7))),
    );
    local.delete_card(loser_id).unwrap();

    let mut remote = KnowledgeSet::new();
    let mut reviewed = StudyCard::new(Card::Example(ExampleCard::new("たべる", 7)));
    for _ in 0..3 {
        reviewed.apply_review(create_known_memory_state(), crate::domain::Rating::Good);
    }
    remote.study_cards.insert(loser_id, reviewed);

    local.merge(&remote);

    assert_eq!(local.get_card(winner_id).unwrap().memory().reps(), 0);
    assert!(!local.study_cards().contains_key(&loser_id));
}

#[test]
fn merge_remote_word_deletion_suppresses_the_same_named_loser() {
    // Declared boundary: a word dismissed on one device suppresses reviews
    // of a same-named loser from another device.
    let loser_id = ulid::Ulid::new();
    let winner_id = ulid::Ulid::new();
    let mut local = KnowledgeSet::new();
    local
        .study_cards
        .insert(winner_id, StudyCard::new(create_vocab_card("祭")));
    let mut loser = StudyCard::new(create_vocab_card("祭り"));
    for _ in 0..3 {
        loser.apply_review(create_known_memory_state(), crate::domain::Rating::Good);
    }
    local.study_cards.insert(loser_id, loser);

    let mut remote = KnowledgeSet::new();
    remote.deleted_cards.insert(loser_id);
    remote.deleted_companion_words.insert("祭り".to_string());

    local.merge(&remote);

    assert_eq!(local.get_card(winner_id).unwrap().memory().reps(), 0);
    assert!(!local.study_cards().contains_key(&loser_id));
}

#[test]
fn merge_same_id_keeps_local_content_and_merges_reviews() {
    let id = ulid::Ulid::new();
    let mut local = KnowledgeSet::new();
    local
        .study_cards
        .insert(id, StudyCard::new(create_vocab_card("祭り")));
    let mut remote = KnowledgeSet::new();
    let mut reviewed = StudyCard::new(create_vocab_card("祭"));
    for _ in 0..3 {
        reviewed.apply_review(create_known_memory_state(), crate::domain::Rating::Good);
    }
    remote.study_cards.insert(id, reviewed);

    local.merge(&remote);

    let merged = local.get_card(id).unwrap();
    assert!(matches!(merged.card(), Card::Vocabulary(v) if v.word().text() == "祭り"));
    assert_eq!(merged.memory().reps(), 3);
}

#[test]
fn merge_never_moves_reviews_into_a_card_tombstoned_by_the_same_sync() {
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

#[test]
fn deferred_transfer_prefers_the_surviving_variant_over_a_tombstoned_canonical() {
    // Arrange: the pulling device already cleaned the group and keeps the
    // canonical winner. The stale device made reviews on the loser and then
    // manually deleted the canonical, so it arrives with a tombstone+marker.
    let loser_id = ulid::Ulid::new();
    let canonical_id = ulid::Ulid::new();
    let mut local = KnowledgeSet::new();
    local
        .study_cards
        .insert(canonical_id, StudyCard::new(create_vocab_card("食べる")));
    local
        .study_cards
        .insert(loser_id, StudyCard::new(create_vocab_card("たべる")));
    assert_eq!(local.cleanup_word_identity().groups_merged, 1);

    let mut stale = KnowledgeSet::new();
    stale
        .study_cards
        .insert(canonical_id, StudyCard::new(create_vocab_card("食べる")));
    stale.delete_card(canonical_id).unwrap();
    let mut reviewed = StudyCard::new(create_vocab_card("たべる"));
    for _ in 0..3 {
        reviewed.apply_review(create_known_memory_state(), crate::domain::Rating::Good);
    }
    stale.study_cards.insert(loser_id, reviewed);
    let survivor_id = ulid::Ulid::new();
    stale
        .study_cards
        .insert(survivor_id, StudyCard::new(create_vocab_card("食べました")));

    // Act
    local.merge(&stale);

    // Assert: reviews reach the variant that survives this sync.
    assert_eq!(local.get_card(survivor_id).unwrap().memory().reps(), 3);
    assert!(!local.study_cards().contains_key(&canonical_id));
}

#[test]
fn tombstone_batch_never_moves_reviews_into_a_card_it_deletes() {
    // Arrange: fixed ids make the user-deleted neighbour sort after the
    // reviewed loser; without the exclusion it would win the group first.
    let loser_id = ulid::Ulid::nil();
    let deleted_neighbour = ulid::Ulid::from_bytes([1; 16]);
    let survivor = ulid::Ulid::from_bytes([2; 16]);
    let mut local = KnowledgeSet::new();
    let mut reviewed = StudyCard::new(create_vocab_card("たべる"));
    for _ in 0..3 {
        reviewed.apply_review(create_known_memory_state(), crate::domain::Rating::Good);
    }
    local.study_cards.insert(loser_id, reviewed);
    local.study_cards.insert(
        deleted_neighbour,
        StudyCard::new(create_vocab_card("たべました")),
    );
    local
        .study_cards
        .insert(survivor, StudyCard::new(create_vocab_card("食べました")));
    local
        .deleted_companion_words
        .insert("たべました".to_string());

    let mut remote = KnowledgeSet::new();
    remote.deleted_cards.insert(loser_id);
    remote.deleted_cards.insert(deleted_neighbour);

    // Act
    local.merge(&remote);

    // Assert
    assert!(!local.study_cards().contains_key(&deleted_neighbour));
    assert_eq!(local.get_card(survivor).unwrap().memory().reps(), 3);
}
