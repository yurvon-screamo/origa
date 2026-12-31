//! Shared helpers for the integration tests: the test database skip rule.

/// The database the integration tests run against, or `None` when the
/// variable is unset (the test skips, like the corpus tests do).
pub fn test_database_url() -> Option<String> {
    std::env::var("ORIGA_TEST_DATABASE_URL")
        .ok()
        .filter(|value| !value.is_empty())
}
