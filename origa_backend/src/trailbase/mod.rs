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

    /// Password login (kept for the hermetic test flows; the browser
    /// login lives in the application UI since task origa#3581).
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

    /// Refreshes an access token that is about to expire. Also the token
    /// validation probe of the cross-origin bridge and the consent /
    /// connections JSON calls (C0c, task origa#3581): TrailBase verifies
    /// the refresh token itself, a forged one answers 401, and the claims
    /// of the returned pair are read off a token TrailBase just issued on
    /// this connection.
    pub async fn refresh(&self, refresh_token: &str) -> Result<Session, TrailBaseError> {
        self.token_call(
            "/api/auth/v1/refresh",
            serde_json::json!({ "refresh_token": refresh_token }),
        )
        .await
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
            .map_err(|e| TrailBaseError::Transport(crate::errors::error_chain(&e)))?;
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

    /// One JSON request, used by the tests.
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
            .map_err(|e| TrailBaseError::Transport(crate::errors::error_chain(&e)))?;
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
        .map_err(|e| TrailBaseError::Transport(crate::errors::error_chain(&e)))?;
    if (200..300).contains(&status) {
        return Ok(body);
    }
    let cut: String = body.chars().take(300).collect();
    Err(TrailBaseError::Status { status, body: cut })
}
