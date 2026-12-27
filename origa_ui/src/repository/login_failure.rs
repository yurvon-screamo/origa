//! Login failure classification shared by the email/password and OAuth
//! login paths.
//!
//! The login UI must never show "Invalid email or password" for a
//! transport failure — App Review (2026-09) saw exactly that masking when
//! an idle timeout hit the login endpoint with correct credentials
//! entered. The classifier is pure so native tests can pin the mapping.

use super::trailbase_client::AuthError;
use crate::i18n::{I18nContext, Locale};

/// Why a login attempt failed, coarse enough to pick a user-facing message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoginFailure {
    /// The server answered 401: the credentials are actually wrong.
    InvalidCredentials,
    /// Retryable failure where the credentials are not implicated: a
    /// transport fault (timeout, DNS, offline), a server-side outage
    /// (5xx, 429) — or, as an accepted compromise, a rare local storage
    /// fault losing the just-established session ("session not found").
    /// The retry hint remains the correct user action in all three cases.
    Network,
    /// The session was established but the profile bootstrap afterwards
    /// failed; the user is signed in and a retry resumes cleanly.
    ProfileSync,
}

/// Classifies an auth-transport error for the login UI. Only the explicit
/// 401 variant may surface as invalid credentials — everything else
/// (timeouts, DNS, 5xx, parse failures) falls into the retry bucket.
pub fn classify_login_failure(error: &AuthError) -> LoginFailure {
    match error {
        AuthError::InvalidCredentials => LoginFailure::InvalidCredentials,
        AuthError::SessionExpired
        | AuthError::NetworkError(_)
        | AuthError::ServerError(_)
        | AuthError::ApiError(_) => LoginFailure::Network,
    }
}

/// Why an OAuth sign-in attempt failed, coarse enough to pick a user-facing
/// message. The raw error never reaches the screen: it goes to `tracing` at
/// the branch that produced the failure (uwuwu#3181).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OAuthFailure {
    /// The user dismissed the provider window: no error alert at all.
    Cancelled,
    /// The provider cannot be used on this device (Sign in with Apple,
    /// code 1000: no entitlement in the build or no iCloud sign-in).
    Unavailable,
    /// The server refused the code exchange (4xx, unparsable response).
    Exchange,
    /// Transport fault, 5xx or 429: retrying is meaningful.
    Network,
    /// Unknown failure: a generic phrase, the raw text in `tracing` only.
    Failed,
    /// An already rendered localized message (Apple without email, profile
    /// bootstrap).
    Message(String),
}

/// Classifies the raw rejection text of an auth plugin invocation (`invoke`
/// rejects with a plain string). Pure, so native tests pin the mapping.
///
/// - `cancelled` — the user closed the provider window.
/// - text carrying `(code 1000)` — the provider is unavailable on the device.
///
/// Anything else is an unknown failure.
pub fn classify_plugin_error(raw: &str) -> OAuthFailure {
    let raw = unwrap_invoke_rejection(raw);
    if raw == "cancelled" {
        return OAuthFailure::Cancelled;
    }
    if raw.contains("(code 1000)") {
        return OAuthFailure::Unavailable;
    }
    OAuthFailure::Failed
}

/// Unwraps the string `tauri::invoke_with_args` builds for a rejected
/// promise, `invoke('<command>') rejected: JsValue("<text>")`, down to the
/// plugin's own `<text>`. Other strings pass through unchanged.
fn unwrap_invoke_rejection(raw: &str) -> &str {
    let Some((head, tail)) = raw.split_once(" rejected: JsValue(\"") else {
        return raw;
    };
    if !head.starts_with("invoke('") || !tail.ends_with("\")") {
        return raw;
    }
    tail.strip_suffix("\")").unwrap_or(tail)
}

/// The user-facing message for an OAuth failure, or `None` when no alert is
/// shown (cancellation). Every variant maps to a locale phrase without
/// parameters: the raw error text is never interpolated.
pub fn oauth_failure_message(i18n: &I18nContext<Locale>, failure: &OAuthFailure) -> Option<String> {
    let keys = i18n.get_keys_untracked().login();
    let message = match failure {
        OAuthFailure::Cancelled => return None,
        OAuthFailure::Unavailable => keys.oauth_unavailable(),
        OAuthFailure::Exchange => keys.oauth_exchange_failed(),
        OAuthFailure::Network => keys.login_retry_error(),
        OAuthFailure::Failed => keys.oauth_login_failed(),
        OAuthFailure::Message(message) => return Some(message.clone()),
    };
    Some(message.inner().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use rstest::rstest;

    #[rstest]
    #[case(AuthError::InvalidCredentials, LoginFailure::InvalidCredentials)]
    #[case(AuthError::SessionExpired, LoginFailure::Network)]
    #[case(
        AuthError::NetworkError("idle timeout after 10000 ms without data".to_string()),
        LoginFailure::Network
    )]
    #[case(
        AuthError::ServerError("Login failed: Bad Gateway".to_string()),
        LoginFailure::Network
    )]
    #[case(
        AuthError::ApiError("Login failed: Internal Server Error".to_string()),
        LoginFailure::Network
    )]
    fn auth_errors_classify_into_login_failures(
        #[case] error: AuthError,
        #[case] expected: LoginFailure,
    ) {
        assert_eq!(classify_login_failure(&error), expected);
    }
}

#[cfg(test)]
mod plugin_error_tests {
    use super::*;

    const RAW_1000: &str = "invoke('plugin:aswebauth|sign_in_with_apple') rejected: JsValue(\"apple sign-in failed (code 1000): The operation couldn't be completed. (com.apple.AuthenticationServices.AuthorizationError error 1000.) (check that the installed build embeds the Sign in with Apple entitlement and the device is signed into iCloud)\")";

    #[rstest::rstest]
    #[case::cancelled("cancelled", OAuthFailure::Cancelled)]
    #[case::apple_1000(RAW_1000, OAuthFailure::Unavailable)]
    #[case::apple_1002(
        "apple sign-in failed (code 1002): The operation couldn't be completed.",
        OAuthFailure::Failed
    )]
    #[case::macos_description(
        "The operation couldn't be completed. (com.apple.AuthenticationServices.AuthorizationError error 1000.)",
        OAuthFailure::Failed
    )]
    #[case::session_error("no main window", OAuthFailure::Failed)]
    #[case::wrapped_cancelled(
        "invoke('plugin:aswebauth|sign_in_with_apple') rejected: JsValue(\"cancelled\")",
        OAuthFailure::Cancelled
    )]
    #[case::wrapped_1000(
        "invoke('plugin:aswebauth|sign_in_with_apple') rejected: JsValue(\"apple sign-in failed (code 1000): The operation couldn't be completed.\")",
        OAuthFailure::Unavailable
    )]
    #[case::wrapped_other(
        "invoke('plugin:aswebauth|sign_in_with_apple') rejected: JsValue(\"apple sign-in failed (code 1002): failed\")",
        OAuthFailure::Failed
    )]
    #[case::invoke_call_failed(
        "invoke('plugin:aswebauth|sign_in_with_apple') call failed: JsValue(TypeError)",
        OAuthFailure::Failed
    )]
    #[case::empty("", OAuthFailure::Failed)]
    fn classifies_plugin_rejections(#[case] raw: &str, #[case] expected: OAuthFailure) {
        assert_eq!(classify_plugin_error(raw), expected, "raw: {raw}");
    }
}
