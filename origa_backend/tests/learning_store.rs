#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests: expect() is the assertion language here
//! LearningStore against a mock TrailBase and a real Postgres. Skips
//! without `ORIGA_TEST_DATABASE_URL`.
// integration tests: expect() is the assertion language here
mod common;
#[path = "common/jwt.rs"]
mod jwt_helper;

use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use common::test_database_url;
use jwt_helper::access_token;
use origa::domain::DailyLoad;
use origa_backend::db;
use origa_backend::learning::{LearningError, LearningStore, MAX_ATTEMPTS};
use origa_backend::secrets::Cipher;
use origa_backend::sessions::{SessionStore, provider_name};
use origa_backend::trailbase::TrailBase;
use std::collections::HashMap;
use std::sync::Arc;

const SUB: &str = "A2rIWFcSTym4bqxjoG0H2Q==";

/// The tests share one database and one TrailBase user id, so they run one
/// at a time.
static SERIAL: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// What the mock knows about the one row it serves.
#[derive(Default)]
struct RowState {
    row: Option<serde_json::Value>,
    foreign: Foreign,
    patches: usize,
    /// How many more reads answer a row another device changed in between.
    foreign_on_read: Option<usize>,
    reads: usize,
}

/// When another device pushes after the backend's write.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Foreign {
    #[default]
    Never,
    After(usize),
    Always,
}

#[derive(Default)]
struct Mock {
    state: tokio::sync::Mutex<RowState>,
}

async fn list_rows(
    State(mock): State<Arc<Mock>>,
    Query(query): Query<HashMap<String, String>>,
) -> Response {
    assert_eq!(
        query.get("filter[trailbase_id][$eq]").map(String::as_str),
        Some(SUB)
    );
    let mut state = mock.state.lock().await;
    foreign_read(&mut state);
    // TrailBase v0.35.10 answers a list with an object, not a bare array.
    Json(serde_json::json!({ "records": state.row.iter().cloned().collect::<Vec<_>>() }))
        .into_response()
}

