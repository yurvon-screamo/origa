use crate::repository::api_response::ApiResponse;
use crate::repository::session::{TrailBaseSession, set_session_async};
use crate::repository::trailbase_auth::{decode_jwt_claims, urlencoding_decode};
use crate::repository::trailbase_records::RecordApi;
use crate::repository::trailbase_session::current_timestamp;

use gloo_net::http::Method;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::collections::HashMap;
use std::sync::OnceLock;
use thiserror::Error;

use crate::utils::net_timeout::{AUTH_IDLE_TIMEOUT_MS, send_request_idle};

pub use crate::repository::trailbase_auth::OAuthProvider;
pub type TrailBaseRecordApi = RecordApi<TrailBaseClient>;

// HTTP transport layer: fetch, json, login, OAuth, token exchange.
// Session lifecycle (refresh, logout, password change): see trailbase_session.rs

#[derive(Debug, Clone, Error)]
pub enum AuthError {
    #[error("Session expired, please login again")]
    SessionExpired,
    #[error("Invalid email or password")]
    InvalidCredentials,
    #[error("Network error: {0}")]
    NetworkError(String),
    /// Server-answered failure that is not the caller's fault (5xx, 429
    /// rate limit): retrying is meaningful, so the login UI treats it like
    /// a transport failure instead of showing raw status diagnostics.
    #[error("Server error: {0}")]
    ServerError(String),
    #[error("API error: {0}")]
    ApiError(String),
}

/// Errors of the native Sign in with Apple login endpoint.
///
/// `MissingEmail` is separate from the generic API error because it needs a
/// dedicated user-facing message: Apple only shares the email on the first
/// authorization, and a 424 means no account exists yet to match by Apple ID.
/// `Network` is separate so the login UI can show a retry hint instead of
/// raw transport diagnostics (App Review 2026-09).
#[derive(Debug)]
pub enum AppleNativeLoginError {
    MissingEmail,
    Network(String),
    Api(String),
}

impl std::fmt::Display for AppleNativeLoginError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AppleNativeLoginError::MissingEmail => write!(f, "missing email address"),
            AppleNativeLoginError::Network(message) => write!(f, "Network error: {message}"),
            AppleNativeLoginError::Api(message) => write!(f, "API error: {message}"),
        }
    }
}

#[derive(Debug, Deserialize)]
pub(crate) struct AuthTokenResponse {
    pub(crate) auth_token: String,
    pub(crate) refresh_token: Option<String>,
}

/// Compile-time TrailBase API base URL.
///
/// Exposed as `pub(crate)` so the OAuth `redirect_uri` builder can reuse the
/// canonical backend host (`https://app.origa.uwuwu.net` in production) instead
/// of `ORIGA_PUBLIC_BASE_URL`, which has been empty since commit `eeee03ad`
/// (mobile OIDC redirect refactor) and produced a relative `redirect_uri`
/// that TrailBase could not redirect to.
pub(crate) fn trailbase_url() -> &'static str {
    static TRAILBASE_URL: OnceLock<&str> = OnceLock::new();
    TRAILBASE_URL.get_or_init(|| env!("TRAILBASE_URL"))
}

#[derive(Clone, Debug)]
pub struct TrailBaseClient {
    base_url: String,
    idle_timeout_ms: u32,
}

impl TrailBaseClient {
    /// Builds the AUTH transport: login, OAuth token exchange, native Sign
    /// in with Apple, session refresh. Carries [`AUTH_IDLE_TIMEOUT_MS`] by
    /// default — see the constant's docs for why POST auth endpoints need
    /// a larger window than the CDN default. Non-auth transport instances
    /// (the sync repository) override the budget explicitly via
    /// [`Self::with_idle_timeout_ms`].
    pub fn new() -> Self {
        Self {
            base_url: trailbase_url().to_string(),
            idle_timeout_ms: AUTH_IDLE_TIMEOUT_MS,
        }
    }

    /// Per-instance override of the idle budget. The sync repository uses
    /// this to raise the budget to [`SYNC_IDLE_TIMEOUT_MS`] — see the
    /// constant's docs for why uploads need a larger window than the
    /// default.
    pub fn with_idle_timeout_ms(mut self, idle_ms: u32) -> Self {
        self.idle_timeout_ms = idle_ms;
        self
    }

    /// Test-only view of the configured budget: lets the repository tests
    /// assert which budget the sync transport instance carries. Does not
    /// exist in non-test builds, so no dead-code allowance is needed.
    #[cfg(test)]
    pub(crate) fn idle_timeout_ms(&self) -> u32 {
        self.idle_timeout_ms
    }

