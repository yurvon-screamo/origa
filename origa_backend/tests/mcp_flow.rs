#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests: expect() is the assertion language here
//! MCP over HTTP: the token gate (missing, foreign-resource token), the
//! initialize handshake, tools/list, a read tool, the scope gate on a
//! write tool, and the audit row. Skips without `ORIGA_TEST_DATABASE_URL`.
// integration tests: expect() is the assertion language here
mod common;

#[path = "common/jwt.rs"]
mod jwt_helper;

use axum::body::Body;
use axum::extract::{Path, Query};
use axum::http::{Method, Request, StatusCode};
use axum::response::IntoResponse;
use axum::routing::{get, post};
use axum::{Json, Router};
use common::test_database_url;
use http_body_util::BodyExt;
use jwt_helper::access_token;
use origa_backend::db;
use origa_backend::http::AppState;
use origa_backend::learning::LearningStore;
use origa_backend::oauth;
use origa_backend::sessions::ServiceSessions;
use origa_backend::trailbase::TrailBase;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use tower::ServiceExt;

const SUB: &str = "A2rIWFcSTym4bqxjoG0H2Q==";
const ISSUER: &str = "http://127.0.0.1:8787";

#[derive(Default)]
struct MockState {
    row: Option<Value>,
    /// While true, TrailBase refuses every PATCH with 503.
    fail_patches: bool,
}

async fn mock_trailbase(state: Arc<Mutex<MockState>>) -> TrailBase {
    let by_trailbase = state.clone();
    let list = move |Query(query): Query<HashMap<String, String>>,
                     headers: axum::http::HeaderMap| {
        let state = by_trailbase.clone();
        async move {
            if !common::bearer_of(&headers).is_some_and(|t| common::mock_issued(&t)) {
                return StatusCode::UNAUTHORIZED.into_response();
            }
            assert_eq!(
                query.get("filter[trailbase_id][$eq]").map(String::as_str),
                Some(SUB)
            );
            let rows: Vec<Value> = state
                .lock()
                .expect("mock lock")
                .row
                .iter()
                .cloned()
                .collect();
            Json(json!({ "records": rows })).into_response()
        }
    };
    let by_id = state.clone();
    let get_one = move |Path(id): Path<i64>| {
        let state = by_id.clone();
        async move {
            let guard = state.lock().expect("mock lock");
            match &guard.row {
                Some(row) if row["id"].as_i64() == Some(id) => Json(row.clone()).into_response(),
                _ => StatusCode::NOT_FOUND.into_response(),
            }
        }
    };
    let by_patch = state.clone();
    let patch = move |Path(id): Path<i64>, Json(body): Json<Value>| {
        let state = by_patch.clone();
        async move {
            let mut guard = state.lock().expect("mock lock");
            if guard.fail_patches {
                return StatusCode::SERVICE_UNAVAILABLE.into_response();
            }
            let row = guard.row.as_mut().expect("row exists");
            assert_eq!(row["id"].as_i64(), Some(id));
            for (key, value) in body.as_object().expect("object body") {
                row[key] = value.clone();
            }
            StatusCode::OK.into_response()
        }
    };
    let refresh = move |Json(body): Json<Value>| async move {
        if body.get("refresh_token").and_then(Value::as_str) == Some("refresh-1") {
            Json(json!({
                "auth_token": access_token(SUB, "probe@example.org"),
                "refresh_token": "refresh-1"
            }))
            .into_response()
        } else {
            StatusCode::UNAUTHORIZED.into_response()
        }
    };
    let router = Router::new()
        .route(
            "/api/auth/v1/login",
            post(|| async move {
                Json(json!({
                    "auth_token": access_token(SUB, "probe@example.org"),
                    "refresh_token": "refresh-1"
                }))
            }),
        )
        .route("/api/auth/v1/refresh", post(refresh))
        .route("/api/records/v1/domain_user", get(list))
        .route(
            "/api/records/v1/domain_user/{id}",
            get(get_one).patch(patch),
        );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("port");
    let base = format!("http://{}", listener.local_addr().expect("addr"));
    tokio::spawn(async move {
        axum::serve(listener, router).await.expect("mock serves");
    });
    TrailBase::new(&base)
}

fn stored_row() -> Value {
    json!({
        "id": 7,
        "trailbase_id": SUB,
        "username": "probe",
        "email": "probe@example.org",
        "native_language": 0,
        "knowledge_set": "{\"study_cards\":{},\"lesson_history\":[]}",
        "updated_at": "2026-12-31T00:00:00+00:00",
        "imported_sets": "[]",
        "daily_load": 1
    })
}

/// A stored row with a domain-built knowledge set (task #3582 contract
/// tests seed phrase/example cards and history through the domain types).
fn stored_row_with_knowledge_set(knowledge_set: String, native_language: i32) -> Value {
    json!({
        "id": 7,
        "trailbase_id": SUB,
        "username": "probe",
        "email": "probe@example.org",
        "native_language": native_language,
        "knowledge_set": knowledge_set,
        "updated_at": "2026-12-31T00:00:00+00:00",
        "imported_sets": "[]",
        "daily_load": 1
    })
}

/// The local corpus directory, the same resolution the material test used.
fn local_corpus_dir() -> Option<String> {
    std::env::var("ORIGA_CDN_DIR")
        .ok()
        .filter(|v| !v.is_empty())
        .or_else(|| {
            let home = std::env::var("HOME").ok()?;
            let candidate = std::path::Path::new(&home).join("origa-cdn");
            candidate
                .join("manifest.json")
                .exists()
                .then(|| candidate.to_string_lossy().into_owned())
        })
}

/// Dictionary globals install once per process; every corpus test in this
/// binary shares the single load.
async fn ensure_dictionary(dir: &str) {
    static LOADED: tokio::sync::OnceCell<()> = tokio::sync::OnceCell::const_new();
    LOADED
        .get_or_init(|| async {
            origa_backend::dictionary::load(&origa_backend::dictionary::Source::Dir(dir.into()))
                .await
                .expect("dictionary loads");
        })
        .await;
}

/// One MCP tool call; returns the structuredContent (`ok`/`data` or error).
async fn mcp_tool(router: &Router, token: &str, name: &str, arguments: Value) -> Value {
    let (_, body) = call(
        router,
        "/mcp",
        Some(token),
        json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": name, "arguments": arguments } }),
    )
    .await;
    body["result"]["structuredContent"].clone()
}

/// Builds a user with `cards` and serializes its knowledge set for seeding.
fn knowledge_set_json(
    lang: origa::domain::NativeLanguage,
    cards: Vec<origa::domain::Card>,
) -> (String, Vec<origa::domain::StudyCard>) {
    let mut user = origa::domain::User::new("probe@example.org".to_string(), lang, None);
    let mut created = Vec::new();
    for card in cards {
        created.push(user.create_card(card).expect("card creates"));
    }
    (
        serde_json::to_string(user.knowledge_set()).expect("knowledge set serializes"),
        created,
    )
}

/// Finds a serialized study card by its vocabulary word surface.
fn card_value_mut<'a>(ks: &'a mut Value, word: &str) -> &'a mut Value {
    let cards = ks["study_cards"]
        .as_object_mut()
        .expect("study_cards is an object map");
    cards
        .values_mut()
        .find(|card| card["card"]["Vocabulary"]["word"]["text"] == word)
        .unwrap_or_else(|| panic!("no card with word {word}"))
}

/// Sets one card's `next_review_date` in a serialized knowledge set.
fn set_due_date(ks_json: &str, word: &str, due_at_rfc3339: &str) -> String {
    let mut ks: Value = serde_json::from_str(ks_json).expect("ks parses");
    card_value_mut(&mut ks, word)["memory_history"]["current_state"]["next_review_date"] =
        json!(due_at_rfc3339);
    ks.to_string()
}

/// Sets one card's lapses in a serialized knowledge set.
fn set_lapses(ks_json: &str, word: &str, lapses: u32) -> String {
    let mut ks: Value = serde_json::from_str(ks_json).expect("ks parses");
    card_value_mut(&mut ks, word)["memory_history"]["lapses"] = json!(lapses);
    ks.to_string()
}

async fn app(url: &str, mock_state: Arc<Mutex<MockState>>) -> (Router, Arc<oauth::HostState>) {
    app_with_source(
        url,
        mock_state,
        origa_backend::dictionary::Source::http("https://cdn.example.org"),
    )
    .await
}

async fn app_with_source(
    url: &str,
    mock_state: Arc<Mutex<MockState>>,
    dictionary_source: origa_backend::dictionary::Source,
) -> (Router, Arc<oauth::HostState>) {
    app_with_analytics(url, mock_state, dictionary_source, None).await
}

/// `analytics`: `(base_url, website_id)` of a stub Umami, or `None` for
/// the disabled-analytics default (task origa#3593).
async fn app_with_analytics(
    url: &str,
    mock_state: Arc<Mutex<MockState>>,
    dictionary_source: origa_backend::dictionary::Source,
    analytics: Option<(String, String)>,
) -> (Router, Arc<oauth::HostState>) {
    db::migrations::migrate(url, 7_316_500_005)
        .await
        .expect("migrations");
    let db = db::Db::new(db::pool(url).expect("pool"));
    let trailbase = mock_trailbase(mock_state).await;
    let sessions = ServiceSessions::new(
        trailbase.clone(),
        Some("service@example.org".into()),
        Some("service-pw".into()),
    );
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
        migration_lock_key: 7_316_500_005,
        mcp_umami_website_id: analytics.as_ref().map(|(_, site)| site.clone()),
        mcp_umami_base_url: analytics
            .as_ref()
            .map_or_else(|| "https://umami.origa.jp".into(), |(base, _)| base.clone()),
        mcp_umami_probe: false,
    };
    let host = oauth::build(&config, &db, trailbase.clone())
        .await
        .expect("oauth build");
    let state = Arc::new(AppState {
        db,
        trailbase: trailbase.clone(),
        sessions: sessions.clone(),
        learning: LearningStore::new(trailbase, sessions),
        oauth: host.clone(),
        dictionary_source,
    });
    (build_router(state), host)
}

fn build_router(state: Arc<AppState>) -> Router {
    origa_backend::http::router(state)
}

async fn call(
    router: &Router,
    uri: &str,
    token: Option<&str>,
    payload: Value,
) -> (StatusCode, Value) {
    let mut builder = Request::builder()
        .method(Method::POST)
        .uri(uri)
        .header("content-type", "application/json");
    if let Some(token) = token {
        builder = builder.header("authorization", format!("Bearer {token}"));
    }
    let request = builder
        .body(Body::from(payload.to_string()))
        .expect("request builds");
    let response = router
        .clone()
        .oneshot(request)
        .await
        .expect("service answers");
    let status = response.status();
    let bytes = response
        .into_body()
        .collect()
        .await
        .expect("body")
        .to_bytes();
    let value: Value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    (status, value)
}

async fn register_client(router: &Router) -> String {
    let (status, body) = call(
        router,
        "/register",
        None,
        json!({
            "client_name": "MCP Test Bot",
            "redirect_uris": ["https://client.example.org/callback"],
            "grant_types": ["authorization_code", "refresh_token"],
            "response_types": ["code"],
            "scope": "read review write",
            "token_endpoint_auth_method": "none"
        }),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "register: {body}");
    body["client_id"].as_str().expect("client_id").to_string()
}

async fn seed_token(
    host: &oauth::HostState,
    client_id: &str,
    token: &str,
    scope: &str,
    resource: &str,
) {
    use oauth_as::Storage;
    let now = std::time::SystemTime::now();
    let mut record = oauth_as::IssuedToken::new(
        token.to_string(),
        oauth_as::ClientId::new(client_id.to_string()),
        Some(SUB.to_string()),
        oauth_as::ScopeSet::from_tokens(scope.split_whitespace()).expect("scopes parse"),
        now,
        now + std::time::Duration::from_secs(3600),
    );
    record.resource = vec![resource.to_string()];
    record.grant_established_at = now;
    let outcome = host
        .server
        .store()
        .put_token(record)
        .await
        .expect("put token");
    assert!(
        matches!(outcome, oauth_as::WriteOutcome::Applied),
        "token stored"
    );
}

