//! Determinism of the lesson build (UC-1854-1, UC-1854-2): every cut and
//! every draw of a seeded hand must follow the data, not the map walk.
//!
//! Split out of `tests.rs`: the module grew past its readable size.

use std::collections::HashSet;

use chrono::Utc;
use rand::SeedableRng;
use rand::rngs::StdRng;
use ulid::Ulid;

use super::tests::{
    ensure_test_phrase_index, hand_shape, lesson_card_for, phrase_card, seeded_lesson, vocab_card,
};
use super::*;
use crate::corpus::real_dictionaries_or_skip;
use crate::domain::knowledge::{
    CounterCard, ExampleCard, GrammarRuleCard, KanjiCard, LessonCardView,
};

// --- Determinism of the unordered passes (UC-1854-2) ---
//
// Every pass that cuts a set by a key must not follow the map walk: the
// fixtures below build one knowledge set twice, in two insertion orders,
// and demand the same answer. A pass back on the map walk passes one
// map only by luck, so the assertions name the expected cards outright.

/// Twenty high-difficulty candidates with one review date.
fn padding_candidates(reversed: bool) -> KnowledgeSet {
    use crate::domain::memory::{Difficulty, MemoryState, Stability};

    let mut ks = KnowledgeSet::new();
    let date = Utc::now() - chrono::Duration::days(1);
    let mut ids: Vec<u128> = (0..20u128).map(|i| 4_000 + i).collect();
    if reversed {
        ids.reverse();
    }
    for id in ids {
        let card_id = Ulid::from(id);
        ks.study_cards
            .insert(card_id, StudyCard::new(vocab_card("word")));
        ks.study_cards_mut_for_test()
            .get_mut(&card_id)
            .unwrap()
            .seed_first_review(MemoryState::new(
                Stability::new(5.0).unwrap(),
                Difficulty::new(7.5).unwrap(),
                date,
            ));
    }
    ks
}

#[test]
fn padding_candidates_keep_the_same_cards_whatever_the_insertion_order() {
    // Arrange: thirteen cards are already picked, two padding slots open.
    let now = Utc::now();
    let selected: HashSet<Ulid> = (0..13u128).map(|i| Ulid::from(9_000 + i)).collect();
    let forward = padding_candidates(false);
    let backward = padding_candidates(true);

    // Act
    let pick = |ks: &KnowledgeSet| -> Vec<Ulid> {
        let all: Vec<(&Ulid, &StudyCard)> = ks.study_cards().iter().collect();
        super::selection::collect_padding(&all, &selected, now)
            .into_iter()
            .map(|(id, _)| *id)
            .collect()
    };
    let first = pick(&forward);
    let second = pick(&backward);

    // Assert
    assert_eq!(first.len(), 2, "two padding slots are open");
    assert_eq!(first, second, "the same cards whatever the map walk");
    assert_eq!(
        first,
        vec![Ulid::from(4_000u128), Ulid::from(4_001u128)],
        "equal dates fall back to the earliest card ids"
    );
}

/// Five active ghosts whose window opened at one instant.
fn ghost_cards(reversed: bool) -> KnowledgeSet {
    use crate::domain::memory::{Difficulty, GhostRung, GhostState, MemoryState, Stability};

    let mut ks = KnowledgeSet::new();
    let now = Utc::now();
    let mut ids: Vec<u128> = (0..5u128).map(|i| 5_000 + i).collect();
    if reversed {
        ids.reverse();
    }
    for id in ids {
        let card_id = Ulid::from(id);
        ks.study_cards
            .insert(card_id, StudyCard::new(vocab_card("ghost")));
        let card = ks.study_cards_mut_for_test().get_mut(&card_id).unwrap();
        card.seed_first_review(MemoryState::new(
            Stability::new(5.0).unwrap(),
            Difficulty::new(5.0).unwrap(),
            now - chrono::Duration::hours(1),
        ));
        card.memory_history_mut_for_test()
            .set_ghost_for_test(Some(GhostState::active(
                GhostRung::First,
                now - chrono::Duration::hours(1),
                now - chrono::Duration::hours(2),
            )));
    }
    ks
}