    pub(crate) async fn fetch<T: Serialize>(
        &self,
        path: &str,
        method: Method,
        body: Option<&T>,
        headers: Option<HashMap<String, String>>,
    ) -> Result<ApiResponse, AuthError> {
        let url = format!("{}{}", self.base_url, path);

        let init = web_sys::RequestInit::new();
        init.set_method(match method {
            Method::GET => "GET",
            Method::POST => "POST",
            Method::PUT => "PUT",
            Method::DELETE => "DELETE",
            Method::PATCH => "PATCH",
            other => {
                return Err(AuthError::ApiError(format!(
                    "Unsupported HTTP method: {other:?}"
                )));
            },
        });

        let header_entries: Vec<(String, String)> = match (&headers, body.is_some()) {
            (Some(extra), true) => {
                let mut entries =
                    vec![("Content-Type".to_string(), "application/json".to_string())];
                entries.extend(extra.iter().map(|(k, v)| (k.clone(), v.clone())));
                entries
            },
            (Some(extra), false) => extra.iter().map(|(k, v)| (k.clone(), v.clone())).collect(),
            (None, true) => vec![("Content-Type".to_string(), "application/json".to_string())],
            (None, false) => Vec::new(),
        };
        if !header_entries.is_empty() {
            // HeadersInit is a sequence of [name, value] PAIRS — a flat
            // [k, v, k, v] array is silently malformed and the headers
            // never reach the server (the login body then parses as
            // empty credentials).
            let js_headers = js_sys::Array::new();
            for (key, value) in &header_entries {
                let pair = js_sys::Array::new();
                pair.push(&wasm_bindgen::JsValue::from_str(key));
                pair.push(&wasm_bindgen::JsValue::from_str(value));
                js_headers.push(&pair);
            }
            init.set_headers(&js_headers.into());
        }

        if let Some(json_body) = body {
            let json = serde_json::to_string(json_body)
                .map_err(|e| AuthError::ApiError(format!("Failed to serialize: {}", e)))?;
            init.set_body(&wasm_bindgen::JsValue::from_str(&json));
        }

        // Idle-deadline transport (ADR-053): gloo_net exposes no
        // AbortSignal, so the request goes through the shared primitive —
        // a dead API server surfaces as an error instead of hanging the
        // flow. The budget is per-instance: auth flows carry
        // AUTH_IDLE_TIMEOUT_MS, the sync repository raises it to the sync
        // budget (see `with_idle_timeout_ms`).
        let sent = send_request_idle(&url, &init, self.idle_timeout_ms)
            .await
            .map_err(|e| {
                // Transport-level failure of a TrailBase HTTP call (network
                // down, DNS, CORS, timeout). Logged here once — at the single
                // choke point every authorized/unauthorized request passes —
                // so infrastructure failures stay visible in Sentry even when
                // a caller swallows the Err.
                tracing::error!(
                    error = %e,
                    method = ?method,
                    url = %url,
                    "TrailBase request network failure"
                );
                AuthError::NetworkError(e.to_string())
            })?;

        let response = sent.response;
        Ok(ApiResponse::new(
            response.status(),
            response.status_text(),
            sent.bytes,
        ))
    }

    pub(crate) fn json<T: DeserializeOwned>(response: &ApiResponse) -> Result<T, AuthError> {
        response
            .json()
            .map_err(|e| AuthError::ApiError(format!("Failed to parse response: {}", e)))
    }

    pub fn get_oauth_url(
        &self,
        provider: &str,
        redirect_uri: &str,
        pkce_challenge: &str,
    ) -> String {
        let encoded_redirect = urlencoding::encode(redirect_uri);
        let encoded_challenge = urlencoding::encode(pkce_challenge);

        let scope = if provider == "oidc0" {
            "&scope=login:email%20login:info"
        } else {
            ""
        };

        format!(
            "{}/api/auth/v1/oauth/{}/login?redirect_uri={}&response_type=code&pkce_code_challenge={}{}",
            self.base_url, provider, encoded_redirect, encoded_challenge, scope
        )
    }

    pub async fn login_with_email_password(
        &self,
        email: &str,
        password: &str,
    ) -> Result<TrailBaseSession, AuthError> {
        #[derive(Serialize)]
        struct LoginRequest<'a> {
            email: &'a str,
            password: &'a str,
        }

        let response = self
            .fetch(
                "/api/auth/v1/login",
                Method::POST,
                Some(&LoginRequest { email, password }),
                None,
            )
            .await?;

