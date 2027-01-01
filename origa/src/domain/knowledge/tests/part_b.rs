//! Part of `tests.rs`, extracted without behavior change (uwuwu#3493).

use super::*;

pub(super) fn ensure_test_phrase_index() {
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
/// Counts phrase study cards present in a lesson, split by core (interleaved)
/// vs tail. Core phrases sit at indices `< core_count`; tail phrases follow.
pub(super) fn count_phrases(result: &LessonData) -> (usize, usize) {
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
pub(super) fn cards_to_lesson_includes_high_difficulty_cards() {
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
        NativeLanguage::Russian,
        NewCardPolicy::Inject,
        &mut LessonRandomizer::from_seed(42),
    );

    assert!(result.contains_key(study1.card_id()));
}
#[test]
pub(super) fn merge_stats_recalculated_from_actual() {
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
pub(super) fn recalculate_daily_stats_preserves_new_cards_on_delete_card() {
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
pub(super) fn new_cards_unknown_level_go_last() {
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
pub(super) fn new_cards_interleave_handles_missing_type() {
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
pub(super) fn phrase_does_not_increment_new_cards_studied() {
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
pub(super) fn phrase_excluded_from_stats() {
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
pub(super) fn lesson_size_respects_max_limit() {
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
pub(super) fn favorite_card_appears_once_when_due_high_difficulty() {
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
pub(super) fn favorite_card_appears_once_when_new() {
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
pub(super) fn favorite_card_appears_once_when_due_known() {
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
#[test]
pub(super) fn bulk_import_delete_defers_stats_recalc_to_end_of_batch() {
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
pub(super) fn mark_card_as_known_on_known_card_refreshes_stamp_only() {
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
pub(super) fn decode_external_seed_file() {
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
pub(super) fn merge_transfers_loser_memory_when_winner_arrives_with_the_tombstone() {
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
pub(super) fn merge_merges_remote_example_duplicate_by_key_and_sentence_id() {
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
pub(super) fn merge_transfers_deferred_loser_reviews_when_winner_arrives_later() {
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
pub(super) fn deferred_transfer_prefers_the_surviving_variant_over_a_tombstoned_canonical() {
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
pub(super) fn tombstone_batch_never_moves_reviews_into_a_card_it_deletes() {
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
