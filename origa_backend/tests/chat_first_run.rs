#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests: expect() is the assertion language here
//! The account that is born inside the chat connection (MCP-3165-1): the user
//! registers on `/oauth/login`, approves the consent and never opened the
//! app. Pins of the tester round of origa#3165: the day queue after an
//! import, the text tools after the production dictionary load, the
//! first-use tools without a learning row, the sign-up message when the
//! upstream wants the email confirmed first. Skips without
//! `ORIGA_TEST_DATABASE_URL`; the tools that read the corpus also skip
//! without the local corpus.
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
const EN: &str = include_str!("../../origa_landing/content/assistant/en/ui/strings.json");
const RU: &str = include_str!("../../origa_landing/content/assistant/ru/ui/strings.json");
const JA: &str = include_str!("../../origa_landing/content/assistant/ja/ui/strings.json");
const KO: &str = include_str!("../../origa_landing/content/assistant/ko/ui/strings.json");
const VI: &str = include_str!("../../origa_landing/content/assistant/vi/ui/strings.json");

/// The service strings of every locale the sign-up page is pinned in:
/// (`accept-language`, the raw `strings.json`).
const SIGN_UP_LOCALES: [(&str, &str); 5] =
    [("en", EN), ("ru", RU), ("ja", JA), ("ko", KO), ("vi", VI)];

/// The mock TrailBase: no learning row until one is created, and the sign-up
/// route that asks for the email confirmation before the first login.
#[derive(Default)]
struct MockState {
    row: Option<Value>,
    /// Logins answer 401 after a sign-up, like an upstream that wants the
    /// email confirmed first.
    confirm_before_login: bool,
    signed_up: bool,
    posts: usize,
    /// The list endpoint refuses with 503 (a transport failure of the
    /// upstream, not a missing row).
    fail_list: bool,
}