#[test]
fn ghost_hand_keeps_the_same_order_whatever_the_insertion_order() {
    // Arrange
    let now = Utc::now();
    let forward = ghost_cards(false);
    let backward = ghost_cards(true);

    // Act
    let pick = |ks: &KnowledgeSet| -> Vec<Ulid> {
        let all: Vec<(&Ulid, &StudyCard)> = ks.study_cards().iter().collect();
        super::selection::collect_ghost_hand(&all, &[], &HashSet::new(), now)
            .into_iter()
            .map(|(id, _)| *id)
            .collect()
    };
    let first = pick(&forward);
    let second = pick(&backward);

    // Assert
    assert_eq!(first.len(), 5, "fixture sanity: every ghost is in the hand");
    assert_eq!(first, second, "the same hand whatever the map walk");
    let mut sorted = first.clone();
    sorted.sort();
    assert_eq!(first, sorted, "equal windows are ordered by the card id");
}

/// Three due example cards with one review date.
fn due_examples(reversed: bool) -> KnowledgeSet {
    use crate::domain::memory::{Difficulty, MemoryState, Stability};

    let mut ks = KnowledgeSet::new();
    let date = Utc::now() - chrono::Duration::days(1);
    let mut items: Vec<(u128, &str, u32)> = vec![
        (6_000, "祭り", 1),
        (6_001, "祭", 2),
        (6_002, "夏", 3),
        (6_003, "秋", 4),
        (6_004, "冬", 5),
        (6_005, "春", 6),
        (6_006, "空", 7),
    ];
    if reversed {
        items.reverse();
    }
    for (id, word, sentence) in items {
        let card_id = Ulid::from(id);
        ks.study_cards.insert(
            card_id,
            StudyCard::new(Card::Example(ExampleCard::new(word, sentence))),
        );
        ks.study_cards_mut_for_test()
            .get_mut(&card_id)
            .unwrap()
            .seed_first_review(MemoryState::new(
                Stability::new(5.0).unwrap(),
                Difficulty::new(5.0).unwrap(),
                date,
            ));
    }
    ks
}

#[test]
fn due_example_cards_keep_the_same_order_whatever_the_insertion_order() {
    // Arrange
    let now = Utc::now();
    let forward = due_examples(false);
    let backward = due_examples(true);

    // Act
    let mix = |ks: &KnowledgeSet| -> Vec<Ulid> {
        let core = Ulid::from(6_999u128);
        let lesson = LessonData {
            cards: vec![(core, lesson_card_for(vocab_card("bye")))],
            core_count: 1,
        };
        let mixed = crate::domain::knowledge::example_companions::mix_due_example_cards(
            lesson,
            ks,
            now,
            &mut StdRng::seed_from_u64(7),
        );
        mixed.cards.iter().skip(1).map(|(id, _)| *id).collect()
    };
    let first = mix(&forward);
    let second = mix(&backward);

    // Assert: the cap keeps the three earliest ids, and each card is
    // inserted at the core end — the result reads newest-inserted first.
    assert_eq!(first.len(), 3, "the cap keeps three due examples");
    assert_eq!(first, second, "the same mix whatever the map walk");
    assert_eq!(
        first,
        (6_000u128..6_003).rev().map(Ulid::from).collect::<Vec<_>>(),
        "equal dates fall back to the earliest card ids"
    );
}

// --- The randomizer of the whole build (UC-1854-1) ---
//
// "One randomizer per lesson build": every draw of a seeded build must
// come from the passed randomizer. The fixture below reaches the draws
// `hard_vocab_set` does not — a due kanji view, a due phrase view with
// its details, a known grammar view, the audio flag of due examples —
// so a build that samples `rand::rng()` somewhere shows a different hand
// under the same seed.

