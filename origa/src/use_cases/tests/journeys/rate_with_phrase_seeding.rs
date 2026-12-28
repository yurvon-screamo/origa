//! Побочный эффект оценки слова: создание готовых фраз (uwuwu#3104,
//! UC-3104-3). Тот же фикстурный индекс фраз, что и `journeys/phrase.rs`:
//! индекс процесс-wide, тесты одного бинарника делят его.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};
use ulid::Ulid;

use crate::traits::UserRepository;

use crate::dictionary::phrase::{cache_phrase_details, init_phrase_index};
use crate::domain::{
    Card, CardType, NativeLanguage, PhraseCard, RateMode, Rating, User, ready_phrases_for_word,
};
use crate::domain::{Question, VocabularyCard, find_vocabulary_card_by_word};
use crate::use_cases::RateCardWithPhraseSeedingUseCase;
use crate::use_cases::tests::fixtures::InMemoryUserRepository;

static PHRASE_INIT: OnceLock<()> = OnceLock::new();

pub(super) fn phrase_id_hello() -> Ulid {
    Ulid::from_string("01KPJ5S3N1DRFFD236Z4EZ03HJ").expect("valid ULID")
}

pub(super) fn phrase_id_thanks() -> Ulid {
    Ulid::from_string("01KPJ5S3N1DRFFD236Z4EZ03HM").expect("valid ULID")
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

fn add_known_word(user: &mut User, word: &str) -> Ulid {
    let vocabulary = VocabularyCard::new(Question::new(word.to_string()).expect("question"));
    let study_card = user
        .create_card(Card::Vocabulary(vocabulary))
        .expect("card created");
    let card_id = *study_card.card_id();
    user.mark_card_as_known(card_id).expect("card marked known");
    card_id
}

pub(super) fn user_with_known(words: &[&str]) -> (User, Vec<Ulid>) {
    let mut user = User::new(
        "phrase-seed@example.com".to_string(),
        NativeLanguage::Russian,
        None,
    );
    let ids = words
        .iter()
        .map(|word| add_known_word(&mut user, word))
        .collect();
    (user, ids)
}

pub(super) fn phrase_ids(user: &User) -> Vec<Ulid> {
    let mut ids: Vec<Ulid> = user
        .knowledge_set()
        .study_cards()
        .values()
        .filter_map(|study_card| match study_card.card() {
            Card::Phrase(phrase_card) => Some(*phrase_card.phrase_id()),
            _ => None,
        })
        .collect();
    ids.sort();
    ids
}

#[tokio::test]
async fn rating_good_creates_ready_phrase_cards_and_saves_them() {
    setup();
    let (user, card_ids) = user_with_known(&["test", "hello", "thanks"]);
    let repo = InMemoryUserRepository::with_user(user);

    RateCardWithPhraseSeedingUseCase::new(&repo)
        .execute(
            card_ids[0],
            CardType::Vocabulary,
            RateMode::StandardLesson,
            Rating::Good,
            None,
        )
        .await
        .expect("rating with phrase seeding");

    let saved = repo.get_current_user().await.unwrap().unwrap();
    assert_eq!(
        phrase_ids(&saved),
        vec![phrase_id_hello(), phrase_id_thanks()]
    );
}

#[tokio::test]
async fn rating_again_creates_no_phrases() {
    setup();
    let (user, card_ids) = user_with_known(&["test", "hello"]);
    let repo = InMemoryUserRepository::with_user(user);

    RateCardWithPhraseSeedingUseCase::new(&repo)
        .execute(
            card_ids[0],
            CardType::Vocabulary,
            RateMode::StandardLesson,
            Rating::Again,
            None,
        )
        .await
        .expect("rating");

    let saved = repo.get_current_user().await.unwrap().unwrap();
    assert!(phrase_ids(&saved).is_empty());
}

#[tokio::test]
async fn phrase_with_unknown_grammar_rule_is_not_created() {
    setup();
    let (user, card_ids) = user_with_known(&["test", "bye"]);
    let repo = InMemoryUserRepository::with_user(user);

    RateCardWithPhraseSeedingUseCase::new(&repo)
        .execute(
            card_ids[0],
            CardType::Vocabulary,
            RateMode::StandardLesson,
            Rating::Good,
            None,
        )
        .await
        .expect("rating");

    let saved = repo.get_current_user().await.unwrap().unwrap();
    assert!(phrase_ids(&saved).is_empty(), "grammar rule is unknown");
}

#[tokio::test]
async fn phrase_with_existing_card_is_skipped_and_the_rest_are_created() {
    setup();
    let (mut user, card_ids) = user_with_known(&["test", "hello", "thanks"]);
    user.create_card(Card::Phrase(PhraseCard::new(phrase_id_hello())))
        .expect("existing phrase card");
    let repo = InMemoryUserRepository::with_user(user);

    RateCardWithPhraseSeedingUseCase::new(&repo)
        .execute(
            card_ids[0],
            CardType::Vocabulary,
            RateMode::StandardLesson,
            Rating::Good,
            None,
        )
        .await
        .expect("rating");

    let saved = repo.get_current_user().await.unwrap().unwrap();
    assert_eq!(
        phrase_ids(&saved),
        vec![phrase_id_hello(), phrase_id_thanks()]
    );
    assert_eq!(
        phrase_ids(&saved)
            .iter()
            .filter(|id| **id == phrase_id_hello())
            .count(),
        1,
        "no duplicate of the existing phrase card"
    );
}

/// Считает чтения пользователя: шаг фраз не должен читать колоду
/// для несловарной карточки (uwuwu#3104, ревью раунд 1, Common 1).
struct CountingReads {
    inner: InMemoryUserRepository,
    reads: AtomicUsize,
}

impl UserRepository for CountingReads {
    async fn get_current_user(&self) -> Result<Option<User>, crate::domain::OrigaError> {
        self.reads.fetch_add(1, Ordering::SeqCst);
        self.inner.get_current_user().await
    }
    async fn save(&self, user: &User) -> Result<(), crate::domain::OrigaError> {
        self.inner.save(user).await
    }
    async fn delete(&self, user_id: Ulid) -> Result<(), crate::domain::OrigaError> {
        self.inner.delete(user_id).await
    }
}

#[tokio::test]
async fn rating_a_non_vocabulary_card_creates_no_phrases() {
    setup();
    let (mut user, _) = user_with_known(&["test", "hello"]);
    let phrase = user
        .create_card(Card::Phrase(PhraseCard::new(phrase_id_thanks())))
        .expect("phrase card");
    let repo = InMemoryUserRepository::with_user(user);

    RateCardWithPhraseSeedingUseCase::new(&repo)
        .execute(
            *phrase.card_id(),
            CardType::Phrase,
            RateMode::PhraseReview,
            Rating::Good,
            None,
        )
        .await
        .expect("rating");

    let saved = repo.get_current_user().await.unwrap().unwrap();
    assert_eq!(phrase_ids(&saved), vec![phrase_id_thanks()]);
}

#[tokio::test]
async fn rating_a_non_vocabulary_card_does_not_read_the_user_for_phrases() {
    setup();
    let (mut user, _) = user_with_known(&["test", "hello"]);
    let phrase = user
        .create_card(Card::Phrase(PhraseCard::new(phrase_id_thanks())))
        .expect("phrase card");
    let repo = CountingReads {
        inner: InMemoryUserRepository::with_user(user),
        reads: AtomicUsize::new(0),
    };

    RateCardWithPhraseSeedingUseCase::new(&repo)
        .execute(
            *phrase.card_id(),
            CardType::Phrase,
            RateMode::PhraseReview,
            Rating::Good,
            None,
        )
        .await
        .expect("rating");

    // One read belongs to the rating itself; the phrase step must not
    // read the deck again for a non-vocabulary card.
    assert_eq!(repo.reads.load(Ordering::SeqCst), 1);
}

#[test]
fn ready_phrases_follow_the_known_card_threshold() {
    setup();
    let (mut user, _) = user_with_known(&["test"]);
    // `hello` is in the deck but new: below the known-card threshold.
    let new_hello = crate::use_cases::tests::fixtures::create_test_vocab_card("hello");
    user.create_card(new_hello).expect("card created");

    let study_cards = user.knowledge_set().study_cards();
    let empty = std::collections::HashSet::new();
    assert!(ready_phrases_for_word("test", study_cards, &empty).is_empty());

    user.mark_card_as_known(
        *find_vocabulary_card_by_word(study_cards, "hello")
            .unwrap()
            .0,
    )
    .expect("hello marked known");
    let study_cards = user.knowledge_set().study_cards();
    assert_eq!(
        ready_phrases_for_word("test", study_cards, &empty),
        vec![phrase_id_hello()]
    );
}