#[tokio::test]
async fn mcp_gate_and_tools() {
    let Some(url) = test_database_url() else {
        eprintln!("[skip] ORIGA_TEST_DATABASE_URL is not set");
        return;
    };
    let mock_state = Arc::new(Mutex::new(MockState {
        row: Some(stored_row()),
        fail_patches: Default::default(),
    }));
    let (router, host) = app(&url, mock_state.clone()).await;
    let client_id = register_client(&router).await;
    seed_token(
        &host,
        &client_id,
        "read-token",
        "read",
        &format!("{ISSUER}/mcp"),
    )
    .await;
    seed_token(
        &host,
        &client_id,
        "full-token",
        "read review write",
        &format!("{ISSUER}/mcp"),
    )
    .await;
    seed_token(
        &host,
        &client_id,
        "foreign-token",
        "read review write",
        "https://evil.example.org/mcp",
    )
    .await;

    // No token: unauthorized with a metadata hint.
    let (status, _) = call(
        &router,
        "/mcp",
        None,
        json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" }),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    // A token bound to another resource: unauthorized.
    let (status, _) = call(
        &router,
        "/mcp",
        Some("foreign-token"),
        json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" }),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    // Initialize answers with our protocol versions and instructions.
    let (status, body) = call(
        &router,
        "/mcp",
        Some("read-token"),
        json!({
            "jsonrpc": "2.0", "id": 1, "method": "initialize",
            "params": { "protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": { "name": "test" } }
        }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "initialize: {body}");
    assert_eq!(body["result"]["protocolVersion"], "2025-06-18");
    assert!(
        body["result"]["instructions"]
            .as_str()
            .expect("instructions")
            .contains("Origa")
    );

    // tools/list shows the read tools.
    let (status, body) = call(
        &router,
        "/mcp",
        Some("read-token"),
        json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "tools/list: {body}");
    let names: Vec<&str> = body["result"]["tools"]
        .as_array()
        .expect("tools array")
        .iter()
        .filter_map(|tool| tool["name"].as_str())
        .collect();
    assert!(names.contains(&"get_profile"), "tools: {names:?}");

    // A read tool answers for the token's user.
    let (status, body) = call(
        &router,
        "/mcp",
        Some("read-token"),
        json!({ "jsonrpc": "2.0", "id": 3, "method": "tools/call", "params": { "name": "get_profile", "arguments": {} } }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "get_profile: {body}");
    let structured = &body["result"]["structuredContent"];
    assert_eq!(structured["ok"], true, "profile: {body}");
    assert_eq!(structured["data"]["cards_total"], 0);
    assert_eq!(structured["snapshot_at"], "2026-12-31T00:00:00+00:00");

    // The write tool is refused for a read-only token.
    let (status, body) = call(
        &router,
        "/mcp",
        Some("read-token"),
        json!({ "jsonrpc": "2.0", "id": 4, "method": "tools/call", "params": { "name": "set_goal", "arguments": { "daily_load": "hard" } } }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "set_goal read-only: {body}");
    assert_eq!(
        body["result"]["structuredContent"]["error"]["code"],
        "forbidden_scope"
    );

    // With the write scope it lands and the mock row changes.
    let (status, body) = call(
        &router,
        "/mcp",
        Some("full-token"),
        json!({ "jsonrpc": "2.0", "id": 5, "method": "tools/call", "params": { "name": "set_goal", "arguments": { "daily_load": "hard" } } }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "set_goal: {body}");
    assert_eq!(
        body["result"]["structuredContent"]["ok"], true,
        "set_goal structured: {body}"
    );
    assert_eq!(
        mock_state
            .lock()
            .expect("mock lock")
            .row
            .as_ref()
            .expect("row")["daily_load"],
        3
    );

    // Every call left an audit row.
    let db = db::Db::new(db::pool(&url).expect("pool"));
    let client = db.pool().get().await.expect("pool client");
    let count: i64 = client
        .query_one(
            "SELECT count(*) FROM audit_log WHERE trailbase_id = $1",
            &[&SUB],
        )
        .await
        .expect("audit count")
        .get(0);
    assert!(count >= 3, "audit rows: {count}");
}

/// One GET without a body; returns the status and the Location header.
async fn get_uri(router: &Router, uri: &str, cookie: Option<&str>) -> (StatusCode, Option<String>) {
    let mut builder = Request::builder().method(Method::GET).uri(uri);
    if let Some(cookie) = cookie {
        builder = builder.header("cookie", cookie);
    }
    let response = router
        .clone()
        .oneshot(builder.body(Body::empty()).expect("request builds"))
        .await
        .expect("service answers");
    let status = response.status();
    let location = response
        .headers()
        .get(axum::http::header::LOCATION)
        .and_then(|v| v.to_str().ok())
        .map(str::to_string);
    (status, location)
}

/// The bridge the application login performs: a top-level form POST of
/// the TrailBase pair. Returns the planted backend session cookie.
async fn sign_in(router: &Router) -> String {
    let request = Request::builder()
        .method(Method::POST)
        .uri("/oauth/session")
        .header("content-type", "application/x-www-form-urlencoded")
        .body(Body::from(format!(
            "auth_token={}&next=%2Foauth%2Fconnections",
            access_token(SUB, "probe@example.org")
        )))
        .expect("request builds");
    let response = router
        .clone()
        .oneshot(request)
        .await
        .expect("service answers");
    assert_eq!(response.status(), StatusCode::SEE_OTHER);
    response
        .headers()
        .get("set-cookie")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.split(';').next())
        .expect("session cookie")
        .to_string()
}

#[tokio::test]
async fn anonymous_authorize_goes_to_login_then_mints_a_code() {
    let Some(url) = test_database_url() else {
        eprintln!("[skip] ORIGA_TEST_DATABASE_URL is not set");
        return;
    };
    let mock_state = Arc::new(Mutex::new(MockState {
        row: Some(stored_row()),
        fail_patches: Default::default(),
    }));
    let (router, _host) = app(&url, mock_state).await;
    let client_id = register_client(&router).await;
    let (verifier, challenge) = pkce_pair();
    let redirect_uri = "https://client.example.org/callback";
    let authorize_uri = format!(
        "/authorize?response_type=code&client_id={client_id}&redirect_uri={}&scope=read&code_challenge={challenge}&code_challenge_method=S256&state=s",
        percent_encode(redirect_uri)
    );

    // Anonymous: sent to the application login, the authorize URI kept
    // as an absolute `next` on this host's origin.
    let (status, location) = get_uri(&router, &authorize_uri, None).await;
    assert_eq!(
        status,
        StatusCode::SEE_OTHER,
        "anonymous /authorize redirects: {location:?}"
    );
    let location = location.expect("location");
    assert!(
        location.starts_with(
            "http://127.0.0.1:1420/login?next=http%3A%2F%2F127.0.0.1%3A8787%2Fauthorize"
        ),
        "location: {location}"
    );

    // Signed in (bridge): authorize redirects to the application's
    // consent screen carrying client, name, scope and return target.
    let cookie = sign_in(&router).await;
    let (status, location) = get_uri(&router, &authorize_uri, Some(&cookie)).await;
    assert_eq!(
        status,
        StatusCode::SEE_OTHER,
        "consent redirect: {location:?}"
    );
    let location = location.expect("consent location");
    assert!(
        location.starts_with("http://127.0.0.1:1420/consent?"),
        "consent lives in the application: {location}"
    );
    assert!(
        location.contains(&format!("client_id={client_id}")),
        "{location}"
    );
    assert!(
        location.contains("MCP%20Test%20Bot"),
        "the registered name rides along: {location}"
    );
    assert!(location.contains("return_to=%2Fauthorize"), "{location}");

    // The consent screen answers with the JSON call (Bearer pair).
    let (status, body) = call(
        &router,
        "/oauth/consent",
        Some(&access_token(SUB, "probe@example.org")),
        json!({ "client_id": client_id, "scope": "read", "decision": "once" }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "consent submit: {body}");
    let request = Request::builder()
        .method(Method::GET)
        .uri(&authorize_uri)
        .header("cookie", &cookie)
        .body(Body::empty())
        .expect("request builds");
    let response = router
        .clone()
        .oneshot(request)
        .await
        .expect("service answers");
    assert!(
        response.status().is_redirection(),
        "authorize after consent"
    );
    let location = response
        .headers()
        .get(axum::http::header::LOCATION)
        .and_then(|v| v.to_str().ok())
        .expect("location")
        .to_string();
    assert!(
        location.starts_with("https://client.example.org/callback?code="),
        "code minted: {location}"
    );
    let _ = verifier;

    // The approval was one-shot: a fresh authorize asks again.
    let (status, location) = get_uri(&router, &authorize_uri, Some(&cookie)).await;
    assert_eq!(
        status,
        StatusCode::SEE_OTHER,
        "second authorize: {location:?}"
    );
    assert!(
        location
            .expect("location")
            .starts_with("http://127.0.0.1:1420/consent?"),
        "the one-shot approval was consumed"
    );
}

fn pkce_pair() -> (String, String) {
    let verifier = "test-verifier-0123456789-abcdefghijklmnopqrstuvwxyz-0123456789".to_string();
    use sha2::Digest;
    let digest = sha2::Sha256::digest(verifier.as_bytes());
    (
        verifier,
        origa_backend::trailbase::jwt::encode_base64url(&digest),
    )
}

#[tokio::test]
async fn revoked_consent_kills_the_access_token_and_tool_contract() {
    let Some(url) = test_database_url() else {
        eprintln!("[skip] ORIGA_TEST_DATABASE_URL is not set");
        return;
    };
    let mock_state = Arc::new(Mutex::new(MockState {
        row: Some(stored_row()),
        fail_patches: Default::default(),
    }));
    let (router, host) = app(&url, mock_state).await;
    let client_id = register_client(&router).await;
    let client = oauth_as::ClientId::new(client_id.clone());
    let scope = oauth_as::ScopeSet::from_tokens(["read", "review", "write"]).expect("scopes");
    let consent = oauth_as::consent::ConsentRecord {
        consent_id: "consent-probe".to_string().into_boxed_str(),
        client_id: client.clone(),
        subject: SUB.to_string().into_boxed_str(),
        scope,
        resource: vec![],
        granted_at: std::time::SystemTime::now(),
        authentication: None,
    };
    use oauth_as::Storage;
    host.server
        .store()
        .put_consent(consent.clone())
        .await
        .expect("consent");
    // A token bound to this client and subject: what a chat bot holds.
    seed_token(
        &host,
        &client_id,
        "bot-token",
        "read review write",
        &format!("{ISSUER}/mcp"),
    )
    .await;

    let (status, body) = call(
        &router,
        "/mcp",
        Some("bot-token"),
        json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": "get_profile", "arguments": {} } }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "before revoke: {body}");
    assert_eq!(
        body["result"]["structuredContent"]["ok"], true,
        "before revoke: {body}"
    );

    // The connections JSON shows when the access was granted (today).
    let _cookie = sign_in(&router).await;
    let request = Request::builder()
        .method(Method::GET)
        .uri("/oauth/connections")
        .header(
            "authorization",
            format!("Bearer {}", access_token(SUB, "probe@example.org")),
        )
        .body(Body::empty())
        .expect("request builds");
    let response = router
        .clone()
        .oneshot(request)
        .await
        .expect("service answers");
    assert_eq!(response.status(), StatusCode::OK, "connections JSON");
    let bytes = response
        .into_body()
        .collect()
        .await
        .expect("body")
        .to_bytes();
    let page = String::from_utf8_lossy(&bytes).into_owned();
    assert!(
        page.contains(&chrono::Utc::now().date_naive().to_string()),
        "the connections JSON shows the grant date: {page}"
    );
    assert!(page.contains("MCP Test Bot"), "the client name: {page}");

    // A forged bearer lists nothing.
    let request = Request::builder()
        .method(Method::GET)
        .uri("/oauth/connections")
        .header("authorization", "Bearer forged-token")
        .body(Body::empty())
        .expect("request builds");
    let response = router
        .clone()
        .oneshot(request)
        .await
        .expect("service answers");
    assert_eq!(
        response.status(),
        StatusCode::UNAUTHORIZED,
        "forged pair refused"
    );

    // Revoking a consent that is not the caller's is refused (404) ...
    let (status, body) = call(
        &router,
        "/oauth/connections/revoke",
        Some(&access_token(SUB, "probe@example.org")),
        json!({ "consent_id": "someone-elses" }),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND, "foreign consent id: {body}");
    // ... and revoking the caller's own consent works over HTTP.
    let (status, body) = call(
        &router,
        "/oauth/connections/revoke",
        Some(&access_token(SUB, "probe@example.org")),
        json!({ "consent_id": "consent-probe" }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "http revoke: {body}");

    // The user revokes the connection (JSON).
    let now = std::time::SystemTime::now();
    host.server
        .store()
        .revoke_consent(
            &consent.consent_id,
            oauth_as::RevocationWindow {
                recorded_at: now,
                until: now + std::time::Duration::from_secs(60),
            },
        )
        .await
        .expect("revoke");

    let (status, _) = call(
        &router,
        "/mcp",
        Some("bot-token"),
        json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": { "name": "get_profile", "arguments": {} } }),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED, "revoked token is refused");

    // Tool contract: a failed tool answers a structured error, not a JSON-RPC error.
    seed_token(
        &host,
        &client_id,
        "fresh-token",
        "read",
        &format!("{ISSUER}/mcp"),
    )
    .await;
    let (status, body) = call(
        &router,
        "/mcp",
        Some("fresh-token"),
        json!({ "jsonrpc": "2.0", "id": 3, "method": "tools/call", "params": { "name": "rate_card", "arguments": { "id": "01ARZ3NDEKTSV4RRFFQ69G5FAV", "rating": "good" } } }),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::OK,
        "forbidden scope is a tool result: {body}"
    );
    assert_eq!(body["result"]["isError"], true, "{body}");
    assert_eq!(
        body["result"]["structuredContent"]["error"]["code"],
        "forbidden_scope"
    );
    assert_eq!(body["result"]["structuredContent"]["error"]["retry"], false);

    let (status, body) = call(
        &router,
        "/mcp",
        Some("fresh-token"),
        json!({ "jsonrpc": "2.0", "id": 4, "method": "tools/call", "params": { "name": "get_due_queue", "arguments": { "limit": 5 } } }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(
        body["result"]["structuredContent"]["data"]["next_cursor"],
        serde_json::Value::Null
    );
}

fn percent_encode(value: &str) -> String {
    let mut out = String::new();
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

/// Cards carry front/back/status/due_at, and material of every kind goes in
/// (plan, appendix A). Needs the local corpus: the dictionary builds cards.
#[tokio::test]
async fn material_of_every_kind_and_card_fields() {
    let Some(url) = test_database_url() else {
        eprintln!("[skip] ORIGA_TEST_DATABASE_URL is not set");
        return;
    };
    let dir = std::env::var("ORIGA_CDN_DIR")
        .ok()
        .filter(|v| !v.is_empty())
        .or_else(|| {
            let home = std::env::var("HOME").ok()?;
            let candidate = std::path::Path::new(&home).join("origa-cdn");
            candidate
                .join("manifest.json")
                .exists()
                .then(|| candidate.to_string_lossy().into_owned())
        });
    let Some(dir) = dir else {
        eprintln!("[skip] local corpus not found");
        return;
    };
    ensure_dictionary(&dir).await;
    let mock_state = Arc::new(Mutex::new(MockState {
        row: Some(stored_row()),
        fail_patches: Default::default(),
    }));
    let (router, host) = app(&url, mock_state.clone()).await;
    let client_id = register_client(&router).await;
    seed_token(
        &host,
        &client_id,
        "w-token",
        "read review write",
        &format!("{ISSUER}/mcp"),
    )
    .await;

    let (status, body) = call(
        &router,
        "/mcp",
        Some("w-token"),
        json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": "add_material", "arguments": { "items": [
            { "kind": "kanji", "surface": "日" },
            { "kind": "vocabulary", "surface": "食べる" },
            { "kind": "vocabulary", "surface": "zzqqxxnotaword" },
            { "kind": "counter", "surface": "つ" }
        ] } } }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let data = &body["result"]["structuredContent"]["data"];
    assert_eq!(
        data["created"].as_array().expect("created").len(),
        3,
        "{data}"
    );
    assert_eq!(
        data["skipped"].as_array().expect("skipped").len(),
        1,
        "{data}"
    );
    let kanji = data["created"]
        .as_array()
        .expect("created")
        .iter()
        .find(|card| card["kind"] == "kanji")
        .expect("kanji created")
        .clone();
    assert_eq!(kanji["front"], "日");
    assert_ne!(kanji["back"], "", "the back carries the meaning");
    assert_eq!(kanji["status"], "new");
    // A new card has no schedule yet: the domain keeps no due date for it.
    assert_eq!(kanji["due_at"], serde_json::Value::Null, "{kanji}");
    assert_eq!(kanji["due"], false, "{kanji}");

    let (_, body) = call(
        &router,
        "/mcp",
        Some("w-token"),
        json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": { "name": "get_user_material", "arguments": { "kind": "kanji", "limit": 1 } } }),
    )
    .await;
    let data = &body["result"]["structuredContent"]["data"];
    assert_eq!(data["cards"].as_array().expect("cards").len(), 1, "{data}");
    assert_eq!(data["cards"][0]["front"], "日");
    assert_eq!(
        data["next_cursor"],
        serde_json::Value::Null,
        "one card: no next page"
    );

    // Tools/list matches the implementation (plan appendix A).
    let (_, body) = call(
        &router,
        "/mcp",
        Some("w-token"),
        json!({ "jsonrpc": "2.0", "id": 5, "method": "tools/list" }),
    )
    .await;
    let tools = body["result"]["tools"].as_array().expect("tools");
    let schema = |name: &str| {
        tools
            .iter()
            .find(|tool| tool["name"] == name)
            .unwrap_or_else(|| panic!("{name} listed"))["inputSchema"]
            .clone()
    };
    assert!(
        schema("submit_mock_test")["required"]
            .as_array()
            .expect("required")
            .contains(&json!("test_id"))
    );
    assert!(schema("get_stats")["properties"].get("period").is_some());
    assert!(schema("get_due_queue")["properties"].get("date").is_some());
    assert!(schema("get_insights")["properties"].get("period").is_some());
    assert!(
        schema("set_goal")["properties"]
            .get("minutes_per_day")
            .is_some()
    );
    assert!(
        schema("set_goal")["required"].is_null(),
        "daily_load alone is not required"
    );
    assert!(
        schema("add_material")["properties"]["items"]["items"]["properties"]
            .get("kind")
            .is_some()
    );
    assert!(
        schema("commit_cards")["properties"]["cards"]["items"]["properties"]
            .get("kind")
            .is_some()
    );
    assert!(schema("list_sets")["properties"].get("cursor").is_some());
    assert!(schema("mine_text")["properties"].get("cursor").is_some());

    // Prompts capability: list and get in the caller's language.
    let (_, body) = call(
        &router,
        "/mcp",
        Some("w-token"),
        json!({ "jsonrpc": "2.0", "id": 6, "method": "prompts/list" }),
    )
    .await;
    let names: Vec<&str> = body["result"]["prompts"]
        .as_array()
        .expect("prompts")
        .iter()
        .map(|prompt| prompt["name"].as_str().expect("name"))
        .collect();
    assert_eq!(names, ["today", "mine", "mock-test"]);
    let (_, body) = call(
        &router,
        "/mcp",
        Some("w-token"),
        json!({ "jsonrpc": "2.0", "id": 7, "method": "prompts/get", "params": { "name": "nope" } }),
    )
    .await;
    assert_eq!(body["error"]["code"], -32602, "{body}");

    // A target the app does not store is refused, not echoed back.
    let (_, body) = call(
        &router,
        "/mcp",
        Some("w-token"),
        json!({ "jsonrpc": "2.0", "id": 8, "method": "tools/call", "params": { "name": "set_goal", "arguments": { "daily_load": "light", "target_date": "2027-03-01" } } }),
    )
    .await;
    assert_eq!(
        body["result"]["structuredContent"]["error"]["code"], "invalid_argument",
        "{body}"
    );
    let (_, body) = call(
        &router,
        "/mcp",
        Some("w-token"),
        json!({ "jsonrpc": "2.0", "id": 9, "method": "tools/call", "params": { "name": "set_goal", "arguments": { "minutes_per_day": 30 } } }),
    )
    .await;
    assert_eq!(body["result"]["structuredContent"]["ok"], true, "{body}");

    // A mock test takes only its own card ids, and only once.
    let card = kanji["id"].as_str().expect("card id").to_string();
    for _ in 0..2 {
        call(
            &router,
            "/mcp",
            Some("w-token"),
            json!({ "jsonrpc": "2.0", "id": 10, "method": "tools/call", "params": { "name": "rate_card", "arguments": { "id": card, "rating": "again" } } }),
        )
        .await;
    }
    let (_, body) = call(
        &router,
        "/mcp",
        Some("w-token"),
        json!({ "jsonrpc": "2.0", "id": 11, "method": "tools/call", "params": { "name": "create_mock_test", "arguments": { "target_jlpt": "N5", "size": 1 } } }),
    )
    .await;
    let test_id = body["result"]["structuredContent"]["data"]["test_id"]
        .as_str()
        .unwrap_or_else(|| panic!("test id: {body}"))
        .to_string();
    let (_, body) = call(
        &router,
        "/mcp",
        Some("w-token"),
        json!({ "jsonrpc": "2.0", "id": 12, "method": "tools/call", "params": { "name": "submit_mock_test", "arguments": { "test_id": test_id, "answers": [{ "id": "01ARZ3NDEKTSV4RRFFQ69G5FAV", "correct": true }] } } }),
    )
    .await;
    assert_eq!(
        body["result"]["structuredContent"]["error"]["code"], "invalid_argument",
        "an id outside the test: {body}"
    );
    let (_, body) = call(
        &router,
        "/mcp",
        Some("w-token"),
        json!({ "jsonrpc": "2.0", "id": 13, "method": "tools/call", "params": { "name": "submit_mock_test", "arguments": { "test_id": test_id, "answers": [{ "id": card, "correct": true }] } } }),
    )
    .await;
    assert_eq!(body["result"]["structuredContent"]["ok"], true, "{body}");
    let (_, body) = call(
        &router,
        "/mcp",
        Some("w-token"),
        json!({ "jsonrpc": "2.0", "id": 14, "method": "tools/call", "params": { "name": "submit_mock_test", "arguments": { "test_id": test_id, "answers": [{ "id": card, "correct": true }] } } }),
    )
    .await;
    assert_eq!(
        body["result"]["structuredContent"]["error"]["code"], "already_submitted",
        "{body}"
    );

    // A submit whose rating write fails is not spent: the first answer asks
    // for a retry, the second one lands.
    let (_, body) = call(
        &router,
        "/mcp",
        Some("w-token"),
        json!({ "jsonrpc": "2.0", "id": 15, "method": "tools/call", "params": { "name": "create_mock_test", "arguments": { "target_jlpt": "N5", "size": 1 } } }),
    )
    .await;
    let test_id = body["result"]["structuredContent"]["data"]["test_id"]
        .as_str()
        .unwrap_or_else(|| panic!("second test id: {body}"))
        .to_string();
    mock_state.lock().expect("mock lock").fail_patches = true;
    let (_, body) = call(
        &router,
        "/mcp",
        Some("w-token"),
        json!({ "jsonrpc": "2.0", "id": 16, "method": "tools/call", "params": { "name": "submit_mock_test", "arguments": { "test_id": test_id, "answers": [{ "id": card, "correct": false }] } } }),
    )
    .await;
    let error = &body["result"]["structuredContent"]["error"];
    assert_eq!(
        error["retry"], true,
        "a failed write asks for a retry: {body}"
    );
    mock_state.lock().expect("mock lock").fail_patches = false;
    let (_, body) = call(
        &router,
        "/mcp",
        Some("w-token"),
        json!({ "jsonrpc": "2.0", "id": 17, "method": "tools/call", "params": { "name": "submit_mock_test", "arguments": { "test_id": test_id, "answers": [{ "id": card, "correct": false }] } } }),
    )
    .await;
    assert_eq!(
        body["result"]["structuredContent"]["ok"], true,
        "the retry after the failed write lands: {body}"
    );

    // Unknown tool is a JSON-RPC error; an invalid argument is a tool error.
    let (status, body) = call(
        &router,
        "/mcp",
        Some("w-token"),
        json!({ "jsonrpc": "2.0", "id": 3, "method": "tools/call", "params": { "name": "no_such_tool" } }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["error"]["code"], -32602, "{body}");
    let (_, body) = call(
        &router,
        "/mcp",
        Some("w-token"),
        json!({ "jsonrpc": "2.0", "id": 4, "method": "tools/call", "params": { "name": "add_material", "arguments": { "items": "x" } } }),
    )
    .await;
    assert_eq!(
        body["result"]["structuredContent"]["error"]["code"], "invalid_argument",
        "{body}"
    );
    assert_eq!(
        body["result"]["structuredContent"]["error"]["retry"], false,
        "{body}"
    );
}
/// Slice 1 (items 6, 7): the card projection carries readings, translation
/// lists, kanji readings, counter readings and grammar examples.
#[tokio::test]
async fn card_projection_carries_readings_and_translation_lists() {
    let Some(url) = test_database_url() else {
        eprintln!("[skip] ORIGA_TEST_DATABASE_URL is not set");
        return;
    };
    let Some(dir) = local_corpus_dir() else {
        eprintln!("[skip] local corpus not found");
        return;
    };
    ensure_dictionary(&dir).await;
    let mock_state = Arc::new(Mutex::new(MockState {
        row: Some(stored_row()),
        fail_patches: Default::default(),
    }));
    let (router, host) = app(&url, mock_state).await;
    let client_id = register_client(&router).await;
    seed_token(
        &host,
        &client_id,
        "rw-token",
        "read review write",
        &format!("{ISSUER}/mcp"),
    )
    .await;

    // A word with at least two English translations in the corpus.
    let lang = origa::domain::NativeLanguage::English;
    let word = ["食べる", "見る", "行く", "話す", "手", "大きい", "猫"]
        .into_iter()
        .find(|w| {
            origa::dictionary::vocabulary::get_translations(w, &lang).is_some_and(|t| t.len() >= 2)
        })
        .expect("a corpus word with two translations");
    let expected =
        origa::dictionary::vocabulary::get_translations(word, &lang).expect("translations");
    let created = mcp_tool(
        &router,
        "rw-token",
        "add_material",
        json!({ "items": [
            { "kind": "vocabulary", "surface": word },
            { "kind": "kanji", "surface": "日" },
            { "kind": "counter", "surface": "つ" },
        ] }),
    )
    .await;
    assert_eq!(created["ok"], true, "{created}");
    let cards = created["data"]["created"]
        .as_array()
        .expect("created")
        .clone();
    assert_eq!(cards.len(), 3, "{created}");

    let vocab = cards
        .iter()
        .find(|c| c["kind"] == "vocabulary")
        .expect("vocab");
    let answers: Vec<String> = vocab["answers"]
        .as_array()
        .expect("answers is a list")
        .iter()
        .map(|a| a.as_str().expect("answer text").to_string())
        .collect();
    assert_eq!(
        answers, expected,
        "answers mirrors the dictionary list: {vocab}"
    );
    assert_eq!(vocab["back"], answers.join(", "), "{vocab}");
    assert!(
        vocab["reading"].as_str().is_some_and(|r| !r.is_empty()),
        "vocabulary reading present: {vocab}"
    );

    let kanji = cards.iter().find(|c| c["kind"] == "kanji").expect("kanji");
    let on: Vec<&str> = kanji["on_readings"]
        .as_array()
        .expect("on_readings")
        .iter()
        .map(|v| v.as_str().expect("on"))
        .collect();
    let kun: Vec<&str> = kanji["kun_readings"]
        .as_array()
        .expect("kun_readings")
        .iter()
        .map(|v| v.as_str().expect("kun"))
        .collect();
    assert!(
        on.iter().any(|r| r.contains("ニチ")),
        "on readings of 日: {kanji}"
    );
    assert!(
        kun.iter().any(|r| r.contains("ひ")),
        "kun readings of 日: {kanji}"
    );

    let counter = cards
        .iter()
        .find(|c| c["kind"] == "counter")
        .expect("counter");
    let readings = counter["readings"].as_array().expect("counter readings");
    assert!(
        readings.len() >= 5,
        "counter bindings listed whole: {counter}"
    );
    assert!(
        readings
            .iter()
            .any(|r| r["number"] == 1 && r["reading"] == "ひとつ"),
        "{counter}"
    );

    // Grammar cards carry the rule examples.
    let rule = origa::dictionary::grammar::iter_grammar_rules()
        .next()
        .expect("a grammar rule");
    let created = mcp_tool(
        &router,
        "rw-token",
        "add_material",
        json!({ "items": [{ "kind": "grammar", "grammar_rule_id": rule.rule_id().to_string() }] }),
    )
    .await;
    let grammar = &created["data"]["created"][0];
    assert_eq!(
        created["data"]["created"]
            .as_array()
            .expect("created")
            .len(),
        1,
        "{created}"
    );
    assert!(
        grammar["examples"].as_str().is_some_and(|e| !e.is_empty()),
        "grammar examples present: {grammar}"
    );
}
/// Slice 2 (items 2, 3): phrase and example cards render their sentence
/// text and translation, loaded lazily from the corpus source.
#[tokio::test]
async fn phrase_and_example_cards_render_sentence_text() {
    let Some(url) = test_database_url() else {
        eprintln!("[skip] ORIGA_TEST_DATABASE_URL is not set");
        return;
    };
    let Some(dir) = local_corpus_dir() else {
        eprintln!("[skip] local corpus not found");
        return;
    };
    ensure_dictionary(&dir).await;
    let phrase_entry = origa::dictionary::phrase::iter_index_entries()
        .expect("phrase index installed at startup")
        .next()
        .expect("index has a phrase");
    let phrase_id = *phrase_entry.id();
    let (word, sentence_id) = ["家族", "忙しい", "犬", "日本", "猫"]
        .into_iter()
        .find_map(|w| {
            origa::dictionary::example::get_word_example_refs(w)
                .first()
                .map(|r| (w.to_string(), r.sentence_id()))
        })
        .expect("a word with example refs");
    let (ks, _) = knowledge_set_json(
        origa::domain::NativeLanguage::English,
        vec![
            origa::domain::Card::Phrase(origa::domain::PhraseCard::new(phrase_id)),
            origa::domain::Card::Example(origa::domain::ExampleCard::new(
                word.clone(),
                sentence_id,
            )),
        ],
    );
    let mock_state = Arc::new(Mutex::new(MockState {
        row: Some(stored_row_with_knowledge_set(ks, 0)),
        fail_patches: Default::default(),
    }));
    let (router, host) = app_with_source(
        &url,
        mock_state,
        origa_backend::dictionary::Source::Dir(dir.clone().into()),
    )
    .await;
    let client_id = register_client(&router).await;
    seed_token(
        &host,
        &client_id,
        "r-token",
        "read",
        &format!("{ISSUER}/mcp"),
    )
    .await;

    let phrases = mcp_tool(
        &router,
        "r-token",
        "get_user_material",
        json!({ "kind": "phrase" }),
    )
    .await;
    let phrase = &phrases["data"]["cards"][0];
    assert_eq!(
        phrases["data"]["cards"].as_array().expect("cards").len(),
        1,
        "{phrases}"
    );
    assert!(
        !phrase["front"].as_str().unwrap_or("").is_empty(),
        "phrase front: {phrase}"
    );
    assert!(
        !phrase["back"].as_str().unwrap_or("").is_empty(),
        "phrase back: {phrase}"
    );
    assert_ne!(
        phrase["front"], phrase["back"],
        "phrase sides differ: {phrase}"
    );

    let examples = mcp_tool(
        &router,
        "r-token",
        "get_user_material",
        json!({ "kind": "example" }),
    )
    .await;
    let example = &examples["data"]["cards"][0];
    assert_eq!(example["word"], word, "{example}");
    assert_ne!(
        example["front"], word,
        "example front is the sentence, not the word: {example}"
    );
    assert!(
        example["front"].as_str().unwrap_or("").contains("。"),
        "{example}"
    );
    assert!(
        !example["back"].as_str().unwrap_or("").is_empty(),
        "{example}"
    );
    assert_ne!(example["front"], example["back"], "{example}");
}
/// Slice 3 (items 1, 4, 5): the due queue buckets due-today, backlog and
/// new cards; new cards are out unless explicitly requested.
#[tokio::test]
async fn due_queue_buckets_and_excludes_new_by_default() {
    let Some(url) = test_database_url() else {
        eprintln!("[skip] ORIGA_TEST_DATABASE_URL is not set");
        return;
    };
    let Some(dir) = local_corpus_dir() else {
        eprintln!("[skip] local corpus not found");
        return;
    };
    ensure_dictionary(&dir).await;
    let lang = origa::domain::NativeLanguage::English;
    let mut user = origa::domain::User::new("probe@example.org".to_string(), lang, None);
    let today_card = user
        .create_card(origa::domain::Card::Vocabulary(
            origa::domain::VocabularyCard::from_known_word("食べる", &lang).expect("word"),
        ))
        .expect("today card");
    let backlog_card = user
        .create_card(origa::domain::Card::Vocabulary(
            origa::domain::VocabularyCard::from_known_word("行く", &lang).expect("word"),
        ))
        .expect("backlog card");
    let older_backlog_card = user
        .create_card(origa::domain::Card::Vocabulary(
            origa::domain::VocabularyCard::from_known_word("帰る", &lang).expect("word"),
        ))
        .expect("older backlog card");
    let _new_card = user
        .create_card(origa::domain::Card::Vocabulary(
            origa::domain::VocabularyCard::from_known_word("猫", &lang).expect("word"),
        ))
        .expect("new card");
    for id in [
        today_card.card_id(),
        backlog_card.card_id(),
        older_backlog_card.card_id(),
    ] {
        user.rate_card(
            *id,
            origa::domain::Rating::Again,
            origa::domain::RateMode::StandardLesson,
            origa::domain::RatingContext::Explicit,
        )
        .expect("rates again");
    }
    let mut ks = serde_json::to_string(user.knowledge_set()).expect("ks");
    let today = chrono::Utc::now().date_naive();
    let yesterday = today - chrono::Duration::days(1);
    ks = set_due_date(&ks, "食べる", &format!("{today}T01:00:00+00:00"));
    ks = set_due_date(&ks, "行く", &format!("{yesterday}T01:00:00+00:00"));
    let older = today - chrono::Duration::days(60);
    ks = set_due_date(&ks, "帰る", &format!("{older}T01:00:00+00:00"));
    let mock_state = Arc::new(Mutex::new(MockState {
        row: Some(stored_row_with_knowledge_set(ks, 0)),
        fail_patches: Default::default(),
    }));
    let (router, host) = app(&url, mock_state).await;
    let client_id = register_client(&router).await;
    seed_token(
        &host,
        &client_id,
        "r-token",
        "read",
        &format!("{ISSUER}/mcp"),
    )
    .await;

    let queue = mcp_tool(&router, "r-token", "get_due_queue", json!({})).await;
    assert_eq!(queue["ok"], true, "{queue}");
    let data = &queue["data"];
    let fronts: Vec<&str> = data["cards"]
        .as_array()
        .expect("cards")
        .iter()
        .map(|c| c["front"].as_str().expect("front"))
        .collect();
    assert_eq!(
        fronts,
        ["食べる", "帰る", "行く"],
        "due today first, then backlog most overdue first, no new: {queue}"
    );
    assert_eq!(data["cards"][0]["queue_bucket"], "due_today", "{queue}");
    assert_eq!(data["cards"][1]["queue_bucket"], "backlog", "{queue}");
    assert_eq!(data["cards"][2]["queue_bucket"], "backlog", "{queue}");
    assert_eq!(data["due_today_count"], 1, "{queue}");
    assert_eq!(data["backlog_count"], 2, "{queue}");
    assert_eq!(data["new_count"], 1, "{queue}");
    assert_eq!(data["unplayable_skipped"], 0, "{queue}");
    assert_eq!(data["day_boundary"], "utc", "{queue}");

    let with_new = mcp_tool(
        &router,
        "r-token",
        "get_due_queue",
        json!({ "include_new": true }),
    )
    .await;
    let fronts: Vec<&str> = with_new["data"]["cards"]
        .as_array()
        .expect("cards")
        .iter()
        .map(|c| c["front"].as_str().expect("front"))
        .collect();
    assert_eq!(fronts, ["食べる", "帰る", "行く", "猫"], "{with_new}");
    assert_eq!(
        with_new["data"]["cards"][3]["queue_bucket"], "new",
        "{with_new}"
    );

    let kanji_only = mcp_tool(
        &router,
        "r-token",
        "get_due_queue",
        json!({ "kind": "kanji", "include_new": true }),
    )
    .await;
    assert_eq!(
        kanji_only["data"]["cards"].as_array().expect("cards").len(),
        0,
        "{kanji_only}"
    );
    assert_eq!(kanji_only["data"]["new_count"], 0, "{kanji_only}");

    let yesterday_q = mcp_tool(
        &router,
        "r-token",
        "get_due_queue",
        json!({ "date": yesterday.to_string() }),
    )
    .await;
    let fronts: Vec<&str> = yesterday_q["data"]["cards"]
        .as_array()
        .expect("cards")
        .iter()
        .map(|c| c["front"].as_str().expect("front"))
        .collect();
    assert_eq!(
        fronts,
        ["行く", "帰る"],
        "the requested day scopes the queue: {yesterday_q}"
    );
    assert_eq!(
        yesterday_q["data"]["cards"][0]["queue_bucket"], "due_today",
        "{yesterday_q}"
    );
    assert_eq!(
        yesterday_q["data"]["cards"][1]["queue_bucket"], "backlog",
        "{yesterday_q}"
    );
}
/// Slice 4 (items 8, 9, 14): profile and set numbers name their coverage
/// and agree with insights.
#[tokio::test]
async fn profile_names_coverage_and_set_counts() {
    let Some(url) = test_database_url() else {
        eprintln!("[skip] ORIGA_TEST_DATABASE_URL is not set");
        return;
    };
    let Some(dir) = local_corpus_dir() else {
        eprintln!("[skip] local corpus not found");
        return;
    };
    ensure_dictionary(&dir).await;
    let phrase_entry = origa::dictionary::phrase::iter_index_entries()
        .expect("phrase index")
        .next()
        .expect("phrase");
    let phrase_id = *phrase_entry.id();
    let lang = origa::domain::NativeLanguage::English;
    let (ks, _) = knowledge_set_json(
        lang,
        vec![
            origa::domain::Card::Vocabulary(
                origa::domain::VocabularyCard::from_known_word("猫", &lang).expect("word"),
            ),
            origa::domain::Card::Vocabulary(
                origa::domain::VocabularyCard::from_known_word("犬", &lang).expect("word"),
            ),
            origa::domain::Card::Phrase(origa::domain::PhraseCard::new(phrase_id)),
        ],
    );
    let mock_state = Arc::new(Mutex::new(MockState {
        row: Some(stored_row_with_knowledge_set(ks, 0)),
        fail_patches: Default::default(),
    }));
    let (router, host) = app(&url, mock_state).await;
    let client_id = register_client(&router).await;
    seed_token(
        &host,
        &client_id,
        "rw-token",
        "read review write",
        &format!("{ISSUER}/mcp"),
    )
    .await;

    let profile = mcp_tool(&router, "rw-token", "get_profile", json!({})).await;
    let data = &profile["data"];
    assert_eq!(
        data["cards_total"], 2,
        "cards_total excludes phrases: {profile}"
    );
    assert_eq!(data["cards_total_including_phrases"], 3, "{profile}");
    assert_eq!(data["cards_by_kind"]["vocabulary"], 2, "{profile}");
    assert_eq!(data["cards_by_kind"]["phrase"], 1, "{profile}");
    assert_eq!(data["daily_load_name"], "light", "{profile}");
    assert_eq!(data["new_cards_per_day"], 14, "{profile}");
    assert_eq!(data["imported_set_ids"], json!([]), "{profile}");

    let insights = mcp_tool(&router, "rw-token", "get_insights", json!({})).await;
    let accuracy = insights["data"]["accuracy"].as_array().expect("accuracy");
    let vocab = accuracy
        .iter()
        .find(|a| a["kind"] == "vocabulary")
        .expect("vocab accuracy");
    assert_eq!(
        vocab["cards"], 2,
        "insights and profile count the same: {insights}"
    );

    let imported = mcp_tool(
        &router,
        "rw-token",
        "import_set",
        json!({ "set_id": "jlpt_n5" }),
    )
    .await;
    assert_eq!(imported["ok"], true, "{imported}");
    let profile = mcp_tool(&router, "rw-token", "get_profile", json!({})).await;
    assert_eq!(
        profile["data"]["imported_set_ids"],
        json!(["jlpt_n5"]),
        "{profile}"
    );
    assert_eq!(profile["data"]["imported_sets"], 1, "{profile}");

    let sets = mcp_tool(&router, "rw-token", "list_sets", json!({})).await;
    assert_eq!(
        sets["data"]["loaded_total"], sets["data"]["total"],
        "{sets}"
    );
    assert_eq!(sets["data"]["imported_count"], 1, "{sets}");
}
/// Slice 4 (items 11, 22): daily history aggregates by UTC day, reviews
/// always equals good + again, period gaps are zero-filled.
#[tokio::test]
async fn stats_aggregates_by_utc_day_and_fills_gaps() {
    let Some(url) = test_database_url() else {
        eprintln!("[skip] ORIGA_TEST_DATABASE_URL is not set");
        return;
    };
    let Some(dir) = local_corpus_dir() else {
        eprintln!("[skip] local corpus not found");
        return;
    };
    ensure_dictionary(&dir).await;
    let lang = origa::domain::NativeLanguage::English;
    let (ks_json, _) = knowledge_set_json(
        lang,
        vec![origa::domain::Card::Vocabulary(
            origa::domain::VocabularyCard::from_known_word("猫", &lang).expect("word"),
        )],
    );
    let mut ks: Value = serde_json::from_str(&ks_json).expect("ks");
    let item = |ts: &str, good: usize, again: usize, new: u32| {
        json!({
            "timestamp": ts, "avg_stability": null, "avg_difficulty": null,
            "total_words": 0, "new_words": 0, "known_words": 0, "in_progress_words": 0,
            "high_difficulty_words": 0, "new_cards_studied_today": new,
            "phrase_cards_studied_today": 0, "lessons_completed": 1,
            "positive_ratings": good, "negative_ratings": again, "total_ratings": 999
        })
    };
    ks["lesson_history"] = json!([
        item("2027-01-01T01:00:00+00:00", 2, 1, 3),
        item("2027-01-01T23:00:00+00:00", 3, 2, 1),
    ]);
    let mock_state = Arc::new(Mutex::new(MockState {
        row: Some(stored_row_with_knowledge_set(ks.to_string(), 0)),
        fail_patches: Default::default(),
    }));
    let (router, host) = app(&url, mock_state).await;
    let client_id = register_client(&router).await;
    seed_token(
        &host,
        &client_id,
        "r-token",
        "read",
        &format!("{ISSUER}/mcp"),
    )
    .await;

    let stats = mcp_tool(
        &router,
        "r-token",
        "get_stats",
        json!({ "period": { "from": "2026-12-31", "to": "2027-01-02" } }),
    )
    .await;
    let data = &stats["data"];
    assert_eq!(data["day_boundary"], "utc", "{stats}");
    let days = data["days"].as_array().expect("days");
    assert_eq!(days.len(), 3, "gaps zero-filled: {stats}");
    assert_eq!(days[0]["day"], "2027-01-02", "newest first: {stats}");
    assert_eq!(days[1]["day"], "2027-01-01", "{stats}");
    assert_eq!(days[1]["good"], 5, "one row per day, summed: {stats}");
    assert_eq!(days[1]["again"], 3, "{stats}");
    assert_eq!(
        days[1]["reviews"], 8,
        "reviews = good + again, stored total ignored: {stats}"
    );
    assert_eq!(days[1]["new"], 4, "{stats}");
    assert_eq!(days[2]["reviews"], 0, "{stats}");
    assert_eq!(
        data["totals"]["cards_total_including_phrases"], 1,
        "{stats}"
    );
    assert_eq!(data["totals"]["cards_by_kind"]["vocabulary"], 1, "{stats}");
}
/// Slice 4 (items 12, 13): error shares name their base; status
/// definitions mirror the material filter enum.
#[tokio::test]
async fn error_breakdown_shares_and_status_definitions() {
    let Some(url) = test_database_url() else {
        eprintln!("[skip] ORIGA_TEST_DATABASE_URL is not set");
        return;
    };
    let Some(dir) = local_corpus_dir() else {
        eprintln!("[skip] local corpus not found");
        return;
    };
    ensure_dictionary(&dir).await;
    let lang = origa::domain::NativeLanguage::English;
    let phrase_ids: Vec<_> = origa::dictionary::phrase::iter_index_entries()
        .expect("phrase index")
        .take(6)
        .map(|e| *e.id())
        .collect();
    let mut cards: Vec<origa::domain::Card> = ["猫", "犬", "鳥", "魚", "馬"]
        .into_iter()
        .map(|w| {
            origa::domain::Card::Vocabulary(
                origa::domain::VocabularyCard::from_known_word(w, &lang).expect("word"),
            )
        })
        .collect();
    cards.extend(
        phrase_ids
            .into_iter()
            .map(|id| origa::domain::Card::Phrase(origa::domain::PhraseCard::new(id))),
    );
    let (mut ks, _) = knowledge_set_json(lang, cards);
    for w in ["猫", "犬", "鳥", "魚"] {
        ks = set_lapses(&ks, w, 3);
    }
    ks = set_lapses(&ks, "馬", 1);
    let mock_state = Arc::new(Mutex::new(MockState {
        row: Some(stored_row_with_knowledge_set(ks, 0)),
        fail_patches: Default::default(),
    }));
    let (router, host) = app_with_source(
        &url,
        mock_state,
        origa_backend::dictionary::Source::Dir(dir.clone().into()),
    )
    .await;
    let client_id = register_client(&router).await;
    seed_token(
        &host,
        &client_id,
        "r-token",
        "read",
        &format!("{ISSUER}/mcp"),
    )
    .await;

    let breakdown = mcp_tool(
        &router,
        "r-token",
        "get_error_breakdown",
        json!({ "group_by": "card_kind" }),
    )
    .await;
    let data = &breakdown["data"];
    assert_eq!(data["lapses_total"], 13, "{breakdown}");
    let groups = data["groups"].as_array().expect("groups");
    for group in groups {
        assert!(group.get("share").is_none(), "share removed: {group}");
    }
    let phrase = groups
        .iter()
        .find(|g| g["key"] == "phrase")
        .expect("phrase group");
    assert_eq!(phrase["count"], 6, "{phrase}");
    assert!(
        (phrase["cards_share"].as_f64().expect("cards_share") - 6.0 / 11.0).abs() < 1e-9,
        "{phrase}"
    );
    assert_eq!(phrase["lapses_share"], 0.0, "{phrase}");
    let vocab = groups
        .iter()
        .find(|g| g["key"] == "vocabulary")
        .expect("vocab group");
    assert_eq!(vocab["lapses_share"], 1.0, "{vocab}");

    let material = mcp_tool(
        &router,
        "r-token",
        "get_user_material",
        json!({ "kind": "vocabulary", "limit": 1 }),
    )
    .await;
    assert_eq!(
        material["data"]["total"], 5,
        "total after filters, before paging: {material}"
    );
    let defs = material["data"]["status_definitions"]
        .as_object()
        .expect("definitions");
    let mut keys: Vec<&str> = defs.keys().map(String::as_str).collect();
    keys.sort_unstable();
    assert_eq!(
        keys,
        ["all", "hard", "learned", "learning", "leech", "new"],
        "{material}"
    );
    assert!(
        defs["hard"].as_str().expect("hard def").contains("lapses"),
        "{material}"
    );
    assert!(
        defs["leech"]
            .as_str()
            .expect("leech def")
            .contains("lapses"),
        "{material}"
    );

    // The filter behind the definitions (item 13): four cards at
    // lapses=3 are leeches, the lapses=1 card is hard but not leech,
    // and phrase cards without lapses match neither.
    let leech = mcp_tool(
        &router,
        "r-token",
        "get_user_material",
        json!({ "kind": "vocabulary", "status": "leech" }),
    )
    .await;
    assert_eq!(leech["data"]["total"], 4, "lapses >= 3 only: {leech}");
    let hard = mcp_tool(
        &router,
        "r-token",
        "get_user_material",
        json!({ "kind": "vocabulary", "status": "hard" }),
    )
    .await;
    assert_eq!(hard["data"]["total"], 5, "lapses >= 1: {hard}");
    let hard_phrases = mcp_tool(
        &router,
        "r-token",
        "get_user_material",
        json!({ "kind": "phrase", "status": "hard" }),
    )
    .await;
    assert_eq!(
        hard_phrases["data"]["total"], 0,
        "no lapses, no hard cards: {hard_phrases}"
    );
    assert_eq!(
        hard_phrases["data"]["cards"]
            .as_array()
            .expect("cards")
            .len(),
        0,
        "{hard_phrases}"
    );
}
/// Slice 5 (items 10, 21): forecast and load plan share one day formula;
/// gaps page by cursor with a named total.
#[tokio::test]
async fn forecast_and_load_plan_agree_on_days() {
    let Some(url) = test_database_url() else {
        eprintln!("[skip] ORIGA_TEST_DATABASE_URL is not set");
        return;
    };
    let Some(dir) = local_corpus_dir() else {
        eprintln!("[skip] local corpus not found");
        return;
    };
    ensure_dictionary(&dir).await;
    let mock_state = Arc::new(Mutex::new(MockState {
        row: Some(stored_row()),
        fail_patches: Default::default(),
    }));
    let (router, host) = app(&url, mock_state).await;
    let client_id = register_client(&router).await;
    seed_token(
        &host,
        &client_id,
        "r-token",
        "read",
        &format!("{ISSUER}/mcp"),
    )
    .await;

    // stored daily_load 1 is Light, fixed at 20 minutes in the plan table.
    let forecast = mcp_tool(
        &router,
        "r-token",
        "get_readiness_forecast",
        json!({ "target_jlpt": "N5" }),
    )
    .await;
    let plan = mcp_tool(
        &router,
        "r-token",
        "get_load_plan",
        json!({ "target_jlpt": "N5", "minutes_per_day": 20 }),
    )
    .await;
    assert_eq!(forecast["ok"], true, "{forecast}");
    assert_eq!(plan["ok"], true, "{plan}");
    assert_eq!(
        forecast["data"]["assumed_minutes_per_day"], 20,
        "{forecast}"
    );
    assert_eq!(
        forecast["data"]["days_required"], plan["data"]["days_required"],
        "one formula: {forecast} vs {plan}"
    );
    let days = plan["data"]["days_required"].as_u64().expect("days");
    let expected_date =
        (chrono::Utc::now().date_naive() + chrono::Duration::days(days as i64)).to_string();
    assert_eq!(
        forecast["data"]["projected_ready_date"], expected_date,
        "{forecast}"
    );
    assert!(
        forecast["data"]["basis"]
            .as_str()
            .is_some_and(|b| !b.is_empty()),
        "{forecast}"
    );
    assert_eq!(forecast["data"]["day_boundary"], "utc", "{forecast}");

    let page1 = mcp_tool(
        &router,
        "r-token",
        "get_readiness_forecast",
        json!({ "target_jlpt": "N5" }),
    )
    .await;
    let n5 = page1["data"]["coverage"].as_array().expect("coverage")[0].clone();
    assert!(
        n5["gaps_total"].as_u64().expect("gaps_total") > 20,
        "gaps not silently capped: {n5}"
    );
    let page2 = mcp_tool(
        &router,
        "r-token",
        "get_readiness_forecast",
        json!({ "target_jlpt": "N5", "gaps_cursor": "20" }),
    )
    .await;
    let n5_page2 = page2["data"]["coverage"].as_array().expect("coverage")[0].clone();
    assert_eq!(n5_page2["gaps_total"], n5["gaps_total"], "{page2}");
    assert_ne!(
        n5_page2["gaps"][0], n5["gaps"][0],
        "second gaps page differs: {page2}"
    );
}
/// Slice 6 (items 15, 16, 17): coverage denominators are words and kanji
/// separately; writing checks are honest; mined words carry readings,
/// translations and occurrences, proper nouns out by default.
#[tokio::test]
async fn text_tools_honest_contracts() {
    let Some(url) = test_database_url() else {
        eprintln!("[skip] ORIGA_TEST_DATABASE_URL is not set");
        return;
    };
    let Some(dir) = local_corpus_dir() else {
        eprintln!("[skip] local corpus not found");
        return;
    };
    ensure_dictionary(&dir).await;
    let lang = origa::domain::NativeLanguage::English;
    let mut user = origa::domain::User::new("probe@example.org".to_string(), lang, None);
    let known = user
        .create_card(origa::domain::Card::Vocabulary(
            origa::domain::VocabularyCard::from_known_word("食べる", &lang).expect("word"),
        ))
        .expect("known card");
    user.mark_card_as_known(*known.card_id())
        .expect("marks known");
    let ks = serde_json::to_string(user.knowledge_set()).expect("ks");

    let mock_state = Arc::new(Mutex::new(MockState {
        row: Some(stored_row_with_knowledge_set(ks.clone(), 0)),
        fail_patches: Default::default(),
    }));
    let (router, host) = app(&url, mock_state).await;
    let client_id = register_client(&router).await;
    seed_token(
        &host,
        &client_id,
        "r-token",
        "read",
        &format!("{ISSUER}/mcp"),
    )
    .await;

    // 食べる known as a word; its kanji are not kanji cards.
    let coverage = mcp_tool(
        &router,
        "r-token",
        "check_text_coverage",
        json!({ "text": "食べる猫" }),
    )
    .await;
    let data = &coverage["data"];
    assert_eq!(data["coverage_pct"], 50.0, "words only: {coverage}");
    assert_eq!(
        data["word_tokens_total"].as_u64().expect("word total"),
        (data["known_words"].as_array().expect("known").len()
            + data["unknown_words"].as_array().expect("unknown").len()) as u64,
        "{coverage}"
    );
    assert_eq!(
        data["kanji_coverage_pct"], 0.0,
        "kanji separate: {coverage}"
    );
    assert_eq!(
        data["distinct_kanji_total"].as_u64().expect("kanji total"),
        (data["known_kanji"].as_array().expect("known kanji").len()
            + data["unknown_kanji"]
                .as_array()
                .expect("unknown kanji")
                .len()) as u64,
        "{coverage}"
    );

    let mined = mcp_tool(
        &router,
        "r-token",
        "mine_text",
        json!({ "text": "猫は猫は猫、東京東京" }),
    )
    .await;
    let proposals = mined["data"]["proposals"].as_array().expect("proposals");
    let cat = proposals
        .iter()
        .find(|p| p["surface"] == "猫")
        .expect("cat proposed");
    assert_eq!(
        proposals[0]["surface"], "猫",
        "most occurrences first: {mined}"
    );
    assert_eq!(cat["occurrences"], 3, "{mined}");
    assert!(
        cat["reading"].as_str().is_some_and(|r| !r.is_empty()),
        "{mined}"
    );
    assert!(
        cat["translations"]
            .as_array()
            .is_some_and(|t| !t.is_empty()),
        "{mined}"
    );
    assert!(
        proposals.iter().all(|p| p["surface"] != "東京"),
        "proper nouns excluded by default: {mined}"
    );
    let cat_kanji = proposals
        .iter()
        .find(|p| p["kind"] == "kanji" && p["surface"] == "猫")
        .expect("kanji candidate proposed");
    assert!(
        cat_kanji["on_readings"].is_array(),
        "kanji candidate carries the on readings field: {mined}"
    );
    assert_eq!(
        cat_kanji["kun_readings"],
        json!(["ねこ"]),
        "kanji candidate carries kun readings: {mined}"
    );
    let mined_all = mcp_tool(
        &router,
        "r-token",
        "mine_text",
        json!({ "text": "猫は猫は猫、東京東京", "include_proper_nouns": true }),
    )
    .await;
    assert!(
        mined_all["data"]["proposals"]
            .as_array()
            .expect("proposals")
            .iter()
            .any(|p| p["surface"] == "東京"),
        "proper nouns on request: {mined_all}"
    );

    // A Russian account: the writing note is Russian and the scope named.
    let mock_state = Arc::new(Mutex::new(MockState {
        row: Some(stored_row_with_knowledge_set(ks, 1)),
        fail_patches: Default::default(),
    }));
    let (router, host) = app(&url, mock_state).await;
    let client_id = register_client(&router).await;
    seed_token(
        &host,
        &client_id,
        "r-token",
        "read",
        &format!("{ISSUER}/mcp"),
    )
    .await;
    let writing = mcp_tool(
        &router,
        "r-token",
        "check_writing",
        json!({ "text": "私は猫です" }),
    )
    .await;
    assert_eq!(writing["data"]["scope"], "unknown_words_only", "{writing}");
    assert!(
        writing["data"]["level_note"]
            .as_str()
            .expect("note")
            .contains("Грамматика"),
        "level_note on the user's language: {writing}"
    );
}
/// Slice 7 (item 18): situation matching is by exact word, honest when
/// empty.
#[tokio::test]
async fn situation_matches_by_exact_word() {
    let Some(url) = test_database_url() else {
        eprintln!("[skip] ORIGA_TEST_DATABASE_URL is not set");
        return;
    };
    let Some(dir) = local_corpus_dir() else {
        eprintln!("[skip] local corpus not found");
        return;
    };
    ensure_dictionary(&dir).await;
    let vocab = |w: &str| {
        origa::domain::Card::Vocabulary(origa::domain::VocabularyCard::new_with_pos(
            origa::domain::Question::new(w.to_string()).expect("question"),
            None,
            None,
        ))
    };
    let (ks, _) = knowledge_set_json(
        origa::domain::NativeLanguage::English,
        vec![
            vocab("医者"),
            vocab("病院"),
            vocab("医者さん"),
            vocab("猫"),
            vocab("好き"),
        ],
    );
    let mock_state = Arc::new(Mutex::new(MockState {
        row: Some(stored_row_with_knowledge_set(ks, 0)),
        fail_patches: Default::default(),
    }));
    let (router, host) = app(&url, mock_state).await;
    let client_id = register_client(&router).await;
    seed_token(
        &host,
        &client_id,
        "r-token",
        "read",
        &format!("{ISSUER}/mcp"),
    )
    .await;

    let doctor = mcp_tool(
        &router,
        "r-token",
        "get_situation_set",
        json!({ "situation": "doctor" }),
    )
    .await;
    let data = &doctor["data"];
    assert_eq!(data["match_basis"], "exact_word", "{doctor}");
    let items = data["items"].as_array().expect("items");
    let mut fronts: Vec<&str> = items
        .iter()
        .map(|i| i["front"].as_str().expect("front"))
        .collect();
    fronts.sort_unstable();
    assert_eq!(
        fronts,
        ["医者", "病院"],
        "exact words only, no substring hits: {doctor}"
    );
    for item in items {
        let matched = item["matched_keywords"]
            .as_array()
            .expect("matched_keywords");
        assert!(!matched.is_empty(), "{item}");
    }

    // A card whose surface is a word form tokenized from the custom
    // text matches even though it is no situation keyword.
    let custom_hit = mcp_tool(
        &router,
        "r-token",
        "get_situation_set",
        json!({ "situation": "custom", "custom_text": "鳥が好き" }),
    )
    .await;
    let hit_items = custom_hit["data"]["items"].as_array().expect("items");
    assert_eq!(hit_items.len(), 1, "custom word form hit: {custom_hit}");
    assert_eq!(hit_items[0]["front"], "好き", "{custom_hit}");
    assert_eq!(
        hit_items[0]["matched_keywords"],
        json!(["好き"]),
        "{custom_hit}"
    );

    let custom = mcp_tool(
        &router,
        "r-token",
        "get_situation_set",
        json!({ "situation": "custom", "custom_text": "空が青い" }),
    )
    .await;
    assert_eq!(
        custom["data"]["items"].as_array().expect("items").len(),
        0,
        "honest empty: {custom}"
    );
    assert!(
        custom["data"]["note"]
            .as_str()
            .is_some_and(|n| !n.is_empty()),
        "empty result says so: {custom}"
    );
}
/// Slice 8 (item 19): mock test answers stay server-side; the tool needs
/// the write scope.
#[tokio::test]
async fn mock_test_hides_answers_and_needs_write_scope() {
    let Some(url) = test_database_url() else {
        eprintln!("[skip] ORIGA_TEST_DATABASE_URL is not set");
        return;
    };
    let Some(dir) = local_corpus_dir() else {
        eprintln!("[skip] local corpus not found");
        return;
    };
    ensure_dictionary(&dir).await;
    let mock_state = Arc::new(Mutex::new(MockState {
        row: Some(stored_row()),
        fail_patches: Default::default(),
    }));
    let (router, host) = app(&url, mock_state).await;
    let client_id = register_client(&router).await;
    seed_token(
        &host,
        &client_id,
        "rw-token",
        "read review write",
        &format!("{ISSUER}/mcp"),
    )
    .await;
    seed_token(
        &host,
        &client_id,
        "r-token",
        "read",
        &format!("{ISSUER}/mcp"),
    )
    .await;

    let created = mcp_tool(
        &router,
        "rw-token",
        "add_material",
        json!({ "items": [{ "kind": "kanji", "surface": "日" }] }),
    )
    .await;
    let card_id = created["data"]["created"][0]["id"]
        .as_str()
        .expect("card id")
        .to_string();
    for _ in 0..2 {
        mcp_tool(
            &router,
            "rw-token",
            "rate_card",
            json!({ "id": card_id, "rating": "again" }),
        )
        .await;
    }

    let forbidden = mcp_tool(
        &router,
        "r-token",
        "create_mock_test",
        json!({ "target_jlpt": "N5", "size": 1 }),
    )
    .await;
    assert_eq!(
        forbidden["error"]["code"], "forbidden_scope",
        "read token cannot create: {forbidden}"
    );

    let test = mcp_tool(
        &router,
        "rw-token",
        "create_mock_test",
        json!({ "target_jlpt": "N5", "size": 3 }),
    )
    .await;
    assert_eq!(test["ok"], true, "{test}");
    let items = test["data"]["items"].as_array().expect("items");
    assert!(!items.is_empty(), "{test}");
    for item in items {
        assert!(item.get("back").is_none(), "answer not returned: {item}");
        assert!(
            item.get("answers").is_none(),
            "answers not returned: {item}"
        );
        assert!(
            item.get("description").is_none(),
            "description not returned: {item}"
        );
        assert!(
            item["question_type"]
                .as_str()
                .is_some_and(|q| !q.is_empty()),
            "question type named: {item}"
        );
        assert!(
            matches!(
                item["source"].as_str(),
                Some("weak" | "level_gap_card" | "gap_word")
            ),
            "source named: {item}"
        );
    }
    let test_id = test["data"]["test_id"]
        .as_str()
        .expect("test id")
        .to_string();
    let submitted = mcp_tool(
        &router,
        "rw-token",
        "submit_mock_test",
        json!({ "test_id": test_id, "answers": [{ "id": card_id, "correct": true }] }),
    )
    .await;
    assert_eq!(
        submitted["ok"], true,
        "submit still lands after hiding answers: {submitted}"
    );
}
/// Slice 9 (items 20, 21): grammar search by pattern/keywords/level, and
/// the material total after filters.
#[tokio::test]
async fn grammar_search_and_material_total() {
    let Some(url) = test_database_url() else {
        eprintln!("[skip] ORIGA_TEST_DATABASE_URL is not set");
        return;
    };
    let Some(dir) = local_corpus_dir() else {
        eprintln!("[skip] local corpus not found");
        return;
    };
    ensure_dictionary(&dir).await;
    let lang = origa::domain::NativeLanguage::English;
    let (ks, _) = knowledge_set_json(
        lang,
        vec![
            origa::domain::Card::Vocabulary(
                origa::domain::VocabularyCard::from_known_word("猫", &lang).expect("word"),
            ),
            origa::domain::Card::Vocabulary(
                origa::domain::VocabularyCard::from_known_word("犬", &lang).expect("word"),
            ),
            origa::domain::Card::Vocabulary(
                origa::domain::VocabularyCard::from_known_word("鳥", &lang).expect("word"),
            ),
        ],
    );
    let mock_state = Arc::new(Mutex::new(MockState {
        row: Some(stored_row_with_knowledge_set(ks, 0)),
        fail_patches: Default::default(),
    }));
    let (router, host) = app(&url, mock_state).await;
    let client_id = register_client(&router).await;
    seed_token(
        &host,
        &client_id,
        "rw-token",
        "read review write",
        &format!("{ISSUER}/mcp"),
    )
    .await;

    let rule = origa::dictionary::grammar::iter_grammar_rules()
        .find(|r| !r.content(&lang).pattern().is_empty())
        .expect("a rule with a pattern")
        .clone();
    let pattern: String = rule.content(&lang).pattern().chars().take(2).collect();
    let found = mcp_tool(
        &router,
        "rw-token",
        "search_grammar_rules",
        json!({ "query": pattern }),
    )
    .await;
    assert_eq!(found["ok"], true, "{found}");
    let items = found["data"]["items"].as_array().expect("items");
    assert!(
        items
            .iter()
            .any(|i| i["rule_id"] == rule.rule_id().to_string()),
        "the searched rule is found: {found}"
    );
    assert!(
        found["data"]["total"].as_u64().expect("total") >= items.len() as u64,
        "{found}"
    );
    for item in items {
        assert!(!item["pattern"].as_str().unwrap_or("").is_empty(), "{item}");
        assert!(item["level"].as_str().is_some(), "{item}");
        assert!(item["short_description"].as_str().is_some(), "{item}");
    }

    let level_name = format!("{:?}", rule.level());
    let by_level = mcp_tool(
        &router,
        "rw-token",
        "search_grammar_rules",
        json!({ "level": level_name, "limit": 1 }),
    )
    .await;
    assert_eq!(
        by_level["data"]["items"][0]["level"], level_name,
        "{by_level}"
    );
    let second = mcp_tool(
        &router,
        "rw-token",
        "search_grammar_rules",
        json!({ "level": level_name, "limit": 1, "cursor": "1" }),
    )
    .await;
    assert_ne!(
        second["data"]["items"][0]["rule_id"], by_level["data"]["items"][0]["rule_id"],
        "cursor pages: {by_level} vs {second}"
    );

    let added = mcp_tool(
        &router,
        "rw-token",
        "add_material",
        json!({ "items": [{ "kind": "grammar", "grammar_rule_id": rule.rule_id().to_string() }] }),
    )
    .await;
    assert_eq!(
        added["data"]["created"].as_array().expect("created").len(),
        1,
        "searched id adds: {added}"
    );

    let material = mcp_tool(
        &router,
        "rw-token",
        "get_user_material",
        json!({ "kind": "vocabulary", "limit": 1 }),
    )
    .await;
    assert_eq!(material["data"]["total"], 3, "{material}");
    assert_eq!(
        material["data"]["cards"].as_array().expect("cards").len(),
        1,
        "{material}"
    );
    assert!(!material["data"]["next_cursor"].is_null(), "{material}");
}

/// Round-2 pin (task #3582 review): the queue scan must skip a phrase
/// card whose chunk cannot be loaded instead of emitting empty sides.
/// The app source is an empty directory, so the phrase chunk fetch
/// fails; the phrase is picked from a chunk no other test loads.
#[tokio::test]
async fn due_queue_skips_phrase_cards_with_unavailable_chunks() {
    let Some(url) = test_database_url() else {
        eprintln!("[skip] ORIGA_TEST_DATABASE_URL is not set");
        return;
    };
    let Some(dir) = local_corpus_dir() else {
        eprintln!("[skip] local corpus not found");
        return;
    };
    ensure_dictionary(&dir).await;
    // A phrase from the highest chunk that is not already in the
    // process-wide cache (other tests load their own chunks).
    let phrase_id = origa::dictionary::phrase::iter_index_entries()
        .expect("phrase index")
        .filter(|entry| !origa::dictionary::phrase::is_chunk_loaded(entry.chunk_id()))
        .max_by_key(|entry| entry.chunk_id())
        .expect("an unloaded phrase")
        .id()
        .to_owned();
    let lang = origa::domain::NativeLanguage::English;
    let mut user = origa::domain::User::new("probe@example.org".to_string(), lang, None);
    let phrase_card = user
        .create_card(origa::domain::Card::Phrase(origa::domain::PhraseCard::new(
            phrase_id,
        )))
        .expect("phrase card");
    let vocab_card = user
        .create_card(origa::domain::Card::Vocabulary(
            origa::domain::VocabularyCard::from_known_word("食べる", &lang).expect("word"),
        ))
        .expect("vocab card");
    for id in [phrase_card.card_id(), vocab_card.card_id()] {
        user.rate_card(
            *id,
            origa::domain::Rating::Again,
            origa::domain::RateMode::StandardLesson,
            origa::domain::RatingContext::Explicit,
        )
        .expect("rates again");
    }
    let mut ks: Value =
        serde_json::from_str(&serde_json::to_string(user.knowledge_set()).expect("ks"))
            .expect("ks parses");
    let today = chrono::Utc::now().date_naive();
    let cards = ks["study_cards"].as_object_mut().expect("study map");
    for card in cards.values_mut() {
        let hour = if card["card"].get("Phrase").is_some() {
            "01"
        } else {
            "02"
        };
        card["memory_history"]["current_state"]["next_review_date"] =
            json!(format!("{today}T{hour}:00:00+00:00"));
    }
    // A path that does not exist: chunk fetches fail the same way, and
    // no directory is left behind even when an assert panics.
    let empty = std::env::temp_dir().join(format!("origa-3582-nochunks-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&empty);
    let mock_state = Arc::new(Mutex::new(MockState {
        row: Some(stored_row_with_knowledge_set(ks.to_string(), 0)),
        fail_patches: Default::default(),
    }));
    let (router, host) = app_with_source(
        &url,
        mock_state,
        origa_backend::dictionary::Source::Dir(empty),
    )
    .await;
    let client_id = register_client(&router).await;
    seed_token(
        &host,
        &client_id,
        "r-token",
        "read",
        &format!("{ISSUER}/mcp"),
    )
    .await;

    let queue = mcp_tool(&router, "r-token", "get_due_queue", json!({})).await;
    assert_eq!(queue["ok"], true, "{queue}");
    let data = &queue["data"];
    let fronts: Vec<&str> = data["cards"]
        .as_array()
        .expect("cards")
        .iter()
        .map(|c| c["front"].as_str().expect("front"))
        .collect();
    assert_eq!(
        fronts,
        ["食べる"],
        "the unplayable phrase is not emitted: {queue}"
    );
    assert_eq!(data["unplayable_skipped"], 1, "{queue}");
    assert_eq!(
        data["due_today_count"], 1,
        "raw today cards minus skipped: {queue}"
    );
    assert_eq!(data["backlog_count"], 0, "{queue}");
}

/// A stub Umami: captures `(user_agent, raw body)` of every
/// `POST /api/send` (task origa#3593).
async fn stub_umami() -> (String, Arc<Mutex<Vec<(String, String)>>>) {
    stub_umami_delayed(std::time::Duration::ZERO).await
}

/// A stub Umami that answers only after `delay`: the capture happens
/// at arrival, so a test can prove both that the event was handed over
/// and that the caller did not wait for the answer.
async fn stub_umami_delayed(
    delay: std::time::Duration,
) -> (String, Arc<Mutex<Vec<(String, String)>>>) {
    let captured: Arc<Mutex<Vec<(String, String)>>> = Arc::new(Mutex::new(Vec::new()));
    let sink = captured.clone();
    let router = Router::new().route(
        "/api/send",
        post(move |headers: axum::http::HeaderMap, body: String| {
            let sink = sink.clone();
            async move {
                let ua = headers
                    .get("user-agent")
                    .and_then(|v| v.to_str().ok())
                    .unwrap_or_default()
                    .to_string();
                sink.lock().expect("capture lock").push((ua, body));
                if !delay.is_zero() {
                    tokio::time::sleep(delay).await;
                }
                Json(json!({ "ok": true })).into_response()
            }
        }),
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("stub port");
    let base = format!("http://{}", listener.local_addr().expect("stub addr"));
    tokio::spawn(async move {
        axum::serve(listener, router).await.expect("stub serves");
    });
    (base, captured)
}

async fn http_form(
    router: &Router,
    uri: &str,
    form: &str,
    headers: &[(&str, &str)],
) -> (StatusCode, axum::http::HeaderMap, String) {
    let mut builder = Request::builder()
        .method(Method::POST)
        .uri(uri)
        .header("content-type", "application/x-www-form-urlencoded");
    for (name, value) in headers {
        builder = builder.header(*name, *value);
    }
    let response = router
        .clone()
        .oneshot(
            builder
                .body(Body::from(form.to_string()))
                .expect("request builds"),
        )
        .await
        .expect("service answers");
    let status = response.status();
    let response_headers = response.headers().clone();
    let bytes = response
        .into_body()
        .collect()
        .await
        .expect("body")
        .to_bytes();
    (
        status,
        response_headers,
        String::from_utf8_lossy(&bytes).into_owned(),
    )
}

fn captured_events(captured: &Arc<Mutex<Vec<(String, String)>>>) -> Vec<Value> {
    captured
        .lock()
        .expect("capture lock")
        .iter()
        .map(|(_, body)| serde_json::from_str(body).expect("captured payload json"))
        .collect()
}

async fn wait_for_events(
    captured: &Arc<Mutex<Vec<(String, String)>>>,
    names: &[&str],
) -> Vec<Value> {
    for _ in 0..60 {
        let events = captured_events(captured);
        let present: Vec<&str> = events
            .iter()
            .filter_map(|event| event["payload"]["name"].as_str())
            .collect();
        if names.iter().all(|name| present.contains(name)) {
            return events;
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    captured_events(captured)
}

fn event_named<'a>(events: &'a [Value], name: &str, pred: impl Fn(&Value) -> bool) -> &'a Value {
    events
        .iter()
        .find(|event| event["payload"]["name"] == name && pred(event))
        .unwrap_or_else(|| panic!("event {name} with predicate in {events:?}"))
}

#[tokio::test]
async fn analytics_events_reach_stub_umami_without_canaries() {
    let Some(url) = test_database_url() else {
        eprintln!("[skip] ORIGA_TEST_DATABASE_URL is not set");
        return;
    };
    let mock_state = Arc::new(Mutex::new(MockState {
        row: Some(stored_row()),
        fail_patches: Default::default(),
    }));
    let (stub_base, captured) = stub_umami().await;
    let (router, _host) = app_with_analytics(
        &url,
        mock_state,
        origa_backend::dictionary::Source::http("https://cdn.example.org"),
        Some((stub_base.clone(), "website-3593".to_string())),
    )
    .await;

    // Register, anonymous authorize (login redirect), bridge, consent,
    // authorize, token: each step emits.
    let client_id = register_client(&router).await;
    let (verifier, challenge) = pkce_pair();
    let redirect_uri = "https://client.example.org/callback";
    let authorize_uri = format!(
        "/authorize?response_type=code&client_id={client_id}&redirect_uri={}&scope=read&code_challenge={challenge}&code_challenge_method=S256&state=s&resource={ISSUER}%2Fmcp",
        percent_encode(redirect_uri)
    );
    let (status, location) = get_uri(&router, &authorize_uri, None).await;
    assert_eq!(
        status,
        StatusCode::SEE_OTHER,
        "anonymous authorize: {location:?}"
    );

    let cookie = sign_in(&router).await;
    let trailbase_token = access_token(SUB, "probe@example.org");

    let (status, body) = call(
        &router,
        "/oauth/consent",
        Some(&trailbase_token),
        json!({ "client_id": client_id, "scope": "read", "decision": "once" }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "consent: {body}");

    let (status, location) = get_uri(&router, &authorize_uri, Some(&cookie)).await;
    assert!(status.is_redirection(), "authorize after consent: {status}");
    let location = location.expect("code redirect");
    let code = location
        .split("code=")
        .nth(1)
        .expect("code in redirect")
        .split('&')
        .next()
        .expect("code value")
        .to_string();

    let token_form = format!(
        "grant_type=authorization_code&code={code}\
         &redirect_uri=https%3A%2F%2Fclient.example.org%2Fcallback\
         &client_id={client_id}&code_verifier={verifier}&resource={ISSUER}%2Fmcp"
    );
    let (status, _, body) = http_form(&router, "/token", &token_form, &[]).await;
    assert_eq!(status, StatusCode::OK, "token: {body}");
    let tokens: Value = serde_json::from_str(&body).expect("token json");
    let access_token_value = tokens["access_token"]
        .as_str()
        .expect("access token")
        .to_string();
    let refresh_token_value = tokens["refresh_token"]
        .as_str()
        .expect("refresh token")
        .to_string();

    // Initialize and one real tool call, then an unknown tool.
    let (status, body) = call(
        &router,
        "/mcp",
        Some(&access_token_value),
        json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {} }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "initialize: {body}");
    let profile = mcp_tool(&router, &access_token_value, "get_profile", json!({})).await;
    assert_eq!(profile["ok"], true, "get_profile: {profile}");
    let (status, body) = call(
        &router,
        "/mcp",
        Some(&access_token_value),
        json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/call",
                "params": { "name": "no_such_tool_canary", "arguments": { "text": "canary-argument" } } }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "unknown tool call: {body}");
    assert_eq!(body["error"]["code"], -32602, "unknown tool: {body}");

    let events = wait_for_events(
        &captured,
        &[
            "mcp_oauth_register",
            "mcp_oauth_authorize",
            "mcp_oauth_session_bridge",
            "mcp_oauth_consent",
            "mcp_oauth_token",
            "mcp_initialize",
            "mcp_tool_call",
        ],
    )
    .await;

    // Shapes per the plan contract.
    let register = event_named(&events, "mcp_oauth_register", |e| {
        e["payload"]["data"]["outcome"] == "ok"
    });
    assert_eq!(register["payload"]["website"], "website-3593");
    assert!(
        register["payload"].get("id").is_none(),
        "register has no user: {register}"
    );

    let login_required = event_named(&events, "mcp_oauth_authorize", |e| {
        e["payload"]["data"]["error_code"] == "login_required"
    });
    assert_eq!(login_required["payload"]["data"]["outcome"], "error");

    let bridge = event_named(&events, "mcp_oauth_session_bridge", |e| {
        e["payload"]["data"]["outcome"] == "ok"
    });
    assert_eq!(
        bridge["payload"]["id"], SUB,
        "bridge carries the subject: {bridge}"
    );

    let consent = event_named(&events, "mcp_oauth_consent", |e| {
        e["payload"]["data"]["decision"] == "once"
    });
    assert_eq!(consent["payload"]["id"], SUB);

    let token_event = event_named(&events, "mcp_oauth_token", |e| {
        e["payload"]["data"]["grant_type"] == "authorization_code"
    });
    assert!(
        token_event["payload"].get("id").is_none(),
        "token step has no subject: {token_event}"
    );

    let tool_ok = event_named(&events, "mcp_tool_call", |e| {
        e["payload"]["data"]["tool"] == "get_profile" && e["payload"]["data"]["outcome"] == "ok"
    });
    assert_eq!(tool_ok["payload"]["id"], SUB);
    assert!(tool_ok["payload"]["data"]["duration_ms"].as_u64().is_some());

    let tool_unknown = event_named(&events, "mcp_tool_call", |e| {
        e["payload"]["data"]["tool"] == "unknown"
    });
    assert_eq!(
        tool_unknown["payload"]["data"]["error_code"],
        "invalid_argument"
    );

    // The worker sends the code's own User-Agent.
    let expected_ua = format!("origa-backend/{}", env!("CARGO_PKG_VERSION"));
    for (ua, _) in captured.lock().expect("capture lock").iter() {
        assert_eq!(ua, &expected_ua);
    }

    // NFT-MCP-4: no canary secret, code, mail or argument text anywhere.
    let joined = captured
        .lock()
        .expect("capture lock")
        .iter()
        .map(|(_, body)| body.clone())
        .collect::<Vec<_>>()
        .join("\n");
    for canary in [
        code.as_str(),
        access_token_value.as_str(),
        refresh_token_value.as_str(),
        trailbase_token.as_str(),
        "probe@example.org",
        "canary-argument",
        "no_such_tool_canary",
    ] {
        assert!(
            !joined.contains(canary),
            "canary leaked into umami payloads: {canary}"
        );
    }
}

#[tokio::test]
async fn analytics_slow_umami_does_not_block_tool_answers() {
    let Some(url) = test_database_url() else {
        eprintln!("[skip] ORIGA_TEST_DATABASE_URL is not set");
        return;
    };
    let mock_state = Arc::new(Mutex::new(MockState {
        row: Some(stored_row()),
        fail_patches: Default::default(),
    }));
    // Umami answers 1.5 s late: a blocking send (or a pause inside
    // `emit`) would push the tool call past the 1 s bound below, and a
    // closed-port stub could not tell the two apart.
    let (stub_base, captured) = stub_umami_delayed(std::time::Duration::from_millis(1500)).await;
    let (router, host) = app_with_analytics(
        &url,
        mock_state,
        origa_backend::dictionary::Source::http("https://cdn.example.org"),
        Some((stub_base, "website-3593".to_string())),
    )
    .await;
    let client_id = register_client(&router).await;
    seed_token(
        &host,
        &client_id,
        "analytics-slow-token",
        "read",
        &format!("{ISSUER}/mcp"),
    )
    .await;

    let started = std::time::Instant::now();
    let profile = mcp_tool(&router, "analytics-slow-token", "get_profile", json!({})).await;
    let elapsed = started.elapsed();
    assert_eq!(
        profile["ok"], true,
        "tool answer unchanged with slow umami: {profile}"
    );
    assert!(
        elapsed < std::time::Duration::from_secs(1),
        "tool call did not wait for the slow umami: {elapsed:?}"
    );

    // The event still reached Umami (arrived before its delayed answer).
    let events = wait_for_events(&captured, &["mcp_tool_call"]).await;
    let tool = event_named(&events, "mcp_tool_call", |e| {
        e["payload"]["data"]["tool"] == "get_profile"
    });
    assert_eq!(tool["payload"]["data"]["outcome"], "ok");
}

/// The process-wide log capture of the log-line test below: installed
/// once (a thread-local default does not reach handlers running on
/// other test threads), read back filtered by the test's own client id.
fn capture_log_buffer() -> Arc<Mutex<Vec<u8>>> {
    #[derive(Clone)]
    struct Buffer(Arc<Mutex<Vec<u8>>>);
    impl std::io::Write for Buffer {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            let mut guard = self.0.lock().expect("log lock");
            guard.extend_from_slice(buf);
            Ok(buf.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    struct Make(Buffer);
    impl<'a> tracing_subscriber::fmt::MakeWriter<'a> for Make {
        type Writer = Buffer;
        fn make_writer(&'a self) -> Buffer {
            self.0.clone()
        }
    }
    static BUFFER: std::sync::OnceLock<Arc<Mutex<Vec<u8>>>> = std::sync::OnceLock::new();
    static ONCE: std::sync::Once = std::sync::Once::new();
    let buffer = BUFFER
        .get_or_init(|| Arc::new(Mutex::new(Vec::new())))
        .clone();
    ONCE.call_once(|| {
        let subscriber = tracing_subscriber::fmt()
            .json()
            .with_writer(Make(Buffer(buffer.clone())))
            .with_max_level(tracing::Level::INFO)
            .finish();
        let _ = tracing::subscriber::set_global_default(subscriber);
    });
    buffer
}

#[tokio::test]
async fn analytics_log_line_carries_the_tool_call_fields() {
    let Some(url) = test_database_url() else {
        eprintln!("[skip] ORIGA_TEST_DATABASE_URL is not set");
        return;
    };
    let buffer = capture_log_buffer();

    let mock_state = Arc::new(Mutex::new(MockState {
        row: Some(stored_row()),
        fail_patches: Default::default(),
    }));
    let (router, host) = app(&url, mock_state).await;
    let client_id = register_client(&router).await;
    seed_token(
        &host,
        &client_id,
        "analytics-log-token",
        "read",
        &format!("{ISSUER}/mcp"),
    )
    .await;

    // Act: one tool call; its analytics line lands in the capture.
    let profile = mcp_tool(&router, "analytics-log-token", "get_profile", json!({})).await;
    assert_eq!(profile["ok"], true, "get_profile: {profile}");

    // Assert: this client's JSON log line, with its fields (other
    // parallel tests log their own lines with other client ids).
    let text = String::from_utf8(buffer.lock().expect("log lock").clone()).expect("utf8 log");
    let line = text
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .find(|value| {
            value["fields"]["message"] == "mcp analytics event"
                && value["fields"]["event"] == "mcp_tool_call"
                && value["fields"]["tool"] == "get_profile"
                && value["fields"]["client_id"] == client_id
        })
        .expect("analytics log line for the tool call");
    let fields = &line["fields"];
    assert_eq!(fields["subject"], SUB);
    assert_eq!(fields["outcome"], "ok");
    assert!(fields["duration_ms"].as_u64().is_some());
    assert!(
        fields.get("error_code").is_none(),
        "no error invented: {fields}"
    );
}
