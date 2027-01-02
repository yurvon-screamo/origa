#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests: expect() is the assertion language here
//! The OAuth 2.1 flow end to end over HTTP: discovery, dynamic client
//! registration, password login through the mock TrailBase, consent,
//! code exchange bound to the MCP resource, and Postgres persistence of
//! the client and the remembered consent. Skips without
//! `ORIGA_TEST_DATABASE_URL`.
// integration tests: expect() is the assertion language here
mod common;

#[path = "common/jwt.rs"]
mod jwt_helper;

use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use axum::response::IntoResponse;
use axum::routing::{get, post};
use axum::{Json, Router};
use common::test_database_url;
use http_body_util::BodyExt;
use jwt_helper::access_token;
use oauth_as::{AuthorizationCodeRecord, IssuedToken, RefreshTokenRecord};
use origa_backend::db;
use origa_backend::http::AppState;
use origa_backend::learning::LearningStore;
use origa_backend::oauth::store::PgStorage;
use origa_backend::secrets::Cipher;
use origa_backend::trailbase::TrailBase;
use serde_json::{Value, json};
use std::sync::Arc;
use tower::ServiceExt;

const SUB: &str = "A2rIWFcSTym4bqxjoG0H2Q==";
const ISSUER: &str = "http://127.0.0.1:8787";

fn pair() -> Value {
    json!({
        "auth_token": access_token(SUB, "probe@example.org"),
        "refresh_token": "refresh-1"
    })
}

async fn mock_trailbase() -> TrailBase {
    let refresh = move |Json(body): Json<Value>| {
        let pair = pair();
        async move {
            if body.get("refresh_token").and_then(Value::as_str) == Some("refresh-1") {
                Json(pair).into_response()
            } else {
                StatusCode::UNAUTHORIZED.into_response()
            }
        }
    };
    // The records read is the backend's access-token validation probe
    // (no refresh spend): the mock refuses tokens it did not issue.
    let records = get(|headers: axum::http::HeaderMap| async move {
        match common::bearer_of(&headers) {
            Some(token) if common::mock_issued(&token) => {
                Json(json!({ "records": [] })).into_response()
            },
            _ => StatusCode::UNAUTHORIZED.into_response(),
        }
    });
    let router = Router::new()
        .route(
            "/api/auth/v1/login",
            post(|| async move { Json(pair()).into_response() }),
        )
        .route("/api/auth/v1/refresh", post(refresh))
        .route("/api/records/v1/domain_user", records);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("port");
    let base = format!("http://{}", listener.local_addr().expect("addr"));
    tokio::spawn(async move {
        axum::serve(listener, router).await.expect("mock serves");
    });
    TrailBase::new(&base)
}

async fn app(url: &str) -> Router {
    db::migrations::migrate(url, 7_316_500_004)
        .await
        .expect("migrations");
    let db = db::Db::new(db::pool(url).expect("pool"));
    let trailbase = mock_trailbase().await;
    let config = origa_backend::config::Config {
        listen_addr: "127.0.0.1:0".into(),
        database_url: url.into(),
        api_url: ISSUER.into(),
        app_url: "http://127.0.0.1:1420".into(),
        trailbase_url: "http://127.0.0.1:9".into(),
        trailbase_service_email: Some("service@example.org".into()),
        trailbase_service_password: Some("service-pw".into()),
        cdn_base_url: "https://cdn.example.org".into(),
        cdn_dir: None,
        secret_key: "test-key".into(),
        token_pepper: "test-pepper".into(),
        migration_lock_key: 7_316_500_004,
    };
    let host = origa_backend::oauth::build(&config, &db, trailbase.clone())
        .await
        .expect("oauth build");
    let sessions = origa_backend::sessions::ServiceSessions::new(
        trailbase.clone(),
        Some("service@example.org".into()),
        Some("service-pw".into()),
    );
    let state = Arc::new(AppState {
        db,
        trailbase: trailbase.clone(),
        sessions: sessions.clone(),
        learning: LearningStore::new(trailbase, sessions),
        oauth: host,
        dictionary_source: origa_backend::dictionary::Source::http("https://cdn.example.org"),
    });
    origa_backend::http::router(state)
}

