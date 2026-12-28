//! Сборка урока после отбора карт (uwuwu#3104, UC-3104-4): выбор самого
//! лёгкого примера, чистка пропавших фраз, пересборка показов. Тот же
//! фикстурный индекс фраз, что и `journeys/phrase.rs`.

use std::collections::HashSet;
use std::sync::OnceLock;

use ulid::Ulid;

use crate::dictionary::phrase::{cache_phrase_details, init_phrase_index};
use crate::domain::NativeLanguage;
use crate::domain::Question;
use crate::domain::{
    Card, ExampleCandidate, LessonCard, LessonCardView, LessonData, LessonRandomizer, OrigaError,
    PhraseCard, User, VocabularyCard, count_unknown_words, deck_vocabulary_words,
    pick_easiest_example,
};
use crate::traits::{LessonContentSource, UserRepository};
use crate::use_cases::BuildLessonUseCase;
use crate::use_cases::tests::fixtures::InMemoryUserRepository;

static PHRASE_INIT: OnceLock<()> = OnceLock::new();

pub(super) fn phrase_id_hello() -> Ulid {
    Ulid::from_string("01KPJ5S3N1DRFFD236Z4EZ03HJ").expect("valid ULID")
}

fn init_test_phrases() {
    PHRASE_INIT.get_or_init(|| {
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
        init_phrase_index(index_json).expect("Failed to init phrase index");
        let chunk_json = r#"[
            {"i":"01KPJ5S3N1DRFFD236Z4EZ03HJ","x":"test hello","ru":"Privet mir","en":"Hello world"},
            {"i":"01KPJ5S3N1DRFFD236Z4EZ03HK","x":"test bye","ru":"Do svidaniya mir","en":"Goodbye world"},
            {"i":"01KPJ5S3N1DRFFD236Z4EZ03HN","x":"test morning","ru":"Dobroe utro","en":"Good morning"},
            {"i":"01KPJ5S3N1DRFFD236Z4EZ03HM","x":"test thanks"},
            {"i":"01KPJ5S3N1DRFFD236Z4EZ03HP","x":"test wa"},
            {"i":"01KPJ5S3N1DRFFD236Z4EZ03HQ","x":"hello extra1"},
            {"i":"01KPJ5S3N1DRFFD236Z4EZ03HR","x":"hello extra2"},
            {"i":"01KPJ5S3N1DRFFD236Z4EZ03HS","x":"alpha beta"}
        ]"#;
        cache_phrase_details(0, chunk_json).expect("Failed to cache phrase details");
    });
}

pub(super) fn setup() {
    crate::test_support::init_real_dictionaries();
    init_test_phrases();
}

/// Fake content source: sentence texts by id, phrase ids whose details
/// are known.
pub(super) struct FakeSource {
    pub(super) sentences: Vec<(u32, &'static str)>,
    pub(super) known_phrases: HashSet<Ulid>,
}

impl LessonContentSource for FakeSource {
    async fn example_sentence_text(&self, sentence_id: u32) -> Result<String, OrigaError> {
        self.sentences
            .iter()
            .find(|(id, _)| *id == sentence_id)
            .map(|(_, text)| text.to_string())
            .ok_or(OrigaError::CurrentUserNotExist)
    }

