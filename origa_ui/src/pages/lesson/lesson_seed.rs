use origa::domain::LessonRandomizer;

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
