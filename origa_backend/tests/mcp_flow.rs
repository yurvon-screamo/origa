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
use origa_backend::secrets::Cipher;
use origa_backend::sessions::SessionStore;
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
    let list = move |Query(query): Query<HashMap<String, String>>| {
        let state = by_trailbase.clone();
        async move {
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

async fn app(url: &str, mock_state: Arc<Mutex<MockState>>) -> (Router, Arc<oauth::HostState>) {
    db::migrations::migrate(url, 7_316_500_005)
        .await
        .expect("migrations");
    let db = db::Db::new(db::pool(url).expect("pool"));
    let trailbase = mock_trailbase(mock_state).await;
    let sessions = SessionStore::new(&db, Cipher::new("test-key"), trailbase.clone());
    let session = trailbase
        .login_password("probe@example.org", "pw")
        .await
        .expect("mock login");
    sessions.save(&session).await.expect("session saved");
    let config = origa_backend::config::Config {
        listen_addr: "127.0.0.1:0".into(),
        database_url: url.into(),
        api_url: ISSUER.into(),
        app_url: "http://127.0.0.1:1420".into(),
        trailbase_url: "http://127.0.0.1:9".into(),
        cdn_base_url: "https://cdn.example.org".into(),
        cdn_dir: None,
        secret_key: "test-key".into(),
        token_pepper: "test-pepper".into(),
        migration_lock_key: 7_316_500_005,
    };
    let host = oauth::build(&config, &db, trailbase.clone(), sessions.clone())
        .await
        .expect("oauth build");
    let state = Arc::new(AppState {
        db,
        trailbase: trailbase.clone(),
        sessions: sessions.clone(),
        learning: LearningStore::new(trailbase, sessions),
        oauth: host.clone(),
        dictionary_source: origa_backend::dictionary::Source::http("https://cdn.example.org"),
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
            "auth_token={}&refresh_token=refresh-1&next=%2Foauth%2Fconnections",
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
        json!({ "client_id": client_id, "scope": "read",
                "decision": "once", "refresh_token": "refresh-1" }),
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
        .header("x-refresh-token", "refresh-1")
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

    // A forged refresh token lists nothing.
    let request = Request::builder()
        .method(Method::GET)
        .uri("/oauth/connections")
        .header("x-refresh-token", "forged")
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
    origa_backend::dictionary::load(&origa_backend::dictionary::Source::Dir(dir.into()))
        .await
        .expect("dictionary loads");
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