    async fn phrase_details_status(&self, ids: &[Ulid]) -> Vec<Result<(), OrigaError>> {
        ids.iter()
            .map(|id| {
                if self.known_phrases.contains(id) {
                    Ok(())
                } else {
                    Err(OrigaError::CurrentUserNotExist)
                }
            })
            .collect()
    }
}

fn ref_(sentence_id: u32, start: i32, end: i32) -> ExampleCandidate {
    ExampleCandidate {
        sentence_id,
        start,
        end,
    }
}

pub(super) fn user() -> User {
    User::new(
        "build-lesson@example.com".to_string(),
        NativeLanguage::Russian,
        None,
    )
}

fn premiere_slot(word: &str, sentence_id: u32) -> (Ulid, LessonCard) {
    let card_id = Ulid::new();
    let vocabulary = VocabularyCard::new(Question::new(word.to_string()).expect("question"));
    let card = Card::Vocabulary(vocabulary);
    (
        card_id,
        LessonCard::new(
            card_id,
            LessonCardView::Example {
                card,
                sentence_id,
                start: 0,
                end: 1,
                premiere: true,
                audio: false,
            },
            false,
        ),
    )
}

fn example_slot_id(lesson: &LessonData) -> u32 {
    lesson
        .cards
        .iter()
        .find_map(|(_, lesson_card)| match lesson_card.view() {
            LessonCardView::Example { sentence_id, .. } => Some(*sentence_id),
            _ => None,
        })
        .expect("example slot")
}

#[test]
fn unknown_words_are_counted_against_the_known_set() {
    crate::corpus::real_dictionaries_or_skip!();
    setup();
    let known = HashSet::from(["猫".to_string()]);
    assert_eq!(count_unknown_words("猫は魚を食べる", &known), 2);
    assert_eq!(count_unknown_words("猫は魚を食べる", &HashSet::new()), 3);
}

#[test]
fn worst_score_loses_to_any_candidate() {
    let bad = ExampleCandidate {
        sentence_id: 1,
        start: 0,
        end: 1,
    };
    let good = ExampleCandidate {
        sentence_id: 2,
        start: 0,
        end: 1,
    };
    // `usize::MAX` is the score of an untokenizable sentence.
    assert_eq!(
        pick_easiest_example(vec![(bad, usize::MAX), (good, 1)]).map(|c| c.sentence_id),
        Some(2)
    );
}

#[test]
fn tie_keeps_the_first_candidate() {
    let first = ExampleCandidate {
        sentence_id: 7,
        start: 0,
        end: 1,
    };
    let second = ExampleCandidate {
        sentence_id: 9,
        start: 0,
        end: 1,
    };
    assert_eq!(
        pick_easiest_example(vec![(first, 3), (second, 3)]).map(|c| c.sentence_id),
        Some(7)
    );
    assert_eq!(
        pick_easiest_example(Vec::new()).map(|c| c.sentence_id),
        None
    );
}

#[tokio::test]
async fn premiere_is_retargeted_to_the_easiest_sentence() {
    crate::corpus::real_dictionaries_or_skip!();
    setup();
    let repo = InMemoryUserRepository::with_user(user());
    let source = FakeSource {
        sentences: vec![(1, "私は水を飲む"), (2, "猫は魚を食べる")],
        known_phrases: HashSet::new(),
    };
    let mut lesson = LessonData {
        cards: vec![premiere_slot("猫", 1)],
        core_count: 0,
    };
    let refs = [ref_(1, 0, 1), ref_(2, 0, 1)];

    BuildLessonUseCase::new(&repo, &source)
        .retarget_premieres(&mut lesson, "猫", &refs, &HashSet::from(["猫".to_string()]))
        .await;

    assert_eq!(
        example_slot_id(&lesson),
        2,
        "the sentence with fewer unknown words wins"
    );
}

#[tokio::test]
async fn premiere_with_a_single_candidate_keeps_its_slot() {
    setup();
    let repo = InMemoryUserRepository::with_user(user());
    let source = FakeSource {
        sentences: vec![(1, "私は水を飲む"), (2, "猫は魚を食べる")],
        known_phrases: HashSet::new(),
    };
    let mut lesson = LessonData {
        cards: vec![premiere_slot("猫", 1)],
        core_count: 0,
    };

    BuildLessonUseCase::new(&repo, &source)
        .retarget_premieres(&mut lesson, "猫", &[ref_(2, 0, 1)], &HashSet::new())
        .await;

    assert_eq!(example_slot_id(&lesson), 1);
}

#[tokio::test]
async fn failed_candidate_text_skips_the_candidate() {
    setup();
    let repo = InMemoryUserRepository::with_user(user());
    let source = FakeSource {
        sentences: vec![(2, "猫は魚を食べる")],
        known_phrases: HashSet::new(),
    };
    let mut lesson = LessonData {
        cards: vec![premiere_slot("猫", 1)],
        core_count: 0,
    };

    BuildLessonUseCase::new(&repo, &source)
        .retarget_premieres(
            &mut lesson,
            "猫",
            &[ref_(1, 0, 1), ref_(2, 0, 1)],
            &HashSet::new(),
        )
        .await;

    assert_eq!(
        example_slot_id(&lesson),
        2,
        "the only readable candidate wins"
    );
}

#[tokio::test]
async fn permanently_missing_phrase_is_removed_from_lesson_and_deck() {
    setup();
    let missing = Ulid::new();
    let mut owner = user();
    owner
        .create_card(Card::Phrase(PhraseCard::new(missing)))
        .expect("phrase card");
    let kept = owner
        .create_card(Card::Phrase(PhraseCard::new(phrase_id_hello())))
        .expect("phrase card");
    let repo = InMemoryUserRepository::with_user(owner);
    let source = FakeSource {
        sentences: Vec::new(),
        known_phrases: HashSet::from([phrase_id_hello()]),
    };
    let mut lesson = LessonData {
        cards: vec![
            (
                missing,
                LessonCard::new(
                    missing,
                    LessonCardView::Normal(Card::Phrase(PhraseCard::new(missing))),
                    false,
                ),
            ),
            (
                *kept.card_id(),
                LessonCard::new(
                    *kept.card_id(),
                    LessonCardView::Normal(Card::Phrase(PhraseCard::new(phrase_id_hello()))),
                    false,
                ),
            ),
        ],
        core_count: 0,
    };

    let removed = BuildLessonUseCase::new(&repo, &source)
        .drop_permanently_missing_phrases(&mut lesson)
        .await;

    assert_eq!(removed, 1);
    assert_eq!(lesson.cards.len(), 1);
    let saved = repo.get_current_user().await.unwrap().unwrap();
    assert_eq!(saved.knowledge_set().study_cards().len(), 1);
    assert!(
        saved
            .knowledge_set()
            .study_cards()
            .contains_key(kept.card_id())
    );
}

#[tokio::test]
async fn loaded_phrase_details_remove_nothing() {
    setup();
    let mut owner = user();
    let kept = owner
        .create_card(Card::Phrase(PhraseCard::new(phrase_id_hello())))
        .expect("phrase card");
    let repo = InMemoryUserRepository::with_user(owner);
    let source = FakeSource {
        sentences: Vec::new(),
        known_phrases: HashSet::from([phrase_id_hello()]),
    };
    let mut lesson = LessonData {
        cards: vec![(
            *kept.card_id(),
            LessonCard::new(
                *kept.card_id(),
                LessonCardView::Normal(Card::Phrase(PhraseCard::new(phrase_id_hello()))),
                false,
            ),
        )],
        core_count: 0,
    };

    let removed = BuildLessonUseCase::new(&repo, &source)
        .drop_permanently_missing_phrases(&mut lesson)
        .await;

    assert_eq!(removed, 0);
    assert_eq!(lesson.cards.len(), 1);
    let saved = repo.get_current_user().await.unwrap().unwrap();
    assert_eq!(saved.knowledge_set().study_cards().len(), 1);
}

#[test]
fn deck_vocabulary_words_lists_every_vocabulary_card() {
    let mut owner = user();
    owner
        .create_card(Card::Vocabulary(VocabularyCard::new(
            Question::new("猫".to_string()).unwrap(),
        )))
        .unwrap();
    let words = deck_vocabulary_words(owner.knowledge_set().study_cards());
    assert_eq!(words, HashSet::from(["猫".to_string()]));
}

/// A repository with no current user: the phrase view refresh has nothing
/// to rebuild from and must leave the hand alone.
#[tokio::test]
async fn refresh_without_a_user_keeps_the_hand() {
    struct NoUser;

    impl UserRepository for NoUser {
        async fn get_current_user(&self) -> Result<Option<User>, OrigaError> {
            Ok(None)
        }
        async fn save(&self, _user: &User) -> Result<(), OrigaError> {
            Ok(())
        }
        async fn delete(&self, _user_id: Ulid) -> Result<(), OrigaError> {
            Ok(())
        }
    }

    let card_id = Ulid::new();
    let hand = LessonCard::new(
        card_id,
        LessonCardView::Normal(Card::Phrase(PhraseCard::new(card_id))),
        false,
    );
    let mut lesson = LessonData {
        cards: vec![(card_id, hand.clone())],
        core_count: 1,
    };
    let mut randomizer = LessonRandomizer::from_seed(7);
    let source = FakeSource {
        sentences: Vec::new(),
        known_phrases: HashSet::new(),
    };

    BuildLessonUseCase::new(&NoUser, &source)
        .refresh_phrase_views(&mut lesson, NativeLanguage::Russian, &mut randomizer)
        .await;

    assert_eq!(lesson.cards.len(), 1, "no user — the hand stays");
    assert_eq!(lesson.cards[0].1, hand, "no user — the card is untouched");
}

#[test]
fn unknown_words_match_on_base_or_surface_form() {
    crate::corpus::real_dictionaries_or_skip!();
    setup();
    // ご飯を食べた tokenizes to ご飯 (base 御飯) and 食べ (base 食べる):
    // each vocabulary token matches the deck by its surface form
    // (ご飯, 食べ) or by its base form (御飯, 食べる), and by neither
    // when only one of the two forms of one token is known.
    let by_surface = HashSet::from(["ご飯".to_string(), "食べ".to_string()]);
    assert_eq!(count_unknown_words("ご飯を食べた", &by_surface), 0);
    let by_base = HashSet::from(["御飯".to_string(), "食べる".to_string()]);
    assert_eq!(count_unknown_words("ご飯を食べた", &by_base), 0);
    let only_grains = HashSet::from(["ご飯".to_string()]);
    assert_eq!(count_unknown_words("ご飯を食べた", &only_grains), 1);
}