async fn call(
    router: &Router,
    method: Method,
    uri: &str,
    cookie: Option<&str>,
    body: Option<(&'static str, String)>,
) -> (StatusCode, axum::http::HeaderMap, String) {
    let mut builder = Request::builder().method(method).uri(uri);
    if let Some(cookie) = cookie {
        if let Some(header) = cookie.strip_prefix("authorization=") {
            // "authorization=<v>\n<cookie>" sends both headers.
            let (auth, cookie_line) = header.split_once('\n').unwrap_or((header, ""));
            builder = builder.header("authorization", auth);
            if !cookie_line.is_empty() {
                builder = builder.header("cookie", cookie_line);
            }
        } else if let Some(header) = cookie.strip_prefix("origin=") {
            builder = builder.header("origin", header);
        } else {
            builder = builder.header("cookie", cookie);
        }
    }
    let request = match body {
        Some((content_type, payload)) => builder
            .header("content-type", content_type)
            .body(Body::from(payload))
            .expect("request builds"),
        None => builder.body(Body::empty()).expect("request builds"),
    };
    let response = router
        .clone()
        .oneshot(request)
        .await
        .expect("service answers");
    let status = response.status();
    let headers = response.headers().clone();
    let bytes = response
        .into_body()
        .collect()
        .await
        .expect("body")
        .to_bytes();
    (
        status,
        headers,
        String::from_utf8_lossy(&bytes).into_owned(),
    )
}

fn pkce() -> (String, String) {
    let verifier = "test-verifier-0123456789-abcdefghijklmnopqrstuvwxyz-0123456789".to_string();
    let challenge = {
        use sha2::{Digest, Sha256};
        let digest = Sha256::digest(verifier.as_bytes());
        let alphabet = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
        let mut out = String::new();
        for chunk in digest.chunks(3) {
            let b = [
                chunk[0],
                *chunk.get(1).unwrap_or(&0),
                *chunk.get(2).unwrap_or(&0),
            ];
            let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
            out.push(alphabet[(n >> 18) as usize & 63] as char);
            out.push(alphabet[(n >> 12) as usize & 63] as char);
            if chunk.len() > 1 {
                out.push(alphabet[(n >> 6) as usize & 63] as char);
            }
            if chunk.len() > 2 {
                out.push(alphabet[n as usize & 63] as char);
            }
        }
        out
    };
    (verifier, challenge)
}

#[tokio::test]
async fn full_flow_and_persistence() {
    let Some(url) = test_database_url() else {
        eprintln!("[skip] ORIGA_TEST_DATABASE_URL is not set");
        return;
    };
    let router = app(&url).await;

    // Discovery.
    let (status, _, body) = call(
        &router,
        Method::GET,
        "/.well-known/oauth-authorization-server",
        None,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "discovery: {body}");
    let meta: Value = serde_json::from_str(&body).expect("discovery json");
    assert_eq!(meta["issuer"], ISSUER);
    assert_eq!(meta["token_endpoint"], format!("{ISSUER}/token"));

    // Protected resource metadata for /mcp.
    let (status, _, body) = call(
        &router,
        Method::GET,
        "/.well-known/oauth-protected-resource/mcp",
        None,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "prm: {body}");
    let prm: Value = serde_json::from_str(&body).expect("prm json");
    assert_eq!(prm["resource"], format!("{ISSUER}/mcp"));

    // Dynamic client registration.
    let (status, _, body) = call(
        &router,
        Method::POST,
        "/register",
        None,
        Some((
            "application/json",
            json!({
                "client_name": "Test Bot",
                "redirect_uris": ["https://client.example.org/callback"],
                "grant_types": ["authorization_code", "refresh_token"],
                "response_types": ["code"],
                "scope": "read review",
                "token_endpoint_auth_method": "none"
            })
            .to_string(),
        )),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "register: {body}");
    let registered: Value = serde_json::from_str(&body).expect("register json");
    let client_id = registered["client_id"]
        .as_str()
        .expect("client_id")
        .to_string();

    // The cross-origin bridge: the application posts the TrailBase pair
    // it just received; the backend validates it at TrailBase, plants
    // its session cookie and navigates to the authorize URI.
    let (verifier, challenge) = pkce();
    let authorize_uri = format!(
        "/authorize?response_type=code&client_id={client_id}\
         &redirect_uri=https%3A%2F%2Fclient.example.org%2Fcallback\
         &scope=read+review&code_challenge={challenge}&code_challenge_method=S256\
         &resource={ISSUER}%2Fmcp&state=xyz"
    );
    let absolute_authorize = format!("{ISSUER}{authorize_uri}");
    let (status, headers, body) = call(
        &router,
        Method::POST,
        "/oauth/session",
        None,
        Some((
            "application/x-www-form-urlencoded",
            format!(
                "auth_token={}&next={}",
                access_token(SUB, "probe@example.org"),
                urlencoding(&absolute_authorize)
            ),
        )),
    )
    .await;
    assert_eq!(status, StatusCode::SEE_OTHER, "bridge: {body}");
    let bridge_location = headers["location"].to_str().expect("bridge location");
    assert!(
        bridge_location.starts_with(&format!(
            "{ISSUER}/authorize?response_type=code&client_id={client_id}"
        )) && bridge_location.contains("state=xyz"),
        "the bridge returns to the authorize URI (form-decoded): {bridge_location}"
    );
    let set_cookie = headers
        .get("set-cookie")
        .and_then(|v| v.to_str().ok())
        .expect("session cookie")
        .to_string();
    let sid_cookie = set_cookie
        .split(';')
        .next()
        .expect("cookie pair")
        .to_string();
    assert!(sid_cookie.starts_with("origa_session="));

    // A forged refresh token plants no cookie and lands back on the
    // application login.
    let (status, headers, _body) = call(
        &router,
        Method::POST,
        "/oauth/session",
        None,
        Some((
            "application/x-www-form-urlencoded",
            "auth_token=x&next=%2Fauthorize".to_string(),
        )),
    )
    .await;
    assert_eq!(status, StatusCode::SEE_OTHER, "forged bridge redirects");
    assert_eq!(
        headers["location"].to_str().expect("location"),
        "http://127.0.0.1:1420/login"
    );
    assert!(headers.get("set-cookie").is_none(), "no cookie planted");

    // Login CSRF: a form POST from a foreign Origin plants nothing.
    let (status, headers, _body) = call(
        &router,
        Method::POST,
        "/oauth/session",
        Some("origin=https://evil.example.org"),
        Some((
            "application/x-www-form-urlencoded",
            format!(
                "auth_token={}&next=%2Fauthorize",
                access_token(SUB, "probe@example.org")
            ),
        )),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::FORBIDDEN,
        "foreign origin bridge refused"
    );
    assert!(headers.get("set-cookie").is_none(), "no cookie planted");

    // Authorize: first hit redirects to the application's consent screen.
    let (status, headers, body) = call(
        &router,
        Method::GET,
        &authorize_uri,
        Some(&sid_cookie),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::SEE_OTHER, "consent redirect: {body}");
    let consent_location = headers["location"].to_str().expect("location").to_string();
    assert!(
        consent_location.starts_with("http://127.0.0.1:1420/consent?"),
        "consent lives in the application: {consent_location}"
    );
    assert!(
        consent_location.contains(&format!("client_id={client_id}")),
        "consent names the client: {consent_location}"
    );
    assert!(
        consent_location.contains("Test%20Bot"),
        "consent shows the registered name: {consent_location}"
    );
    assert!(
        consent_location.contains("return_to=%2Fauthorize"),
        "consent carries the return target: {consent_location}"
    );

    // A forged-bearer consent call is refused; nothing is recorded.
    let forged = format!("{}AAAA", access_token(SUB, "probe@example.org"));
    let (status, _headers, body) = call(
        &router,
        Method::POST,
        "/oauth/consent",
        Some(&format!("authorization=Bearer {forged}")),
        Some((
            "application/json",
            json!({ "client_id": client_id, "scope": "read review",
                    "decision": "remember" })
            .to_string(),
        )),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED, "forged consent: {body}");

    // A valid token of ANOTHER account: the cookie session is SUB, so
    // the answer is refused as a subject mismatch instead of looping.
    let (status, _headers, body) = call(
        &router,
        Method::POST,
        "/oauth/consent",
        Some(&format!(
            "authorization=Bearer {}\n{}",
            access_token("other-user", "other@example.org"),
            sid_cookie
        )),
        Some((
            "application/json",
            json!({ "client_id": client_id, "scope": "read review",
                    "decision": "remember" })
            .to_string(),
        )),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::CONFLICT,
        "subject mismatch refused: {status} {body}"
    );

    // Approve and remember via the JSON consent call (Bearer pair).
    let (status, _headers, body) = call(
        &router,
        Method::POST,
        "/oauth/consent",
        Some(&format!(
            "authorization=Bearer {}",
            access_token(SUB, "probe@example.org")
        )),
        Some((
            "application/json",
            json!({ "client_id": client_id, "scope": "read review",
                    "decision": "remember" })
            .to_string(),
        )),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "consent submit: {body}");

    // The browser returns to /authorize, which now mints the code.
    let (status, headers, body) = call(
        &router,
        Method::GET,
        &authorize_uri,
        Some(&sid_cookie),
        None,
    )
    .await;
    assert!(
        status.is_redirection(),
        "authorize after consent: {status} {body}"
    );
    let location = headers["location"].to_str().expect("location").to_string();
    assert!(
        location.starts_with("https://client.example.org/callback?"),
        "redirect: {location}"
    );
    let code = location
        .split("code=")
        .nth(1)
        .and_then(|rest| rest.split('&').next())
        .expect("code in the redirect")
        .to_string();
    assert!(location.contains("state=xyz"));

    // A second authorize now skips the prompt (remembered consent).
    let (status, headers, body) = call(
        &router,
        Method::GET,
        &authorize_uri,
        Some(&sid_cookie),
        None,
    )
    .await;
    assert!(
        status.is_redirection(),
        "remembered consent redirects: {status} {body}"
    );
    assert!(
        headers["location"]
            .to_str()
            .expect("location")
            .contains("code=")
    );

    // Token exchange, bound to the resource.
    let token_form = format!(
        "grant_type=authorization_code&code={code}\
         &redirect_uri=https%3A%2F%2Fclient.example.org%2Fcallback\
         &client_id={client_id}&code_verifier={verifier}&resource={ISSUER}%2Fmcp"
    );
    let (status, _, body) = call(
        &router,
        Method::POST,
        "/token",
        None,
        Some(("application/x-www-form-urlencoded", token_form)),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "token: {body}");
    let tokens: Value = serde_json::from_str(&body).expect("token json");
    assert!(
        tokens["access_token"].is_string(),
        "access token issued: {tokens}"
    );
    assert!(tokens["refresh_token"].is_string());

    // A token for a foreign resource is refused.
    let (status, _, body) = call(
        &router,
        Method::POST,
        "/token",
        None,
        Some((
            "application/x-www-form-urlencoded",
            "grant_type=authorization_code&code=nope&client_id=x&code_verifier=y&resource=https%3A%2F%2Fevil.example.org%2Fmcp"
                .to_string(),
        )),
    )
    .await;
    assert_ne!(status, StatusCode::OK, "foreign resource refused: {body}");

    // Persistence: a fresh store over the same Postgres sees the client and
    // the remembered consent.
    let db = db::Db::new(db::pool(&url).expect("pool"));
    let reopened = PgStorage::open(&db, Cipher::new("test-key"))
        .await
        .expect("reopen storage");
    use oauth_as::Storage;
    let client = reopened
        .get_client(&oauth_as::ClientId::new(client_id.clone()))
        .await
        .expect("get client")
        .expect("client persisted");
    assert_eq!(client.client_id.as_str(), client_id);
    let consent = reopened
        .find_consent(&oauth_as::ClientId::new(client_id.clone()), SUB)
        .await
        .expect("find consent")
        .expect("consent persisted");
    assert!(consent.scope.to_string().contains("read"));

    // Owner's decision of 2027-01-01: codes, tokens and refresh chains live
    // in Postgres. A restarted process (a fresh store over the same
    // database) still answers for the access token and the refresh token
    // it issued before.
    let access = tokens["access_token"]
        .as_str()
        .expect("access token")
        .to_string();
    let refresh = tokens["refresh_token"]
        .as_str()
        .expect("refresh token")
        .to_string();
    let restarted = PgStorage::open(&db, Cipher::new("test-key"))
        .await
        .expect("restart storage");
    let kept = restarted
        .get_token(&access)
        .await
        .expect("get token")
        .expect("the access token survives the restart");
    assert_eq!(kept.subject.as_deref(), Some(SUB));
    assert!(
        restarted
            .get_refresh_token(&refresh)
            .await
            .expect("get refresh")
            .is_some(),
        "the refresh token survives the restart"
    );
    // At rest the token is sealed: the JSON column carries no secret.
    // The key column is the SHA-256 of the token, never the token.
    let digest = {
        use sha2::Digest;
        sha2::Sha256::digest(access.as_bytes())
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>()
    };
    let row = db
        .pool()
        .get()
        .await
        .expect("pool")
        .query_one(
            "SELECT record, sealed FROM oauth_record WHERE kind = 'token' AND key = $1",
            &[&digest],
        )
        .await
        .expect("token row under its hash");
    let record: serde_json::Value = row.get(0);
    assert_eq!(record, serde_json::json!({}), "the plain column is empty");
    let sealed: Vec<u8> = row.get(1);
    assert!(!sealed.is_empty(), "the sealed column carries the record");
    assert!(!String::from_utf8_lossy(&sealed).contains(&access));

    // A consent revocation on the restarted process removes the tokens
    // from the database too, not only from its memory.
    let consent = restarted
        .find_consent(&oauth_as::ClientId::new(client_id.clone()), SUB)
        .await
        .expect("find consent")
        .expect("consent");
    let now = std::time::SystemTime::now();
    restarted
        .revoke_consent(
            &consent.consent_id,
            oauth_as::RevocationWindow {
                recorded_at: now,
                until: now + std::time::Duration::from_secs(60),
            },
        )
        .await
        .expect("revoke");
    let after = PgStorage::open(&db, Cipher::new("test-key"))
        .await
        .expect("storage after the revocation");
    assert!(
        after.get_token(&access).await.expect("get token").is_none(),
        "the revoked token is gone from the database"
    );
    assert!(
        after
            .get_refresh_token(&refresh)
            .await
            .expect("get refresh")
            .is_none(),
        "the revoked refresh chain is gone from the database"
    );
}

fn urlencoding(value: &str) -> String {
    let mut out = String::new();
    for byte in value.bytes() {
        match byte {
            b'A'..=b'Z'
            | b'a'..=b'z'
            | b'0'..=b'9'
            | b'-'
            | b'_'
            | b'.'
            | b'~'
            | b'/'
            | b'%'
            | b'+' => out.push(byte as char),
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

/// The server instructions and the prompts are the landing canon, in the
/// language of the request.
#[tokio::test]
async fn instructions_follow_the_language_of_the_request() {
    assert!(
        origa_backend::oauth::mcp::instructions(origa_backend::oauth::lang::Lang::Ru)
            .contains("Сначала читайте")
    );
    assert!(
        origa_backend::oauth::mcp::instructions(origa_backend::oauth::lang::Lang::En)
            .contains("Read first")
    );
}

/// CORS: the application's origin is answered exactly, a foreign origin
/// gets no allow-origin (task origa#3581, C2).
#[tokio::test]
async fn cors_answers_only_the_application_origin() {
    let Some(url) = test_database_url() else {
        eprintln!("[skip] ORIGA_TEST_DATABASE_URL is not set");
        return;
    };
    let router = app(&url).await;
    for (origin, allowed) in [
        ("http://127.0.0.1:1420", true),
        ("https://evil.example.org", false),
    ] {
        let request = Request::builder()
            .method(Method::OPTIONS)
            .uri("/oauth/consent")
            .header("origin", origin)
            .header("access-control-request-method", "POST")
            .header(
                "access-control-request-headers",
                "authorization,content-type",
            )
            .body(Body::empty())
            .expect("request builds");
        let response = router
            .clone()
            .oneshot(request)
            .await
            .expect("service answers");
        let acao = response.headers().get("access-control-allow-origin");
        if allowed {
            assert_eq!(
                acao.and_then(|v| v.to_str().ok()),
                Some(origin),
                "the application origin is answered exactly"
            );
        } else {
            // tower-http echoes the configured origin rather than the
            // request's; either way a foreign origin is never answered.
            assert_ne!(
                acao.and_then(|v| v.to_str().ok()),
                Some(origin),
                "a foreign origin is never answered: {acao:?}"
            );
        }
    }
}

/// An expired authorization code is refused at the token endpoint with
/// invalid_grant (the window of task origa#3581 C5: the library default
/// TTL was 60 s; the host now grants 600 s, the mechanism is this pin).
#[tokio::test]
async fn expired_authorization_code_is_refused() {
    let Some(url) = test_database_url() else {
        eprintln!("[skip] ORIGA_TEST_DATABASE_URL is not set");
        return;
    };
    let router = app(&url).await;
    let (status, _, body) = call(
        &router,
        Method::POST,
        "/register",
        None,
        Some((
            "application/json",
            json!({
                "client_name": "Expiry Bot",
                "redirect_uris": ["https://client.example.org/callback"],
                "grant_types": ["authorization_code", "refresh_token"],
                "response_types": ["code"],
                "scope": "read",
                "token_endpoint_auth_method": "none"
            })
            .to_string(),
        )),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "register: {body}");
    let registered: Value = serde_json::from_str(&body).expect("register json");
    let client_id = registered["client_id"]
        .as_str()
        .expect("client_id")
        .to_string();

    let (verifier, challenge) = pkce();
    let db = db::Db::new(db::pool(&url).expect("pool"));
    use oauth_as::Storage;
    let storage = PgStorage::open(&db, Cipher::new("test-key"))
        .await
        .expect("storage");
    let now = std::time::SystemTime::now();
    storage
        .put_authorization_code(AuthorizationCodeRecord::new(
            "expired-code",
            oauth_as::ClientId::new(client_id.clone()),
            "https://client.example.org/callback",
            oauth_as::ScopeSet::from_tokens(["read"]).expect("scopes"),
            SUB,
            &challenge,
            now - std::time::Duration::from_secs(3600),
        ))
        .await
        .expect("put expired code");

    let token_form = format!(
        "grant_type=authorization_code&code=expired-code\
         &redirect_uri=https%3A%2F%2Fclient.example.org%2Fcallback\
         &client_id={client_id}&code_verifier={verifier}&resource={ISSUER}%2Fmcp"
    );
    let (status, _, body) = call(
        &router,
        Method::POST,
        "/token",
        None,
        Some(("application/x-www-form-urlencoded", token_form)),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::BAD_REQUEST,
        "expired code refused: {body}"
    );
    assert!(
        body.contains("invalid_grant"),
        "invalid_grant named: {body}"
    );
}

/// The volatile records across "restarts" (a fresh store over the same
/// database): spent codes and PAR handles stay spent, a rotated refresh
/// chain keeps its new token and its spent one, a deleted client's records
/// go, the expiry sweep reaches the database, and a row sealed under
/// another key does not stop the service from starting.
#[tokio::test]
async fn volatile_records_across_restarts() {
    let Some(url) = test_database_url() else {
        eprintln!("[skip] ORIGA_TEST_DATABASE_URL is not set");
        return;
    };
    db::migrations::migrate(&url, 7_316_500_010)
        .await
        .expect("migrations");
    let open = || async {
        let db = db::Db::new(db::pool(&url).expect("pool"));
        PgStorage::open(&db, Cipher::new("test-key"))
            .await
            .expect("open storage")
    };
    let client = oauth_as::ClientId::new("volatile-client");
    let scope = oauth_as::ScopeSet::from_tokens(["read"]).expect("scopes");
    let now = std::time::SystemTime::now();
    let hour = std::time::Duration::from_secs(3600);
    let window = || oauth_as::RevocationWindow {
        recorded_at: now,
        until: now + hour,
    };
    use oauth_as::Storage;

    let first = open().await;
    first
        .put_authorization_code(AuthorizationCodeRecord::new(
            "code-1",
            client.clone(),
            "https://c.example/cb",
            scope.clone(),
            SUB,
            "chal",
            now + hour,
        ))
        .await
        .expect("put code");
    let _ = first
        .put_pushed_authorization_request(oauth_as::par::PushedAuthorizationRequest::new(
            "urn:par:1",
            client.clone(),
            now + hour,
        ))
        .await
        .expect("put par");
    let spent_code = open()
        .await
        .take_authorization_code("code-1")
        .await
        .expect("take code");
    assert!(spent_code.is_some(), "the code survives the first restart");
    assert!(
        open()
            .await
            .take_authorization_code("code-1")
            .await
            .expect("take again")
            .is_none(),
        "a spent code does not come back after another restart"
    );
    assert!(
        open()
            .await
            .take_pushed_authorization_request("urn:par:1")
            .await
            .expect("take par")
            .is_some(),
        "the PAR handle survives a restart"
    );
    assert!(
        open()
            .await
            .take_pushed_authorization_request("urn:par:1")
            .await
            .expect("take par again")
            .is_none(),
        "a spent PAR handle does not come back"
    );

    // Rotation: the spent record, the new access token and the next refresh
    // token are all written through.
    let first = open().await;
    let r1 = RefreshTokenRecord::new(
        "refresh-1",
        client.clone(),
        Some(SUB.to_string()),
        scope.clone(),
        "family-1",
    );
    let t1 = IssuedToken::new(
        "access-1".to_string(),
        client.clone(),
        Some(SUB.to_string()),
        scope.clone(),
        now,
        now + hour,
    );
    let _ = first.put_refresh_token(r1.clone()).await.expect("put r1");
    let _ = first.put_token(t1.clone()).await.expect("put t1");
    // `RefreshTokenRecord` is non_exhaustive: the spent twin is made through serde.
    let mut spent_json = serde_json::to_value(&r1).expect("r1 to json");
    spent_json["state"] = serde_json::json!("Spent");
    let spent: RefreshTokenRecord = serde_json::from_value(spent_json).expect("spent record");
    let t2 = IssuedToken::new(
        "access-2".to_string(),
        client.clone(),
        Some(SUB.to_string()),
        scope.clone(),
        now,
        now + hour,
    );
    let r2 = RefreshTokenRecord::new(
        "refresh-2",
        client.clone(),
        Some(SUB.to_string()),
        scope.clone(),
        "family-1",
    );
    assert!(
        first
            .rotate_refresh_token(&r1, &spent, &t2, Some(&r2))
            .await
            .expect("rotate"),
        "the rotation lands"
    );
    let restarted = open().await;
    let old = restarted
        .get_refresh_token("refresh-1")
        .await
        .expect("get r1");
    assert!(
        old.as_ref()
            .is_some_and(|record| record.state == oauth_as::RefreshTokenState::Spent),
        "the spent refresh token is kept as spent: {old:?}"
    );
    assert!(
        restarted
            .get_refresh_token("refresh-2")
            .await
            .expect("get r2")
            .is_some(),
        "the next refresh token survives the restart"
    );
    assert!(
        restarted
            .get_token("access-2")
            .await
            .expect("get t2")
            .is_some(),
        "the new access token survives the restart"
    );

    // The expiry sweep reaches the database.
    restarted
        .sweep_expired(now + 2 * hour)
        .await
        .expect("sweep");
    assert!(
        open()
            .await
            .get_token("access-2")
            .await
            .expect("get t2")
            .is_none(),
        "an expired token stays gone after the sweep and a restart"
    );

    // A deleted client takes its records with it.
    let first = open().await;
    let _ = first
        .put_token(IssuedToken::new(
            "access-3".to_string(),
            client.clone(),
            Some(SUB.to_string()),
            scope,
            now,
            now + hour,
        ))
        .await
        .expect("put t3");
    first
        .delete_client(&client, window())
        .await
        .expect("delete client");
    assert!(
        open()
            .await
            .get_token("access-3")
            .await
            .expect("get t3")
            .is_none(),
        "the deleted client's token is gone from the database"
    );

    // A row sealed under another key does not stop the start: it is dropped.
    let db = db::Db::new(db::pool(&url).expect("pool"));
    let other = Cipher::new("another-key");
    let sealed = other
        .encrypt(br#"{"access_token":"access-old","client_id":"x"}"#)
        .expect("seal");
    db.pool().get().await.expect("pool").execute(
        "INSERT INTO oauth_record (kind, key, record, sealed) VALUES ('token', 'stale-key', '{}'::jsonb, $1) ON CONFLICT (kind, key) DO UPDATE SET sealed = EXCLUDED.sealed",
        &[&sealed],
    ).await.expect("insert stale");
    let started = open().await;
    let left: i64 = db
        .pool()
        .get()
        .await
        .expect("pool")
        .query_one(
            "SELECT count(*) FROM oauth_record WHERE kind = 'token' AND key = 'stale-key'",
            &[],
        )
        .await
        .expect("count")
        .get(0);
    assert_eq!(left, 0, "the unreadable row is dropped, not kept");
    assert!(
        started
            .get_token("access-old")
            .await
            .expect("get")
            .is_none()
    );
}

#[tokio::test]
async fn denied_consent_returns_access_denied_and_consumes_the_approval() {
    let Some(url) = test_database_url() else {
        eprintln!("[skip] ORIGA_TEST_DATABASE_URL is not set");
        return;
    };
    let router = app(&url).await;

    let (status, _, body) = call(
        &router,
        Method::POST,
        "/register",
        None,
        Some((
            "application/json",
            json!({
                "client_name": "Deny Bot",
                "redirect_uris": ["https://client.example.org/callback"],
                "grant_types": ["authorization_code", "refresh_token"],
                "response_types": ["code"],
                "scope": "read review",
                "token_endpoint_auth_method": "none"
            })
            .to_string(),
        )),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "register: {body}");
    let registered: Value = serde_json::from_str(&body).expect("register json");
    let client_id = registered["client_id"]
        .as_str()
        .expect("client_id")
        .to_string();

    let (verifier, challenge) = pkce();
    let _ = verifier;
    let authorize_uri = format!(
        "/authorize?response_type=code&client_id={client_id}\
         &redirect_uri=https%3A%2F%2Fclient.example.org%2Fcallback\
         &scope=read+review&code_challenge={challenge}&code_challenge_method=S256\
         &resource={ISSUER}%2Fmcp&state=xyz"
    );
    let absolute_authorize = format!("{ISSUER}{authorize_uri}");
    let (status, headers, body) = call(
        &router,
        Method::POST,
        "/oauth/session",
        None,
        Some((
            "application/x-www-form-urlencoded",
            format!(
                "auth_token={}&next={}",
                access_token(SUB, "probe@example.org"),
                urlencoding(&absolute_authorize)
            ),
        )),
    )
    .await;
    assert_eq!(status, StatusCode::SEE_OTHER, "bridge: {body}");
    let set_cookie = headers
        .get("set-cookie")
        .and_then(|v| v.to_str().ok())
        .expect("session cookie")
        .to_string();
    let sid_cookie = set_cookie
        .split(';')
        .next()
        .expect("cookie pair")
        .to_string();

    // First authorize: the application consent screen.
    let (status, headers, body) = call(
        &router,
        Method::GET,
        &authorize_uri,
        Some(&sid_cookie),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::SEE_OTHER, "consent redirect: {body}");
    assert!(
        headers["location"]
            .to_str()
            .expect("location")
            .starts_with("http://127.0.0.1:1420/consent?"),
        "consent lives in the application"
    );

    // The user presses Deny: the JSON consent call records it.
    let (status, _, body) = call(
        &router,
        Method::POST,
        "/oauth/consent",
        Some(&format!(
            "authorization=Bearer {}",
            access_token(SUB, "probe@example.org")
        )),
        Some((
            "application/json",
            json!({ "client_id": client_id, "scope": "read review",
                    "decision": "deny" })
            .to_string(),
        )),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "deny submit: {body}");

    // Back on /authorize the denial is consumed: the client callback
    // receives the OAuth error, never a code.
    let (status, headers, body) = call(
        &router,
        Method::GET,
        &authorize_uri,
        Some(&sid_cookie),
        None,
    )
    .await;
    assert!(
        status.is_redirection(),
        "authorize after deny: {status} {body}"
    );
    let location = headers["location"].to_str().expect("location").to_string();
    assert!(
        location.starts_with("https://client.example.org/callback?"),
        "error redirect: {location}"
    );
    assert!(
        location.contains("error=access_denied"),
        "denial surfaces as access_denied: {location}"
    );
    assert!(
        location.contains("state=xyz"),
        "state round-trips: {location}"
    );
    assert!(
        !location.split('&').any(|part| part.starts_with("code=")),
        "no code on denial: {location}"
    );

    // The denial was one-shot: a fresh authorize asks again instead of
    // replaying the error or the code.
    let (status, headers, body) = call(
        &router,
        Method::GET,
        &authorize_uri,
        Some(&sid_cookie),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::SEE_OTHER, "second prompt: {body}");
    assert!(
        headers["location"]
            .to_str()
            .expect("location")
            .starts_with("http://127.0.0.1:1420/consent?"),
        "the one-shot denial was consumed"
    );
}
