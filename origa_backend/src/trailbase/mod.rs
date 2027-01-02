//! TrailBase upstream: login, token refresh and the `domain_user` record
//! API. TrailBase stays the store of learning data (task origa#3165, owner's
//! option A); the backend talks to it with the user's own tokens.

pub mod jwt;
pub mod records;

use jwt::JwtClaims;
use records::Records;
use serde::Deserialize;
use serde_json::Value;
use std::time::Duration;

/// A client with a timeout; the default client (no timeout) is the fallback
/// when the TLS backend fails to initialise, so the service still starts and
/// answers with transport errors instead of panicking.
pub fn http_client(timeout: Duration) -> reqwest::Client {
    reqwest::Client::builder()
        .timeout(timeout)
        .build()
        .unwrap_or_else(|e| {
                // The service still starts, but a lost timeout is a lost
                // protection against a hanging login: the loss is logged.
                tracing::warn!(error = %e, "reqwest client with a timeout failed to build; using the client without a timeout");
                reqwest::Client::new()
            })
}

/// The full source chain of a transport error, joined by ": ". The
/// top-level Display of a reqwest error hides the root cause (DNS,
/// connect, TLS), which is exactly what a failed live deploy needs.
pub fn error_chain(err: &dyn std::error::Error) -> String {
    let mut out = err.to_string();
    let mut source = err.source();
    while let Some(cause) = source {
        out.push_str(": ");
        out.push_str(&cause.to_string());
        source = cause.source();
    }
    out
}

#[derive(Debug, thiserror::Error)]
pub enum TrailBaseError {
    #[error("TrailBase is unreachable: {0}")]
    Transport(String),
    #[error("TrailBase answered {status}: {body}")]
    Status { status: u16, body: String },
    #[error("TrailBase response is not valid: {0}")]
    Decode(String),
    #[error(transparent)]
    Jwt(#[from] jwt::JwtError),
}

/// A TrailBase session: the pair of tokens the backend stores (encrypted)
/// and uses on the user's behalf.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Session {
    pub auth_token: String,
    pub refresh_token: Option<String>,
    pub claims: JwtClaims,
}

#[derive(Deserialize)]
struct TokenResponse {
    auth_token: String,
    #[serde(default)]
    refresh_token: Option<String>,
}

#[derive(Clone)]
pub struct TrailBase {
    http: reqwest::Client,
    base: String,
}

impl TrailBase {
    pub fn new(base_url: &str) -> Self {
        let http = http_client(Duration::from_secs(20));
        Self {
            http,
            base: base_url.trim_end_matches('/').to_string(),
        }
    }

    /// Base URL without a trailing slash.
    pub fn base_url(&self) -> &str {
        &self.base
    }

    /// Password login, proxied from the backend's own login page.
    pub async fn login_password(
        &self,
        email: &str,
        password: &str,
    ) -> Result<Session, TrailBaseError> {
        self.token_call(
            "/api/auth/v1/login",
            serde_json::json!({ "email": email, "password": password }),
        )
        .await
    }

    /// Password sign-up, proxied from the backend's login page.
    pub async fn register_password(
        &self,
        email: &str,
        password: &str,
    ) -> Result<(), TrailBaseError> {
        let response = self
            .http
            .post(format!("{}/api/auth/v1/register", self.base))
            .json(&serde_json::json!({
                "email": email, "password": password, "password_repeat": password
            }))
            .send()
            .await
            .map_err(|e| TrailBaseError::Transport(error_chain(&e)))?;
        checked(response).await.map(|_| ())
    }

    /// Exchanges the authorization code of a provider login (PKCE).
    pub async fn exchange_code(
        &self,
        code: &str,
        pkce_verifier: &str,
    ) -> Result<Session, TrailBaseError> {
        self.token_call(
            "/api/auth/v1/token",
            serde_json::json!({ "authorization_code": code, "pkce_code_verifier": pkce_verifier }),
        )
        .await
    }