/// The corpus phrases of the test index the mixed hand uses. The first
/// three are detailed by the journeys fixture too (chunk 0), so this test
/// installs the SAME texts for them: whichever chunk the lookup wins, the
/// view is equal. The last two belong to this test only — the listen card
/// needs several foreign answers to draw its distractors from.
const MIXED_PHRASES: [(&str, &str, &str, &str); 5] = [
    (
        "01KPJ5S3N1DRFFD236Z4EZ03HK",
        "test bye",
        "Do svidaniya mir",
        "Goodbye world",
    ),
    (
        "01KPJ5S3N1DRFFD236Z4EZ03HN",
        "test morning",
        "Dobroe utro",
        "Good morning",
    ),
    (
        "01KPJ5S3N1DRFFD236Z4EZ03HJ",
        "test hello",
        "Privet mir",
        "Hello world",
    ),
    (
        "01KPJ5S3N1DRFFD236Z4EZ03HX",
        "bye x4",
        "Совсем другая фраза",
        "A different phrase",
    ),
    (
        "01KPJ5S3N1DRFFD236Z4EZ03HT",
        "w1 x1",
        "Третья фраза",
        "A third phrase",
    ),
];

fn install_mixed_phrase_details() {
    let entries: Vec<String> = MIXED_PHRASES
        .iter()
        .map(|(id, text, ru, en)| format!(r#"{{"i":"{id}","x":"{text}","ru":"{ru}","en":"{en}"}}"#))
        .collect();
    let json = format!("[{}]", entries.join(","));
    crate::dictionary::phrase::cache_phrase_details(9_200, &json).expect("install phrase details");
}

/// Two refs per word: the companion pass draws a sentence and a gap from
/// this index, so one ref would make both draws constant.
const MIXED_EXAMPLE_INDEX: &str = r#"{
    "v": 1, "h": "mixed", "s": 8,
    "words": {
        "読む": {"refs": [[0, 0, 3], [1, 0, 4]]},
        "食べる": {"refs": [[0, 0, 5], [1, 0, 6]]}
    }
}"#;

fn seed_state(
    ks: &mut KnowledgeSet,
    id: Ulid,
    stability: f64,
    difficulty: f64,
    date: DateTime<Utc>,
) {
    use crate::domain::memory::{Difficulty, MemoryState, Stability};

    ks.study_cards_mut_for_test()
        .get_mut(&id)
        .unwrap()
        .seed_first_review(MemoryState::new(
            Stability::new(stability).unwrap(),
            Difficulty::new(difficulty).unwrap(),
            date,
        ));
}

/// A hand with every draw of a review lesson: due vocabulary (one word per
/// phrase anchor), due kanji, a known grammar rule, due phrases with
/// details, a due counter with registry bindings, due examples, a favorite
/// due example, in-progress verbs (the grammar quiz draws its word from
/// them) and a word with example refs (the companion pass).
fn mixed_hand_set(reversed: bool) -> KnowledgeSet {
    let mut ks = KnowledgeSet::new();
    let due = Utc::now() - chrono::Duration::days(2);
    crate::dictionary::counters::tests::init_test_counters();

    let mut cards: Vec<(u128, Card, f64, f64)> = Vec::new();
    for (position, word) in [
        "今年",
        "夏",
        "海",
        "分かる",
        "読む",
        "bye",
        "test",
        "hello",
        "morning",
    ]
    .iter()
    .enumerate()
    {
        cards.push((10_000 + position as u128, vocab_card(word), 5.0, 7.5));
    }
    for (position, kanji) in ["年", "夏", "海", "分"].iter().enumerate() {
        cards.push((
            11_000 + position as u128,
            Card::Kanji(KanjiCard::new_test(kanji.to_string())),
            5.0,
            7.5,
        ));
    }
    cards.push((
        12_000,
        Card::Grammar(GrammarRuleCard::new_test_with_id(
            Ulid::from_string("01G00000000000000024000000").unwrap(),
        )),
        5.0,
        7.5,
    ));
    // Four in-progress verbs: the grammar quiz draws its word from the
    // known-or-in-progress pool, and one word would make the draw constant.
    for (position, word) in ["食べる", "見る", "書く", "行く"].iter().enumerate() {
        cards.push((13_000 + position as u128, vocab_card(word), 5.0, 5.0));
    }
    for (position, (phrase_id, _, _, _)) in MIXED_PHRASES.iter().enumerate() {
        cards.push((
            14_000 + position as u128,
            phrase_card(Ulid::from_string(phrase_id).unwrap()),
            5.0,
            5.0,
        ));
    }
    for (position, word) in ["夏", "海"].iter().enumerate() {
        cards.push((
            15_000 + position as u128,
            Card::Example(ExampleCard::new(*word, position as u32 + 1)),
            5.0,
            5.0,
        ));
    }
    // A favorite due example enters the core through the favorites pass,
    // which builds its view with `apply_view` — the other example-brand
    // draw of the build.
    cards.push((15_100, Card::Example(ExampleCard::new("夏", 3)), 5.0, 5.0));

    let mut counter = CounterCard::new("本");
    counter.ensure_registry_bindings();
    cards.push((16_000, Card::Counter(counter), 5.0, 7.5));

    if reversed {
        cards.reverse();
    }
    for (id, card, stability, difficulty) in cards {
        let card_id = Ulid::from(id);
        ks.study_cards.insert(card_id, StudyCard::new(card));
        seed_state(&mut ks, card_id, stability, difficulty, due);
    }
    ks.study_cards_mut_for_test()
        .get_mut(&Ulid::from(15_100u128))
        .unwrap()
        .toggle_favorite();
    ks
}

/// The name of a view kind, for the fixture sanity line.
fn view_name(view: &LessonCardView) -> &'static str {
    match view {
        LessonCardView::Normal(_) => "normal",
        LessonCardView::Quiz(_) => "quiz",
        LessonCardView::KanjiMeaning(_) => "kanji-meaning",
        LessonCardView::KanjiWordReading(_) => "kanji-word-reading",
        LessonCardView::KanjiWriting(_) => "kanji-writing",
        LessonCardView::YesNo(_) => "yes-no",
        LessonCardView::AudioRecall(_) => "audio-recall",
        LessonCardView::Reversed(_) => "reversed",
        LessonCardView::GrammarMutated { .. } => "grammar-mutated",
        LessonCardView::PhraseListen { .. } => "phrase-listen",
        LessonCardView::Example { premiere: true, .. } => "example-companion",
        LessonCardView::Example { .. } => "example",
        LessonCardView::CounterBindings { .. } => "counter-bindings",
        LessonCardView::GrammarQuiz(_) => "grammar-quiz",
    }
}

