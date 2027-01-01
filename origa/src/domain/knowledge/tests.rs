use super::lesson_builder::MAX_LESSON_SIZE;
use super::*;
use crate::domain::DailyBudget;
use crate::domain::JapaneseLevel;
use crate::domain::JlptContent;
use crate::domain::NativeLanguage;
use crate::domain::memory::{KNOWN_CARD_STABILITY_THRESHOLD, MemoryState};
use crate::domain::value_objects::Question;
#[allow(unused_imports, wildcard_imports)]
use self::part_a::*;
#[allow(unused_imports, wildcard_imports)]
use self::part_b::*;
#[allow(unused_imports)]
mod part_b;

#[allow(unused_imports)]
mod part_a;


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
        NativeLanguage::Russian,
        NewCardPolicy::Inject,
        &mut LessonRandomizer::from_seed(42),
    );
    assert!(result.contains_key(&card_id));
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











mod deleted_companion_words {
    use super::*;
    use crate::domain::{RateMode, Rating};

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
fn bulk_import_rejects_the_canonical_when_only_a_variant_exists() {
    // Arrange
    let mut set = KnowledgeSet::new();
    set.study_cards
        .insert(ulid::Ulid::new(), StudyCard::new(create_vocab_card("祭り")));
    set.begin_bulk_import();

    // Act
    let added = set.create_card(create_vocab_card("祭"));

    // Assert
    assert!(matches!(added, Err(OrigaError::DuplicateCard { .. })));
    set.end_bulk_import();
    assert_eq!(set.study_cards().len(), 1);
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