    /// Refreshes an access token that is about to expire.
    pub async fn refresh(&self, refresh_token: &str) -> Result<Session, TrailBaseError> {
        self.token_call(
            "/api/auth/v1/refresh",
            serde_json::json!({ "refresh_token": refresh_token }),
        )
        .await
    }

    /// The URL the browser is sent to for a provider login.
    pub fn oauth_login_url(
        &self,
        provider: &str,
        redirect_uri: &str,
        pkce_challenge: &str,
    ) -> String {
        format!(
            "{base}/api/auth/v1/oauth/{provider}/login?redirect_uri={redirect}&response_type=code&pkce_code_challenge={challenge}",
            base = self.base,
            redirect = urlencode(redirect_uri),
            challenge = urlencode(pkce_challenge),
        )
    }

    /// Record access with the user's token.
    pub fn records<'a>(&'a self, auth_token: &'a str) -> Records<'a> {
        Records::new(self, auth_token)
    }

    async fn token_call(&self, path: &str, body: Value) -> Result<Session, TrailBaseError> {
        let response = self
            .http
            .post(format!("{}{path}", self.base))
            .json(&body)
            .send()
            .await
            .map_err(|e| TrailBaseError::Transport(error_chain(&e)))?;
        let payload = checked(response).await?;
        let tokens: TokenResponse =
            serde_json::from_str(&payload).map_err(|e| TrailBaseError::Decode(e.to_string()))?;
        let claims = JwtClaims::decode(&tokens.auth_token)?;
        Ok(Session {
            auth_token: tokens.auth_token,
            refresh_token: tokens.refresh_token,
            claims,
        })
    }

    /// One JSON request, used by the login pages and the tests.
    pub async fn request_json(
        &self,
        method: reqwest::Method,
        path: &str,
        bearer: Option<&str>,
        csrf: Option<&str>,
        body: Option<Value>,
    ) -> Result<Value, TrailBaseError> {
        let mut request = self.http.request(method, format!("{}{path}", self.base));
        if let Some(token) = bearer {
            request = request.bearer_auth(token);
        }
        if let Some(token) = csrf {
            request = request.header("CSRF-Token", token);
        }
        if let Some(body) = body {
            request = request.json(&body);
        }
        let response = request
            .send()
            .await
            .map_err(|e| TrailBaseError::Transport(error_chain(&e)))?;
        let payload = checked(response).await?;
        serde_json::from_str(&payload).map_err(|e| TrailBaseError::Decode(e.to_string()))
    }

    pub(crate) fn http(&self) -> &reqwest::Client {
        &self.http
    }
}

/// Reads a response body or turns a non-2xx status into an error. The body
/// is truncated: it is logged on failure and may echo request data.
async fn checked(response: reqwest::Response) -> Result<String, TrailBaseError> {
    let status = response.status().as_u16();
    let body = response
        .text()
        .await
        .map_err(|e| TrailBaseError::Transport(error_chain(&e)))?;
    if (200..300).contains(&status) {
        return Ok(body);
    }
    let cut: String = body.chars().take(300).collect();
    Err(TrailBaseError::Status { status, body: cut })
}

fn urlencode(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for byte in value.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char)
            },
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn oauth_login_url_encodes_redirect_and_challenge() {
        let trailbase = TrailBase::new("http://127.0.0.1:48080/");
        let url = trailbase.oauth_login_url(
            "google",
            "https://api.example.org/oauth/trailbase/callback",
            "JfeHNxV4NJ6JfE3dSKzbAjWjSPq3k_5-ar8XtR147f4",
        );
        assert_eq!(
            url,
            "http://127.0.0.1:48080/api/auth/v1/oauth/google/login?redirect_uri=https%3A%2F%2Fapi.example.org%2Foauth%2Ftrailbase%2Fcallback&response_type=code&pkce_code_challenge=JfeHNxV4NJ6JfE3dSKzbAjWjSPq3k_5-ar8XtR147f4"
        );
    }

    #[test]
    fn urlencode_keeps_unreserved_characters() {
        assert_eq!(urlencode("a-b_c.d~e"), "a-b_c.d~e");
        assert_eq!(urlencode(" "), "%20");
    }
}
