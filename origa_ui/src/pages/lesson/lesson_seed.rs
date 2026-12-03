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

/// The lesson route query, read once per lesson page.
pub(super) fn lesson_query() -> String {
    web_sys::window()
        .and_then(|w| w.location().search().ok())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::parse_lesson_seed;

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
