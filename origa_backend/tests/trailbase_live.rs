#![allow(clippy::unwrap_used, clippy::expect_used)] // integration tests: expect() is the assertion language here
//! The TrailBase client and the learning store against a real TrailBase
//! (the pinned release binary on the e2e fixture). Skips without
//! `ORIGA_TEST_TRAILBASE_URL`, `ORIGA_TEST_TRAILBASE_ADMIN_PASSWORD` and
//! `ORIGA_TEST_DATABASE_URL`; the runbook is in the task body of origa#3165.
// integration tests: expect() is the assertion language here
mod common;

use common::test_database_url;
use origa::domain::DailyLoad;
use origa_backend::db;
use origa_backend::learning::LearningStore;
use origa_backend::secrets::Cipher;
use origa_backend::sessions::SessionStore;
use origa_backend::trailbase::TrailBase;
use reqwest::Method;
use serde_json::{Value, json};

async fn admin_login(trailbase: &TrailBase, password: &str) -> Value {
    trailbase
        .request_json(
            Method::POST,
            "/api/auth/v1/login",
            None,
            None,
            Some(json!({ "email": "admin@localhost", "password": password })),
        )
        .await
        .expect("admin login")
}

/// Creates a verified password user through the admin API.
async fn create_user(trailbase: &TrailBase, admin: &Value, email: &str) {
    let created = trailbase
        .request_json(
            Method::POST,
            "/api/_admin/user",
            Some(admin["auth_token"].as_str().expect("admin token")),
            Some(admin["csrf_token"].as_str().expect("csrf token")),
            Some(json!({
                "email": email,
                "password": "Probe-pass-12345",
                "verified": true,
                "admin": false
            })),
        )
        .await
        .expect("admin create user");
    assert!(
        created["id"].is_string(),
        "admin create answers with the id: {created}"
    );
}

/// The row the client would create on first sync.
async fn create_row(
    trailbase: &TrailBase,
    session: &origa_backend::trailbase::Session,
    email: &str,
) {
    let created = trailbase
        .request_json(
            Method::POST,
            "/api/records/v1/domain_user",
            Some(&session.auth_token),
            None,
            Some(json!({
                "username": "live",
                "email": email,
                "native_language": 0,
                "knowledge_set": "{\"study_cards\":{},\"lesson_history\":[]}",
                "imported_sets": "[]",
                "daily_load": 1,
                "trailbase_id": session.claims.sub,
                "updated_at": "2026-12-31T00:00:00+00:00"
            })),
        )
        .await
        .expect("create row");
    assert!(
        created["ids"].is_array(),
        "create answers with ids: {created}"
    );
}

fn env(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|value| !value.is_empty())
}

#[tokio::test]
async fn login_read_update_against_real_trailbase() {
    let (Some(base), Some(admin_password), Some(database_url)) = (
        env("ORIGA_TEST_TRAILBASE_URL"),
        env("ORIGA_TEST_TRAILBASE_ADMIN_PASSWORD"),
        test_database_url(),
    ) else {
        eprintln!(
            "[skip] ORIGA_TEST_TRAILBASE_URL, ORIGA_TEST_TRAILBASE_ADMIN_PASSWORD or ORIGA_TEST_DATABASE_URL is not set"
        );
        return;
    };
    let trailbase = TrailBase::new(&base);
    let admin = admin_login(&trailbase, &admin_password).await;
    let email = format!("live-{}@example.org", std::process::id());
    create_user(&trailbase, &admin, &email).await;

    // Login: the client decodes the claims TrailBase really issues.
    let session = trailbase
        .login_password(&email, "Probe-pass-12345")
        .await
        .expect("password login");
    assert_eq!(session.claims.email.as_deref(), Some(email.as_str()));
    assert!(session.refresh_token.is_some());
    create_row(&trailbase, &session, &email).await;

    // Through the store: the session is stored encrypted, read and update land.
    db::migrations::migrate(&database_url, 7_316_500_003)
        .await
        .expect("migrations");
    let db = db::Db::new(db::pool(&database_url).expect("pool"));
    let sessions = SessionStore::new(&db, Cipher::new("test-key"), trailbase.clone());
    sessions.save(&session).await.expect("session saved");
    let store = LearningStore::new(trailbase.clone(), sessions);
    let snapshot = store.read(&session.claims.sub).await.expect("read");
    assert_eq!(snapshot.user.email(), email);

    store
        .update(&session.claims.sub, |user| {
            user.set_daily_load(DailyLoad::Hard);
            Ok(())
        })
        .await
        .expect("update lands");
    let records = trailbase.records(&session.auth_token);
    let after = records
        .fetch(&session.claims.sub)
        .await
        .expect("fetch")
        .expect("row");
    assert_eq!(*after.user.daily_load(), DailyLoad::Hard);
    assert_ne!(
        after.updated_at, "2026-12-31T00:00:00+00:00",
        "a fresh stamp"
    );
}

/// The account that never opened the app (MCP-3165-1): the store creates the
/// learning row on the first call, against the real TrailBase.
#[tokio::test]
async fn chat_account_gets_its_learning_row_from_the_store() {
    let (Some(base), Some(admin_password), Some(database_url)) = (
        env("ORIGA_TEST_TRAILBASE_URL"),
        env("ORIGA_TEST_TRAILBASE_ADMIN_PASSWORD"),
        test_database_url(),
    ) else {
        eprintln!("[skip] live TrailBase variables are not set");
        return;
    };
    let trailbase = TrailBase::new(&base);
    let admin = admin_login(&trailbase, &admin_password).await;
    let email = format!("chat-{}@example.org", std::process::id());
    create_user(&trailbase, &admin, &email).await;
    let session = trailbase
        .login_password(&email, "Probe-pass-12345")
        .await
        .expect("password login");

    db::migrations::migrate(&database_url, 7_316_500_004)
        .await
        .expect("migrations");
    let db = db::Db::new(db::pool(&database_url).expect("pool"));
    let sessions = SessionStore::new(&db, Cipher::new("test-key"), trailbase.clone());
    sessions.save(&session).await.expect("session saved");
    let store = LearningStore::new(trailbase.clone(), sessions);
    let records = trailbase.records(&session.auth_token);
    assert!(
        records
            .fetch(&session.claims.sub)
            .await
            .expect("fetch")
            .is_none(),
        "a chat account starts without a learning row"
    );

    store
        .ensure(&session.claims.sub, origa::domain::NativeLanguage::Russian)
        .await
        .expect("the first call creates the row");
    // The second call is a no-op, the row stays one.
    store
        .ensure(&session.claims.sub, origa::domain::NativeLanguage::Russian)
        .await
        .expect("ensure is idempotent");
    let snapshot = store.read(&session.claims.sub).await.expect("read");
    assert_eq!(snapshot.user.email(), email);
    assert_eq!(
        *snapshot.user.native_language(),
        origa::domain::NativeLanguage::Russian
    );
}