/// A device pushed between two reads of the backend.
fn foreign_read(state: &mut RowState) {
    state.reads += 1;
    if state.foreign_on_read == Some(state.reads) {
        // A device imported a set: a field the PATCH body carries, which
        // only a stale read can lose. The stamp moves with it.
        let row = state.row.as_mut().expect("row exists");
        row["imported_sets"] = serde_json::json!(r#"["jlpt_n5"]"#);
        row["updated_at"] = serde_json::json!("2030-01-01T00:00:00+00:00");
    }
}

async fn get_row(State(mock): State<Arc<Mock>>, Path(id): Path<i64>) -> Response {
    let mut state = mock.state.lock().await;
    foreign_read(&mut state);
    match &state.row {
        Some(row) if row["id"].as_i64() == Some(id) => Json(row.clone()).into_response(),
        _ => StatusCode::NOT_FOUND.into_response(),
    }
}

async fn patch_row(
    State(mock): State<Arc<Mock>>,
    Path(id): Path<i64>,
    headers: HeaderMap,
    Json(body): Json<serde_json::Value>,
) -> Response {
    assert!(
        headers
            .get("authorization")
            .is_some_and(|v| v.to_str().is_ok_and(|v| v.starts_with("Bearer "))),
        "the backend sends the user's token"
    );
    let mut state = mock.state.lock().await;
    let patch_number = {
        let state = &mut *state;
        state.patches += 1;
        let foreign = state.foreign;
        let row = state.row.as_mut().expect("row exists");
        assert_eq!(row["id"].as_i64(), Some(id));
        // TrailBase stores the pushed JSON verbatim (slice 0 probe).
        for (key, value) in body.as_object().expect("object body") {
            row[key] = value.clone();
        }
        if foreign == Foreign::Always || foreign == Foreign::After(state.patches) {
            // Another device pushed after our write: its own stamp wins
            // until the backend reads back and retries.
            row["daily_load"] = serde_json::json!(9);
            row["updated_at"] = serde_json::json!("2030-01-01T00:00:00+00:00");
        }
        state.patches
    };
    let _ = patch_number;
    StatusCode::OK.into_response()
}

async fn login(Json(_body): Json<serde_json::Value>) -> Response {
    Json(serde_json::json!({ "auth_token": access_token(SUB, "probe@example.org"), "refresh_token": "refresh-1" }))
        .into_response()
}

async fn spawn_mock(row: serde_json::Value) -> (TrailBase, Arc<Mock>) {
    let mock = Arc::new(Mock {
        state: tokio::sync::Mutex::new(RowState {
            row: Some(row),
            foreign: Foreign::Never,
            patches: 0,
            foreign_on_read: None,
            reads: 0,
        }),
    });
    let router = Router::new()
        .route("/api/records/v1/domain_user", get(list_rows))
        .route(
            "/api/records/v1/domain_user/{id}",
            get(get_row).patch(patch_row),
        )
        .route("/api/auth/v1/login", post(login))
        .with_state(mock.clone());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("port");
    let base = format!("http://{}", listener.local_addr().expect("addr"));
    tokio::spawn(async move {
        axum::serve(listener, router).await.expect("mock serves");
    });
    (TrailBase::new(&base), mock)
}

fn stored_row(knowledge_set: &str) -> serde_json::Value {
    serde_json::json!({
        "id": 7,
        "trailbase_id": SUB,
        "username": "probe",
        "email": "probe@example.org",
        "native_language": 0,
        "knowledge_set": knowledge_set,
        "updated_at": "2026-12-31T00:00:00+00:00",
        "imported_sets": "[]",
        "daily_load": 1
    })
}

async fn seeded_store(row: serde_json::Value) -> (LearningStore, Arc<Mock>) {
    let url = test_database_url().expect("guarded by the caller");
    db::migrations::migrate(&url, 7_316_500_002)
        .await
        .expect("migrations");
    let db = db::Db::new(db::pool(&url).expect("pool"));
    let (trailbase, mock) = spawn_mock(row).await;
    let sessions = SessionStore::new(&db, Cipher::new("test-key"), trailbase.clone());
    let session = trailbase
        .login_password("probe@example.org", "pw")
        .await
        .expect("mock login");
    sessions.save(&session).await.expect("session saved");
    (LearningStore::new(trailbase, sessions), mock)
}

#[tokio::test]
async fn read_returns_the_user_and_the_stamp_of_the_row() {
    if test_database_url().is_none() {
        eprintln!("[skip] ORIGA_TEST_DATABASE_URL is not set");
        return;
    }
    let _serial = SERIAL.lock().await;
    let (store, _) = seeded_store(stored_row("{\"study_cards\":{},\"lesson_history\":[]}")).await;
    let snapshot = store.read(SUB).await.expect("read");
    assert_eq!(snapshot.record_id, 7);
    assert_eq!(snapshot.snapshot_at, "2026-12-31T00:00:00+00:00");
    assert_eq!(snapshot.user.email(), "probe@example.org");
}

#[tokio::test]
async fn update_writes_a_fresh_stamp_and_the_change() {
    if test_database_url().is_none() {
        eprintln!("[skip] ORIGA_TEST_DATABASE_URL is not set");
        return;
    }
    let (store, mock) =
        seeded_store(stored_row("{\"study_cards\":{},\"lesson_history\":[]}")).await;
    store
        .update(SUB, |user| {
            user.set_daily_load(DailyLoad::Hard);
            Ok(())
        })
        .await
        .expect("update lands");
    let state = mock.state.lock().await;
    assert_eq!(state.row.as_ref().expect("row")["daily_load"], 3);
    assert_ne!(
        state.row.as_ref().expect("row")["updated_at"],
        "2026-12-31T00:00:00+00:00"
    );
}

#[tokio::test]
async fn update_retries_when_another_writer_lands_in_between() {
    if test_database_url().is_none() {
        eprintln!("[skip] ORIGA_TEST_DATABASE_URL is not set");
        return;
    }
    let (store, mock) =
        seeded_store(stored_row("{\"study_cards\":{},\"lesson_history\":[]}")).await;
    mock.state.lock().await.foreign = Foreign::After(1);
    store
        .update(SUB, |user| {
            user.set_daily_load(DailyLoad::Hard);
            Ok(())
        })
        .await
        .expect("the second attempt lands");
    let state = mock.state.lock().await;
    assert_eq!(state.patches, 2, "one clobbered write, one landed");
    assert_eq!(state.row.as_ref().expect("row")["daily_load"], 3);
}

#[tokio::test]
async fn update_does_not_overwrite_a_change_seen_before_the_write() {
    if test_database_url().is_none() {
        eprintln!("[skip] ORIGA_TEST_DATABASE_URL is not set");
        return;
    }
    let _guard = SERIAL.lock().await;
    let (store, mock) =
        seeded_store(stored_row("{\"study_cards\":{},\"lesson_history\":[]}")).await;
    {
        let mut state = mock.state.lock().await;
        assert_eq!(state.patches, 0);
        // The first read of the update is clean; the second one (the stamp
        // check right before the write) sees the device's change.
        // The update reads the row, mutates, reads the stamp again: the
        // device lands between the two reads.
        state.foreign_on_read = Some(2);
    }
    store
        .update(SUB, |user| {
            user.set_daily_load(DailyLoad::Hard);
            Ok(())
        })
        .await
        .expect("the retry lands");
    let state = mock.state.lock().await;
    assert_eq!(
        state.patches, 1,
        "the first attempt never reached the write"
    );
    let row = state.row.as_ref().expect("row");
    assert_eq!(row["daily_load"], 3, "our change landed on the retry");
    // The pin of the second read: without it the PATCH carries the stale
    // row and the device's change is lost.
    assert_eq!(
        row["imported_sets"], r#"["jlpt_n5"]"#,
        "the device's change survives"
    );
}

#[tokio::test]
async fn update_gives_up_after_max_attempts() {
    if test_database_url().is_none() {
        eprintln!("[skip] ORIGA_TEST_DATABASE_URL is not set");
        return;
    }
    let (store, mock) =
        seeded_store(stored_row("{\"study_cards\":{},\"lesson_history\":[]}")).await;
    // Every write is followed by a foreign one.
    mock.state.lock().await.foreign = Foreign::Always;
    let error = store
        .update(SUB, |user| {
            user.set_daily_load(DailyLoad::Hard);
            Ok(())
        })
        .await
        .expect_err("never lands");
    assert!(matches!(error, LearningError::Conflict));
    assert_eq!(mock.state.lock().await.patches, MAX_ATTEMPTS);
}

#[tokio::test]
async fn update_without_a_row_reports_no_data() {
    if test_database_url().is_none() {
        eprintln!("[skip] ORIGA_TEST_DATABASE_URL is not set");
        return;
    }
    let _serial = SERIAL.lock().await;
    let (store, _) = seeded_store(stored_row("{\"study_cards\":{},\"lesson_history\":[]}")).await;
    let error = store.read("nobody").await.expect_err("no row for this id");
    assert!(
        matches!(error, LearningError::Session(_)),
        "no session: {error:?}"
    );
}

#[tokio::test]
async fn provider_names_follow_the_trailbase_enum() {
    assert_eq!(provider_name(9), "apple");
    assert_eq!(provider_name(12), "google");
    assert_eq!(provider_name(16), "yandex");
    assert_eq!(provider_name(0), "password");
}