async fn mock_trailbase(state: Arc<Mutex<MockState>>) -> TrailBase {
    let by_trailbase = state.clone();
    let list = move |Query(_query): Query<HashMap<String, String>>| {
        let state = by_trailbase.clone();
        async move {
            let guard = state.lock().expect("mock lock");
            if guard.fail_list {
                return StatusCode::SERVICE_UNAVAILABLE.into_response();
            }
            let rows: Vec<Value> = guard.row.iter().cloned().collect();
            Json(json!({ "records": rows })).into_response()
        }
    };
    let by_create = state.clone();
    let create = move |Json(body): Json<Value>| {
        let state = by_create.clone();
        async move {
            let mut guard = state.lock().expect("mock lock");
            guard.posts += 1;
            let id = guard.posts as i64;
            let mut row = body;
            row["id"] = json!(id);
            guard.row = Some(row);
            (StatusCode::CREATED, Json(json!({ "ids": [id] })))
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
            let row = guard.row.as_mut().expect("row exists");
            assert_eq!(row["id"].as_i64(), Some(id));
            for (key, value) in body.as_object().expect("object body") {
                row[key] = value.clone();
            }
            StatusCode::OK.into_response()
        }
    };
    let by_signup = state.clone();
    let signup = move || {
        let state = by_signup.clone();
        async move {
            state.lock().expect("mock lock").signed_up = true;
            StatusCode::OK.into_response()
        }
    };
    let by_login = state.clone();
    let login = move || {
        let state = by_login.clone();
        async move {
            let guard = state.lock().expect("mock lock");
            if guard.confirm_before_login && guard.signed_up {
                return StatusCode::UNAUTHORIZED.into_response();
            }
            Json(json!({
                "auth_token": access_token(SUB, "probe@example.org"),
                "refresh_token": "refresh-1"
            }))
            .into_response()
        }
    };
    let router = Router::new()
        .route("/api/auth/v1/login", post(login))
        .route("/api/auth/v1/register", post(signup))
        .route("/api/records/v1/domain_user", get(list).post(create))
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

fn local_corpus() -> Option<String> {
    std::env::var("ORIGA_CDN_DIR")
        .ok()
        .filter(|value| !value.is_empty())
        .or_else(|| {
            let home = std::env::var("HOME").ok()?;
            let candidate = std::path::Path::new(&home).join("origa-cdn");
            candidate
                .join("manifest.json")
                .exists()
                .then(|| candidate.to_string_lossy().into_owned())
        })
}

/// The dictionary globals are process-wide: the tools under test load them
/// the way `main` does, once per test process.
async fn load_dictionary(dir: &str) {
    static LOADED: tokio::sync::OnceCell<()> = tokio::sync::OnceCell::const_new();
    LOADED
        .get_or_init(|| async {
            origa_backend::dictionary::load(&origa_backend::dictionary::Source::Dir(dir.into()))
                .await
                .expect("dictionary loads");
        })
        .await;
}

/// One advisory lock key for every test of the file: the test threads of
/// one binary must not migrate `refinery_schema_history` in parallel on an
/// empty database.
const MIGRATION_LOCK_KEY: i64 = 7_316_500_005;

async fn app(
    url: &str,
    mock_state: Arc<Mutex<MockState>>,
    lock: i64,
) -> (Router, Arc<oauth::HostState>) {
    db::migrations::migrate(url, lock)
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
        trailbase_url: "http://127.0.0.1:9".into(),
        cdn_base_url: "https://cdn.example.org".into(),
        cdn_dir: None,
        secret_key: "test-key".into(),
        token_pepper: "test-pepper".into(),
        migration_lock_key: lock,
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
    (origa_backend::http::router(state), host)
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

async fn seed_token(host: &oauth::HostState, client_id: &str, token: &str) {
    use oauth_as::Storage;
    let now = std::time::SystemTime::now();
    let mut record = oauth_as::IssuedToken::new(
        token.to_string(),
        oauth_as::ClientId::new(client_id.to_string()),
        Some(SUB.to_string()),
        oauth_as::ScopeSet::from_tokens(["read", "review", "write"]).expect("scopes parse"),
        now,
        now + std::time::Duration::from_secs(3600),
    );
    record.resource = vec![format!("{ISSUER}/mcp")];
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

/// Calls one tool through `POST /mcp` and returns its `structuredContent`.
async fn tool(router: &Router, token: &str, name: &str, arguments: Value) -> Value {
    let (status, body) = call(
        router,
        "/mcp",
        Some(token),
        json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call",
                "params": { "name": name, "arguments": arguments } }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{name}: {body}");
    body["result"]["structuredContent"]
        .as_object()
        .unwrap_or_else(|| panic!("{name} answers with structuredContent: {body}"))
        .clone()
        .into()
}

fn string(text: &str, key: &str) -> String {
    serde_json::from_str::<HashMap<String, String>>(text)
        .expect("strings.json parses")
        .remove(key)
        .unwrap_or_else(|| panic!("{key} is in strings.json"))
}

/// A chat-only account: no learning row, the client app never ran. The
/// catalogue and the first import are the tools the bot reaches for, they
/// must work on such an account (MCP-3165-1: the account is born inside the
/// connection, the chat goes on without the app).
#[tokio::test]
async fn fresh_chat_account_lists_sets_and_imports_without_the_app() {
    let Some(url) = test_database_url() else {
        eprintln!("[skip] ORIGA_TEST_DATABASE_URL is not set");
        return;
    };
    let Some(dir) = local_corpus() else {
        eprintln!("[skip] local corpus not found");
        return;
    };
    load_dictionary(&dir).await;
    let mock_state = Arc::new(Mutex::new(MockState::default()));
    let (router, host) = app(&url, mock_state.clone(), MIGRATION_LOCK_KEY).await;
    let client_id = register_client(&router).await;
    seed_token(&host, &client_id, "fresh-token").await;

    let sets = tool(&router, "fresh-token", "list_sets", json!({})).await;
    assert_eq!(
        sets["ok"],
        json!(true),
        "list_sets is a catalogue, it needs no learning row: {sets}"
    );
    assert!(sets["data"]["sets"].is_array(), "{sets}");

    let imported = tool(
        &router,
        "fresh-token",
        "import_set",
        json!({ "set_id": "jlpt_n5" }),
    )
    .await;
    assert_eq!(
        imported["ok"],
        json!(true),
        "import_set is the way into the data for a chat-only account: {imported}"
    );
    let created = imported["data"]["created"]
        .as_array()
        .expect("created is a list");
    assert!(!created.is_empty(), "{imported}");

    let profile = tool(&router, "fresh-token", "get_profile", json!({})).await;
    assert_eq!(profile["ok"], json!(true), "{profile}");
    assert!(profile["data"]["cards_total"].as_u64().unwrap_or(0) > 0);
}

/// The day queue after an import: 600 new cards and a daily load. By
/// default the queue holds no new cards (task #3582 slice 3); with
/// `include_new=true` the bot gets the new cards of the day up to the
/// daily budget (the `lesson_builder` rule).
#[tokio::test]
async fn day_queue_offers_the_new_cards_after_an_import() {
    let Some(url) = test_database_url() else {
        eprintln!("[skip] ORIGA_TEST_DATABASE_URL is not set");
        return;
    };
    let Some(dir) = local_corpus() else {
        eprintln!("[skip] local corpus not found");
        return;
    };
    load_dictionary(&dir).await;
    let mock_state = Arc::new(Mutex::new(MockState {
        row: Some(stored_row()),
        ..MockState::default()
    }));
    let (router, host) = app(&url, mock_state, MIGRATION_LOCK_KEY).await;
    let client_id = register_client(&router).await;
    seed_token(&host, &client_id, "queue-token").await;

    let imported = tool(
        &router,
        "queue-token",
        "import_set",
        json!({ "set_id": "jlpt_n5" }),
    )
    .await;
    assert_eq!(imported["ok"], json!(true), "{imported}");

    // `daily_load: 2` is the Medium load: 21 new cards a day in the domain
    // (`DailyBudget::new_cards_per_day`), the same budget the app's lesson
    // builder spends.
    let budget =
        origa::domain::DailyBudget::from_load(origa::domain::DailyLoad::Medium).new_cards_per_day();
    let default_queue = tool(&router, "queue-token", "get_due_queue", json!({})).await;
    assert_eq!(default_queue["ok"], json!(true), "{default_queue}");
    assert_eq!(
        default_queue["data"]["cards"]
            .as_array()
            .expect("cards")
            .len(),
        0,
        "new cards are out of the default queue: {default_queue}"
    );
    assert_eq!(
        default_queue["data"]["new_count"].as_u64().unwrap_or(0) as usize,
        budget,
        "new_count names today's issuable new cards: {default_queue}"
    );

    let queue = tool(
        &router,
        "queue-token",
        "get_due_queue",
        json!({ "include_new": true }),
    )
    .await;
    assert_eq!(queue["ok"], json!(true), "{queue}");
    let count = queue["data"]["count"].as_u64().unwrap_or(0);
    assert!(
        count > 0,
        "a day with only new cards still has a queue: {queue}"
    );
    // The queue never offers more new cards than the daily budget.
    assert_eq!(
        count as usize, budget,
        "the queue of the day follows the daily load: {queue}"
    );
}

/// The text tools after the production dictionary load (`main` loads the
/// dictionary and nothing else): the tokenizer must be ready.
#[tokio::test]
async fn text_tools_tokenize_after_the_production_dictionary_load() {
    let Some(url) = test_database_url() else {
        eprintln!("[skip] ORIGA_TEST_DATABASE_URL is not set");
        return;
    };
    let Some(dir) = local_corpus() else {
        eprintln!("[skip] local corpus not found");
        return;
    };
    load_dictionary(&dir).await;
    let mock_state = Arc::new(Mutex::new(MockState {
        row: Some(stored_row()),
        ..MockState::default()
    }));
    let (router, host) = app(&url, mock_state, MIGRATION_LOCK_KEY).await;
    let client_id = register_client(&router).await;
    seed_token(&host, &client_id, "text-token").await;
    let text = "私は毎日日本語を勉強しています。";

    let coverage = tool(
        &router,
        "text-token",
        "check_text_coverage",
        json!({ "text": text }),
    )
    .await;
    assert_eq!(coverage["ok"], json!(true), "{coverage}");
    assert!(
        coverage["data"]["tokens_total"].as_u64().unwrap_or(0) > 0,
        "{coverage}"
    );
    assert!(coverage["data"]["coverage_pct"].is_number(), "{coverage}");

    let mined = tool(&router, "text-token", "mine_text", json!({ "text": text })).await;
    assert_eq!(mined["ok"], json!(true), "{mined}");

    let writing = tool(
        &router,
        "text-token",
        "check_writing",
        json!({ "text": text }),
    )
    .await;
    assert_eq!(writing["ok"], json!(true), "{writing}");
}

/// Sign-up inside the connection when the upstream wants the email confirmed
/// first: the page names the confirmation, it does not blame the password.
#[tokio::test]
async fn sign_up_names_the_email_confirmation_instead_of_a_wrong_password() {
    let Some(url) = test_database_url() else {
        eprintln!("[skip] ORIGA_TEST_DATABASE_URL is not set");
        return;
    };
    let mock_state = Arc::new(Mutex::new(MockState {
        confirm_before_login: true,
        ..MockState::default()
    }));
    let (router, _host) = app(&url, mock_state.clone(), MIGRATION_LOCK_KEY).await;
    mock_state.lock().expect("mock lock").signed_up = false;

    let mut form = HashMap::new();
    form.insert("action", "register");
    form.insert("email", "new@example.org");
    form.insert("password", "Probe-pass-12345");
    form.insert("next", "/");
    let (status, _headers, html) = post_form(&router, "/oauth/login", form, "en").await;
    assert_eq!(status, StatusCode::OK, "{html}");
    assert!(
        mock_state.lock().expect("mock lock").signed_up,
        "the sign-up reached the upstream"
    );
    let shown = visible_text(&html);
    assert!(
        shown.contains(&string(EN, "register_confirm_email")),
        "the page tells the user to confirm the email: {shown}"
    );
    assert!(
        !shown.contains("Wrong email or password."),
        "the password is right, the email is just not confirmed yet: {shown}"
    );

    let mut form = HashMap::new();
    form.insert("action", "register");
    form.insert("email", "new@example.org");
    form.insert("password", "Probe-pass-12345");
    form.insert("next", "/");
    let (status, _headers, html) = post_form(&router, "/oauth/login", form, "ru").await;
    assert_eq!(status, StatusCode::OK, "{html}");
    let shown = visible_text(&html);
    assert!(
        shown.contains(&string(RU, "register_confirm_email")),
        "the sign-up page names the email confirmation in Russian too: {shown}"
    );
    assert!(
        !shown.contains("Неверная почта или пароль."),
        "the password alone is not blamed in Russian either: {shown}"
    );

    // The remaining locales of the page, the same assertion (test review
    // round 2: a mixed-language string in `ja` passed the EN/RU pin).
    for (locale, strings) in SIGN_UP_LOCALES.into_iter().skip(2) {
        let mut form = HashMap::new();
        form.insert("action", "register");
        form.insert("email", "new@example.org");
        form.insert("password", "Probe-pass-12345");
        form.insert("next", "/");
        let (status, _headers, html) = post_form(&router, "/oauth/login", form, locale).await;
        assert_eq!(status, StatusCode::OK, "{locale}: {html}");
        let shown = visible_text(&html);
        assert!(
            shown.contains(&string(strings, "register_confirm_email")),
            "the sign-up page names the email confirmation in {locale}: {shown}"
        );
    }
}

/// The Japanese service strings are Japanese: no Hangul syllables (test
/// round 5 found `register_confirm_email` ending in a Korean word).
#[test]
fn japanese_service_strings_carry_no_hangul() {
    let hangul = JA
        .char_indices()
        .filter(|(_, character)| ('\u{AC00}'..='\u{D7A3}').contains(character))
        .collect::<Vec<_>>();
    assert!(
        hangul.is_empty(),
        "ja/ui/strings.json carries Hangul at {:?}: {}",
        hangul.iter().map(|(offset, _)| offset).collect::<Vec<_>>(),
        JA.lines()
            .find(|line| line.contains("register_confirm_email"))
            .unwrap_or_default()
    );
}

async fn post_form(
    router: &Router,
    uri: &str,
    form: HashMap<&str, &str>,
    language: &str,
) -> (StatusCode, axum::http::HeaderMap, String) {
    // ASCII values only: `key=value` pairs need no percent-encoding here.
    let body = form
        .iter()
        .map(|(key, value)| format!("{key}={value}"))
        .collect::<Vec<_>>()
        .join("&");
    let request = Request::builder()
        .method(Method::POST)
        .uri(uri)
        .header("content-type", "application/x-www-form-urlencoded")
        .header("accept-language", language)
        .body(Body::from(body))
        .expect("request builds");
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

/// The text a visitor reads on the page: tags and the style block removed.
fn visible_text(html: &str) -> String {
    let Some((_head, tail)) = html.split_once("<style>") else {
        return tags_off(html);
    };
    let Some((_style, rest)) = tail.split_once("</style>") else {
        return tags_off(html);
    };
    tags_off(rest)
}

fn tags_off(html: &str) -> String {
    html.split('<')
        .filter_map(|part| part.split_once('>').map(|(_, text)| text))
        .flat_map(str::split_whitespace)
        .collect::<Vec<_>>()
        .join(" ")
}

/// `rate_card` on an id the user does not have answers `not_found`
/// (appendix A), not a malformed argument.
#[tokio::test]
async fn rate_card_answers_not_found_for_an_unknown_card() {
    let Some(url) = test_database_url() else {
        eprintln!("[skip] ORIGA_TEST_DATABASE_URL is not set");
        return;
    };
    let mock_state = Arc::new(Mutex::new(MockState {
        row: Some(stored_row()),
        ..MockState::default()
    }));
    let (router, host) = app(&url, mock_state, MIGRATION_LOCK_KEY).await;
    let client_id = register_client(&router).await;
    seed_token(&host, &client_id, "rate-token").await;

    let rated = tool(
        &router,
        "rate-token",
        "rate_card",
        json!({ "id": "01ARZ3NDEKTSV4RRFFQ69G5FAV", "rating": "good" }),
    )
    .await;
    assert_eq!(rated["ok"], json!(false), "{rated}");
    assert_eq!(rated["error"]["code"], json!("not_found"), "{rated}");
}

/// A failing upstream read is not a missing row: nothing is created and the
/// tool reports the upstream, the chat account keeps its state.
#[tokio::test]
async fn upstream_read_failure_does_not_create_a_learning_row() {
    let Some(url) = test_database_url() else {
        eprintln!("[skip] ORIGA_TEST_DATABASE_URL is not set");
        return;
    };
    let Some(dir) = local_corpus() else {
        eprintln!("[skip] local corpus not found");
        return;
    };
    load_dictionary(&dir).await;
    let mock_state = Arc::new(Mutex::new(MockState {
        fail_list: true,
        ..MockState::default()
    }));
    let (router, host) = app(&url, mock_state.clone(), MIGRATION_LOCK_KEY).await;
    let client_id = register_client(&router).await;
    seed_token(&host, &client_id, "upstream-token").await;

    let imported = tool(
        &router,
        "upstream-token",
        "import_set",
        json!({ "set_id": "jlpt_n5" }),
    )
    .await;
    assert_eq!(imported["ok"], json!(false), "{imported}");
    assert_eq!(
        imported["error"]["code"],
        json!("upstream_unavailable"),
        "{imported}"
    );
    let guard = mock_state.lock().expect("mock lock");
    assert_eq!(guard.posts, 0, "no row is created over a failed read");
    assert!(guard.row.is_none(), "no row is created over a failed read");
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
        "daily_load": 2
    })
}

/// The plain sign-in form of an address that still needs confirmation: the
/// upstream answers the same empty 401 for a wrong password and for an
/// unconfirmed email, so the page names both instead of blaming the password.
#[tokio::test]
async fn plain_sign_in_names_the_unconfirmed_email_too() {
    let Some(url) = test_database_url() else {
        eprintln!("[skip] ORIGA_TEST_DATABASE_URL is not set");
        return;
    };
    let mock_state = Arc::new(Mutex::new(MockState {
        confirm_before_login: true,
        ..MockState::default()
    }));
    let (router, _host) = app(&url, mock_state.clone(), MIGRATION_LOCK_KEY).await;
    mock_state.lock().expect("mock lock").signed_up = true;

    let mut form = HashMap::new();
    form.insert("action", "login");
    form.insert("email", "new@example.org");
    form.insert("password", "Probe-pass-12345");
    form.insert("next", "/");
    let (status, _headers, html) = post_form(&router, "/oauth/login", form, "en").await;
    assert_eq!(status, StatusCode::OK, "{html}");
    let shown = visible_text(&html);
    assert!(
        shown.contains(&string(EN, "login_failed_or_unconfirmed")),
        "the plain form names the unconfirmed email as a possible cause: {shown}"
    );
    assert!(
        !shown.contains(
            // the retired text that blamed the password alone
            "Wrong email or password."
        ),
        "the password alone is not blamed: {shown}"
    );

    let mut form = HashMap::new();
    form.insert("action", "login");
    form.insert("email", "new@example.org");
    form.insert("password", "Probe-pass-12345");
    form.insert("next", "/");
    let (status, _headers, html) = post_form(&router, "/oauth/login", form, "ru").await;
    assert_eq!(status, StatusCode::OK, "{html}");
    let shown = visible_text(&html);
    assert!(
        shown.contains(&string(RU, "login_failed_or_unconfirmed")),
        "the plain form names the unconfirmed email in Russian too: {shown}"
    );
    assert!(
        !shown.contains(
            // the retired text that blamed the password alone
            "Неверная почта или пароль."
        ),
        "the password alone is not blamed in Russian either: {shown}"
    );
}

/// The landing page of every locale and `llms.txt` describe the revocation
/// the way the service works: the connections page asks for a confirmation
/// (tester round 2, bug 2: the page promised a one-click revocation).
#[test]
fn landing_describes_the_revocation_with_a_confirmation() {
    let pages = [
        (
            "en",
            include_str!("../../origa_landing/content/assistant/en/index.md"),
            "confirm",
        ),
        (
            "ru",
            include_str!("../../origa_landing/content/assistant/ru/index.md"),
            "подтверждение",
        ),
        (
            "ja",
            include_str!("../../origa_landing/content/assistant/ja/index.md"),
            "確認",
        ),
        (
            "ko",
            include_str!("../../origa_landing/content/assistant/ko/index.md"),
            "확인",
        ),
        (
            "vi",
            include_str!("../../origa_landing/content/assistant/vi/index.md"),
            "xác nhận",
        ),
    ];
    let one_click = [
        "one click",
        "one-click",
        "1-click",
        "один клик",
        "одно нажатие",
        "ワンクリック",
        "원클릭",
        "한 번의 클릭",
        "một cú nhấp",
        "một lần nhấp",
    ];
    for (locale, page, confirmation) in pages {
        let revoke: Vec<&str> = page
            .lines()
            .filter(|line| line.contains("oauth/connections"))
            .collect();
        assert_eq!(
            revoke.len(),
            1,
            "{locale}: one paragraph about the connections page"
        );
        let paragraph = revoke[0].to_lowercase();
        assert!(
            paragraph.contains(confirmation),
            "{locale}: the paragraph names the confirmation before a revocation: {paragraph}"
        );
        for promise in one_click {
            assert!(
                !paragraph.contains(promise),
                "{locale}: the page still promises a one-click revocation: {paragraph}"
            );
        }
    }
    let llms = include_str!("../../origa_landing/public/llms.txt").to_lowercase();
    // The file is hard-wrapped: the sentence is read as one line.
    let joined = llms.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(
        joined.contains("revokes it after a confirmation"),
        "llms.txt describes the revocation confirmation: {joined}"
    );
    for promise in one_click {
        assert!(
            !joined.contains(promise),
            "llms.txt still promises a one-click revocation: {promise}"
        );
    }
}