/// Clears the process-wide example index when the test leaves, even on a
/// failed assertion. Declared after the lock guard, so it drops while the
/// lock is still held.
struct ExampleIndexReset;

impl Drop for ExampleIndexReset {
    fn drop(&mut self) {
        crate::dictionary::example::reset_example_index_for_test();
    }
}

#[test]
fn a_mixed_seeded_hand_stays_the_same_for_the_same_seed() {
    // Arrange: every review draw of the build is reachable here. The test
    // holds the example-index lock for its whole body — the index and the
    // phrase details are process-global, and a neighbour that swaps them
    // between the two builds would fake a drift.
    real_dictionaries_or_skip!();
    let _example_guard = crate::dictionary::example::EXAMPLE_INDEX_TEST_LOCK
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    crate::dictionary::example::reset_example_index_for_test();
    crate::dictionary::example::init_example_index(MIXED_EXAMPLE_INDEX)
        .expect("install example index");
    // The reset owns the exit: a failed assertion below must not leave
    // the index installed for the neighbours.
    let _example_index_reset = ExampleIndexReset;
    ensure_test_phrase_index();
    install_mixed_phrase_details();
    let forward = mixed_hand_set(false);
    let backward = mixed_hand_set(true);

    // Act + Assert
    let mut seen: HashSet<&'static str> = HashSet::new();
    for seed in [1u64, 2, 3, 5, 8, 13, 21, 34] {
        let first = seeded_lesson(&forward, seed);
        let again = seeded_lesson(&forward, seed);
        assert_eq!(
            hand_shape(&first),
            hand_shape(&again),
            "seed {seed}: the same set, the same hand"
        );
        let reordered = seeded_lesson(&backward, seed);
        assert_eq!(
            hand_shape(&first),
            hand_shape(&reordered),
            "seed {seed}: the insertion order must not change the hand"
        );
        for (_, card) in &first.cards {
            seen.insert(view_name(card.view()));
        }
    }
    // Fixture sanity: the draws under test are really reached.
    for kind in [
        "grammar-quiz",
        "phrase-listen",
        "counter-bindings",
        "example",
        "example-companion",
    ] {
        assert!(
            seen.contains(kind),
            "fixture sanity: a {kind} view is drawn, saw {seen:?}"
        );
    }
}

