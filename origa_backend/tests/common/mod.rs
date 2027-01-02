//! Shared helpers for the integration tests: the test database skip rule.

/// The database the integration tests run against, or `None` when the
/// variable is unset (the test skips, like the corpus tests do).
pub fn test_database_url() -> Option<String> {
    std::env::var("ORIGA_TEST_DATABASE_URL")
        .ok()
        .filter(|value| !value.is_empty())
}

/// Password login against a mock TrailBase, as the hermetic flows need
/// it (the production client carries no password login since the
/// application owns sign-in, task origa#3581).
pub async fn login_pair(
    trailbase: &origa_backend::trailbase::TrailBase,
    email: &str,
    password: &str,
) -> origa_backend::trailbase::Session {
    let value = trailbase
        .request_json(
            reqwest::Method::POST,
            "/api/auth/v1/login",
            None,
            None,
            Some(serde_json::json!({ "email": email, "password": password })),
        )
        .await
        .unwrap_or_else(|e| panic!("mock login: {e}"));
    let auth_token = value
        .get("auth_token")
        .and_then(serde_json::Value::as_str)
        .unwrap_or_else(|| panic!("mock login token: {value}"))
        .to_string();
    let claims = origa_backend::trailbase::jwt::JwtClaims::decode(&auth_token)
        .unwrap_or_else(|e| panic!("mock login claims: {e}"));
    origa_backend::trailbase::Session {
        auth_token,
        refresh_token: value
            .get("refresh_token")
            .and_then(serde_json::Value::as_str)
            .map(str::to_string),
        claims,
    }
}

/// Whether a bearer token is one the mock TrailBase issued: the helper
/// tokens carry the fixed signature segment `c2ln` ("sig") and the
/// expected subject. The real TrailBase verifies the signature itself
/// on this records call; the mock enforces the same shape so a forged
/// bearer is refused in hermetic tests too.
#[expect(
    dead_code,
    reason = "shared by the hermetic suites; the live suite does not call it"
)]
pub fn mock_issued(token: &str) -> bool {
    origa_backend::trailbase::jwt::JwtClaims::decode(token).is_ok() && token.ends_with(".c2ln")
}

/// The bearer of a request, for mock auth checks.
#[expect(
    dead_code,
    reason = "shared by the hermetic suites; the live suite does not call it"
)]
pub fn bearer_of(headers: &axum::http::HeaderMap) -> Option<String> {
    headers
        .get(axum::http::header::AUTHORIZATION)?
        .to_str()
        .ok()?
        .strip_prefix("Bearer ")
        .map(str::to_string)
}

#[cfg(test)]
mod helper_tests {
    use super::*;

    #[test]
    fn mock_issued_accepts_only_the_helper_shape() {
        // "e30.eyJzdWIiOiJ4In0.c2ln" is header {"sub":"x"} with the fixed
        // helper signature segment.
        assert!(mock_issued("e30.eyJzdWIiOiJ4In0.c2ln"));
        assert!(!mock_issued("e30.eyJzdWIiOiJ4In0.Zm9yZ2Vk"));
        assert!(!mock_issued("not-a-jwt"));
    }

    #[test]
    fn bearer_of_reads_the_authorization_header() {
        let mut headers = axum::http::HeaderMap::new();
        headers.insert(
            axum::http::header::AUTHORIZATION,
            axum::http::HeaderValue::from_static("Bearer abc"),
        );
        assert_eq!(bearer_of(&headers).as_deref(), Some("abc"));
        assert_eq!(bearer_of(&axum::http::HeaderMap::new()), None);
    }
}
