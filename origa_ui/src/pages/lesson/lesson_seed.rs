use origa::domain::{LessonData, LessonRandomizer, NativeLanguage, refresh_phrase_views};
use origa::traits::UserRepository;

/// The seed of this lesson's hand, when the URL names one: `/lesson?seed=7`
/// builds the hand a test ordered. Without the parameter the seed is OS
/// entropy — the same build either way, only the input differs. A `u64`
/// in decimal; anything else means "not given".
pub(super) fn parse_lesson_seed(raw_query: &str) -> Option<u64> {
    raw_query
        .trim_start_matches('?')
        .split('&')
        .find_map(|pair| pair.strip_prefix("seed="))
        .and_then(|raw| raw.parse::<u64>().ok())
}

/// The randomizer of one lesson build: seeded by the page URL, or by
/// entropy when the URL names no seed.
pub(super) fn lesson_randomizer(raw_query: &str) -> LessonRandomizer {
    match parse_lesson_seed(raw_query) {
        Some(seed) => LessonRandomizer::from_seed(seed),
        None => LessonRandomizer::from_entropy(),
    }
}

/// Domain separator of the acquaintance stream (hand selection and
/// training rotation), mixed into the lesson seed so the stream is
/// separate from the lesson stream above: drawing the hand from the
/// lesson stream would shift every draw of `SelectCardsToLesson` and
/// silently break the catalog pins that name it. Changing this
/// constant re-pins the grammar documentation scenario (drift, then
/// re-pin per end2end/AGENTS.md «Fixed lesson hands»).
const ACQUAINTANCE_STREAM_DOMAIN: u64 = 0xacc0_a17a_0001;

/// Domain separator of the audio-front coin stream. Separate from the
/// acquaintance stream on purpose: how many coin flips an Effect
/// scheduling lands on is not part of the hand contract, and one
/// shared stream would tie the rotation order to the scheduler.
const COIN_STREAM_DOMAIN: u64 = 0xc011_0001_0002;

/// The acquaintance hand/rotation stream of one lesson build, derived
/// from the lesson seed (see [`ACQUAINTANCE_STREAM_DOMAIN`]).
pub(super) fn lesson_acquaintance_randomizer(raw_query: &str) -> LessonRandomizer {
    derived_randomizer(raw_query, ACQUAINTANCE_STREAM_DOMAIN)
}

/// The audio-front coin stream of one lesson build, derived from the
/// lesson seed (see [`COIN_STREAM_DOMAIN`]).
pub(super) fn lesson_coin_randomizer(raw_query: &str) -> LessonRandomizer {
    derived_randomizer(raw_query, COIN_STREAM_DOMAIN)
}

fn derived_randomizer(raw_query: &str, domain: u64) -> LessonRandomizer {
    match parse_lesson_seed(raw_query) {
        Some(seed) => LessonRandomizer::from_seed(seed ^ domain),
        None => LessonRandomizer::from_entropy(),
    }
}

/// The lesson route query, read once per lesson page.
pub(super) fn lesson_query() -> String {
    web_sys::window()
        .and_then(|w| w.location().search().ok())
        .unwrap_or_default()
}

/// Re-selects the review phrase views once their details are in the
/// cache, before the lesson is published — on the lesson's own
/// randomizer, so the seed still fixes the hand.
pub(super) async fn refresh_phrase_views_after_details<R: UserRepository>(
    repository: &R,
    lesson_data: &mut LessonData,
    native_language: NativeLanguage,
    randomizer: &mut LessonRandomizer,
) {
    let refreshed = match repository.get_current_user().await {
        Ok(Some(user)) => refresh_phrase_views(
            lesson_data,
            user.knowledge_set(),
            native_language,
            randomizer,
        ),
        _ => {
            tracing::debug!("phrase view refresh skipped: user unavailable");
            0
        },
    };
    tracing::debug!(views = refreshed, "phrase views refreshed");
}

#[cfg(test)]
mod tests {
    use super::{
        lesson_acquaintance_randomizer, lesson_coin_randomizer, lesson_randomizer,
        parse_lesson_seed,
    };
    use rand::RngCore;

    #[test]
    fn lesson_randomizer_follows_the_seed_of_the_query() {
        // Arrange
        let query = "?seed=42";

        // Act
        let first = lesson_randomizer(query).next_u64();
        let second = lesson_randomizer(query).next_u64();

        // Assert
        assert_eq!(first, second);
    }