/// Two new vocabulary cards and one new card of each minor type: the
/// three slots leave one to the minor-priority tie (equal remainders of
/// kanji and grammar), which the slot allocator breaks by a shuffle.
fn new_cards_set(reversed: bool) -> KnowledgeSet {
    let mut ks = KnowledgeSet::new();
    let mut cards: Vec<(u128, Card)> = vec![
        (20_000, vocab_card("今年")),
        (20_001, vocab_card("夏")),
        (21_000, Card::Kanji(KanjiCard::new_test("海".to_string()))),
        (
            22_000,
            Card::Grammar(GrammarRuleCard::new_test_with_id(
                Ulid::from_string("01G00000000000000024000000").unwrap(),
            )),
        ),
    ];
    if reversed {
        cards.reverse();
    }
    for (id, card) in cards {
        ks.study_cards.insert(Ulid::from(id), StudyCard::new(card));
    }
    ks
}

#[test]
fn the_minor_slot_of_a_new_card_group_keeps_its_type_for_the_same_seed() {
    // Arrange: three slots, two always go to vocabulary; the last one is
    // a tie between kanji and grammar, broken by the passed randomizer.
    // Ten seeds: a source that ignores the seed picks the tie afresh on
    // every call, and one disagreement fails the test.
    let forward = new_cards_set(false);
    let backward = new_cards_set(true);

    // Act + Assert
    let mut to_kanji = 0;
    let mut to_grammar = 0;
    for seed in 0u64..10 {
        let pick = |ks: &KnowledgeSet| -> Vec<Ulid> {
            let all: Vec<(&Ulid, &StudyCard)> = ks.study_cards().iter().collect();
            let mut picks: Vec<Ulid> = super::distribute_new_cards(
                all,
                &JlptContent::new(),
                3,
                &mut LessonRandomizer::from_seed(seed),
            )
            .into_iter()
            .map(|(id, _)| *id)
            .collect();
            picks.sort();
            picks
        };
        let first = pick(&forward);
        assert_eq!(
            first,
            pick(&backward),
            "seed {seed}: the insertion order must not change the slots"
        );
        if first.contains(&Ulid::from(21_000u128)) {
            to_kanji += 1;
        } else {
            to_grammar += 1;
        }
    }
    // Fixture sanity: the tie is really drawn both ways — a fixture that
    // stopped producing one of the outcomes would pass silently.
    assert!(
        to_kanji > 0 && to_grammar > 0,
        "fixture sanity: the tie goes both ways (kanji {to_kanji}, grammar {to_grammar})"
    );
}