        if !response.ok() {
            // TrailBase login contract (trailbase.io OpenAPI,
            // login_handler): 401 Unauthorized = wrong credentials (the
            // expected user-input path); 403 Forbidden = "login succeeded
            // but MFA is needed" (MFA is not used by this app); anything
            // else is a server-side failure. Only 401 may surface as
            // invalid credentials — mapping outages into it would
            // reproduce the masking bug this variant exists to fix.
            if response.status() == 401 {
                return Err(AuthError::InvalidCredentials);
            }
            if response.status() >= 500 || response.status() == 429 {
                return Err(AuthError::ServerError(format!(
                    "Login failed: {}",
                    response.status_text()
                )));
            }
            return Err(AuthError::ApiError(format!(
                "Login failed: {}",
                response.status_text()
            )));
        }

        let token_response: AuthTokenResponse = Self::json(&response)?;

        let claims = decode_jwt_claims(&token_response.auth_token)
            .map_err(|e| AuthError::ApiError(format!("Failed to decode JWT: {}", e)))?;

        let now = current_timestamp();
        let expires_at = claims.expires_at(now.saturating_add(3600));

        let session = TrailBaseSession {
            auth_token: token_response.auth_token,
            refresh_token: token_response.refresh_token.unwrap_or_default(),
            email: claims.email.clone().unwrap_or_default(),
            trailbase_id: claims.sub.clone(),
            record_id: None,
            expires_at,
        };

        set_session_async(&session)
            .await
            .map_err(AuthError::ApiError)?;
        Ok(session)
    }

    pub async fn exchange_auth_code_for_session(
        &self,
        code: &str,
        pkce_verifier: &str,
    ) -> Result<TrailBaseSession, AuthError> {
        #[derive(Serialize)]
        struct TokenRequest<'a> {
            authorization_code: &'a str,
            pkce_code_verifier: &'a str,
        }

        let response = self
            .fetch(
                "/api/auth/v1/token",
                Method::POST,
                Some(&TokenRequest {
                    authorization_code: code,
                    pkce_code_verifier: pkce_verifier,
                }),
                None,
            )
            .await?;

        if !response.ok() {
            // 5xx / 429 are the server's or the route's failure, not the
            // grant's: classified as retryable (ServerError) so the UI
            // offers a retry instead of raw status diagnostics (App
            // Review 2026-09 path).
            if response.status() >= 500 || response.status() == 429 {
                return Err(AuthError::ServerError(format!(
                    "Token exchange failed: {}",
                    response.status_text()
                )));
            }
            return Err(AuthError::ApiError(format!(
                "Token exchange failed: {}",
                response.status_text()
            )));
        }

        let token_response: AuthTokenResponse = Self::json(&response)?;

        let claims = decode_jwt_claims(&token_response.auth_token)
            .map_err(|e| AuthError::ApiError(format!("Failed to decode JWT: {}", e)))?;

        let now = current_timestamp();
        let expires_at = claims.expires_at(now.saturating_add(3600));

        let session = TrailBaseSession {
            auth_token: token_response.auth_token,
            refresh_token: token_response.refresh_token.unwrap_or_default(),
            email: claims.email.clone().unwrap_or_default(),
            trailbase_id: claims.sub.clone(),
            record_id: None,
            expires_at,
        };

        set_session_async(&session)
            .await
            .map_err(AuthError::ApiError)?;
        Ok(session)
    }

    /// Parses tokens from a URL fragment. Does NOT persist the session — the
    /// caller is responsible for calling `set_session_async`.
    pub fn parse_tokens_from_url(url_fragment: &str) -> Result<TrailBaseSession, String> {
        let fragment = url_fragment.strip_prefix('#').unwrap_or(url_fragment);

        let params: HashMap<&str, &str> = fragment
            .split('&')
            .filter_map(|pair| {
                let mut parts = pair.split('=');
                let key = parts.next()?;
                let value = parts.next()?;
                Some((key, value))
            })
            .collect();

        let auth_token = urlencoding_decode(params.get("auth_token").copied().unwrap_or_default());
        let refresh_token =
            urlencoding_decode(params.get("refresh_token").copied().unwrap_or_default());

        if auth_token.is_empty() {
            return Err("No auth_token found in URL fragment".to_string());
        }

        let claims = decode_jwt_claims(&auth_token)?;

        let now = current_timestamp();
        let expires_at = claims.expires_at(now.saturating_add(3600));

        let session = TrailBaseSession {
            auth_token,
            refresh_token,
            email: claims.email.clone().unwrap_or_default(),
            trailbase_id: claims.sub.clone(),
            record_id: None,
            expires_at,
        };

        Ok(session)
    }

    /// Logs in with a native Sign in with Apple identity token
    /// (`ASAuthorizationController` flow, Apple Tauri builds only).
    ///
    /// Persists the session (like [`Self::login_with_email_password`]).
    /// The HTTP status is inspected before the body: 424 means Apple shared
    /// no email and no account exists yet — surfaced as
    /// [`AppleNativeLoginError::MissingEmail`] for a dedicated message.
    pub async fn login_apple_native(
        &self,
        identity_token: &str,
        nonce: &str,
    ) -> Result<TrailBaseSession, AppleNativeLoginError> {
        #[derive(Serialize)]
        struct AppleNativeLoginRequest<'a> {
            identity_token: &'a str,
            nonce: &'a str,
        }

        let response = match self
            .fetch(
                // Upstream TrailBase v0.33.16+ native Sign in with Apple
                // (auth.apple_native_client_id server config).
                "/api/auth/v1/apple/authorize",
                Method::POST,
                Some(&AppleNativeLoginRequest {
                    identity_token,
                    nonce,
                }),
                None,
            )
            .await
        {
            Ok(response) => response,
            Err(AuthError::NetworkError(message)) => {
                // Transport-level failure — retryable, not a credential
                // rejection; the UI shows a retry hint for this variant.
                return Err(AppleNativeLoginError::Network(message));
            },
            Err(AuthError::ServerError(message)) => {
                // 5xx / 429: the endpoint itself failed (proxy, overload,
                // rate limit) — retryable just like a transport failure.
                return Err(AppleNativeLoginError::Network(message));
            },
            Err(other) => return Err(AppleNativeLoginError::Api(other.to_string())),
        };

        if !response.ok() {
            return Err(if response.status() == 424 {
                AppleNativeLoginError::MissingEmail
            } else if response.status() >= 500 || response.status() == 429 {
                // The endpoint (or a proxy on the route) failed — retryable,
                // same UI treatment as a transport failure.
                AppleNativeLoginError::Network(format!(
                    "Apple native login failed: {}",
                    response.status_text()
                ))
            } else {
                AppleNativeLoginError::Api(format!(
                    "Apple native login failed: {}",
                    response.status_text()
                ))
            });
        }

        let token_response: AuthTokenResponse =
            Self::json(&response).map_err(|e| AppleNativeLoginError::Api(e.to_string()))?;

        let claims = decode_jwt_claims(&token_response.auth_token)
            .map_err(|e| AppleNativeLoginError::Api(format!("Failed to decode JWT: {}", e)))?;

        let now = current_timestamp();
        let expires_at = claims.expires_at(now.saturating_add(3600));

        let session = TrailBaseSession {
            auth_token: token_response.auth_token,
            refresh_token: token_response.refresh_token.unwrap_or_default(),
            email: claims.email.clone().unwrap_or_default(),
            trailbase_id: claims.sub.clone(),
            record_id: None,
            expires_at,
        };

        set_session_async(&session)
            .await
            .map_err(AppleNativeLoginError::Api)?;
        Ok(session)
    }

    pub fn records(&self, table_name: &str) -> TrailBaseRecordApi {
        RecordApi::new(self.clone(), table_name.to_string())
    }
}