    #[test]
    fn derived_streams_follow_the_seed_of_the_query() {
        // Arrange / Act / Assert: two builds of one seed derive the
        // same acquaintance and coin streams.
        assert_eq!(
            lesson_acquaintance_randomizer("?seed=42").next_u64(),
            lesson_acquaintance_randomizer("?seed=42").next_u64()
        );
        assert_eq!(
            lesson_coin_randomizer("?seed=42").next_u64(),
            lesson_coin_randomizer("?seed=42").next_u64()
        );
    }

    #[test]
    fn derived_streams_differ_from_each_other_and_from_the_lesson_stream() {
        // Arrange
        let query = "?seed=42";

        // Act
        let lesson = lesson_randomizer(query).next_u64();
        let acquaintance = lesson_acquaintance_randomizer(query).next_u64();
        let coin = lesson_coin_randomizer(query).next_u64();

        // Assert: three domains, three streams — the acquaintance hand
        // must not shift the lesson stream the catalog pins name.
        assert_ne!(lesson, acquaintance);
        assert_ne!(lesson, coin);
        assert_ne!(acquaintance, coin);
    }

    #[test]
    fn derived_streams_without_a_seed_draw_entropy() {
        // 64 random bits colliding is not a realistic outcome.
        assert_ne!(
            lesson_acquaintance_randomizer("").next_u64(),
            lesson_acquaintance_randomizer("").next_u64()
        );
        assert_ne!(
            lesson_coin_randomizer("").next_u64(),
            lesson_coin_randomizer("").next_u64()
        );
    }

    #[test]
    fn lesson_randomizer_without_a_seed_draws_entropy() {
        // 64 random bits colliding is not a realistic outcome.
        assert_ne!(
            lesson_randomizer("").next_u64(),
            lesson_randomizer("").next_u64()
        );
    }

    #[test]
    fn parse_lesson_seed_reads_a_decimal_seed() {
        // Arrange
        let query = "?seed=42";

        // Act
        let parsed = parse_lesson_seed(query);

        // Assert
        assert_eq!(parsed, Some(42));
    }

    #[test]
    fn parse_lesson_seed_finds_the_seed_among_other_params() {
        assert_eq!(parse_lesson_seed("?foo=1&seed=42&bar=2"), Some(42));
    }

    #[rstest::rstest]
    #[case::missing_param("?foo=1")]
    #[case::empty_value("?seed=")]
    #[case::not_a_number("?seed=seven")]
    #[case::negative("?seed=-1")]
    #[case::empty_query("")]
    fn parse_lesson_seed_unusable_input_means_not_given(#[case] query: &str) {
        assert_eq!(parse_lesson_seed(query), None);
    }
}

#[cfg(test)]
mod refresh_tests {
    use super::refresh_phrase_views_after_details;
    use origa::domain::{
        Card, LessonCard, LessonCardView, LessonData, LessonRandomizer, NativeLanguage, OrigaError,
        PhraseCard, User,
    };
    use origa::traits::UserRepository;
    use std::future::Future;
    use ulid::Ulid;

    /// A repository with no current user: the refresh has nothing to
    /// rebuild from, and must leave the hand alone.
    struct NoUser;

    impl UserRepository for NoUser {
        fn get_current_user(&self) -> impl Future<Output = Result<Option<User>, OrigaError>> {
            std::future::ready(Ok(None))
        }
        fn save(&self, _user: &User) -> impl Future<Output = Result<(), OrigaError>> {
            std::future::ready(Ok(()))
        }
        fn delete(&self, _user_id: Ulid) -> impl Future<Output = Result<(), OrigaError>> {
            std::future::ready(Ok(()))
        }
    }

    /// Covers the early exit only: with no current user the refresh has
    /// nothing to rebuild from, and the hand must come through untouched.
    /// The branch with a user (the actual view rebuild) needs the phrase
    /// cache and is not unit-tested here.
    #[tokio::test]
    async fn refresh_without_a_user_keeps_the_hand() {
        // Arrange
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

        // Act
        refresh_phrase_views_after_details(
            &NoUser,
            &mut lesson,
            NativeLanguage::Russian,
            &mut randomizer,
        )
        .await;

        // Assert
        assert_eq!(lesson.cards.len(), 1, "no user — the hand stays");
        assert_eq!(lesson.cards[0].1, hand, "no user — the card is untouched");
    }
}