impl Default for TrailBaseClient {
    fn default() -> Self {
        Self::new()
    }
}

#[allow(async_fn_in_trait)]
pub trait AuthRequestClient: Clone + Send + Sync {
    async fn request_with_auth<T: Serialize>(
        &self,
        path: &str,
        method: Method,
        body: Option<&T>,
    ) -> Result<ApiResponse, AuthError>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_client_carries_the_auth_idle_budget() {
        // Arrange / Act
        let client = TrailBaseClient::new();

        // Assert
        assert_eq!(client.idle_timeout_ms(), AUTH_IDLE_TIMEOUT_MS);
    }

    #[test]
    fn default_client_carries_the_auth_idle_budget() {
        // Arrange / Act
        let client = TrailBaseClient::default();

        // Assert
        assert_eq!(client.idle_timeout_ms(), AUTH_IDLE_TIMEOUT_MS);
    }

    #[test]
    fn auth_idle_budget_is_pinned_at_sixty_seconds() {
        // Pins the literal value: a silent drift of the constant (e.g.
        // back to 10 s) must fail CI even though the client tests only
        // compare the constructor against the constant itself.
        assert_eq!(crate::utils::net_timeout::AUTH_IDLE_TIMEOUT_MS, 60_000);
    }

    #[test]
    fn builder_overrides_the_idle_budget_for_the_instance() {
        // Arrange / Act
        let client = TrailBaseClient::new().with_idle_timeout_ms(100_000);

        // Assert
        assert_eq!(client.idle_timeout_ms(), 100_000);
    }
}
