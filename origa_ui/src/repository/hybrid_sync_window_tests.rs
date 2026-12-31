//! Окно перезаписи полного прохода синка (uwuwu#3461): запись действия
//! пользователя (заведение слов, оценка), попавшая между чтением снапшота
//! синка и его локальной записью, не теряется ни локально, ни на сервере.
#![allow(clippy::unwrap_used, clippy::expect_used)] // test module: its helpers sit outside `#[test]` bodies, which clippy.toml exempts

use std::sync::{Arc, Mutex};

use origa::domain::{Card, OrigaError, Question, User, VocabularyCard};
use origa::traits::UserRepository;
use serde_json::{Value, json};
type MetaStore = InMemorySyncMetaStore;
use ulid::Ulid;

use super::sync_tests::{SpyLocal, SpyRemote, fixture_user};
use super::{SyncGate, sync_merge, sync_merge_gated};
use crate::repository::hybrid_repository::LocalUserPresence;
use crate::repository::sync_meta_store::InMemorySyncMetaStore;
use crate::repository::trailbase_repository::{RemoteRow, RemoteUserSource, SavedWireRow};

/// Локальный шпион с одноразовым крюком после `get_current_user`: имитирует
/// действие пользователя, записанное в хранилище сразу после чтения снапшота.
struct HookLocal {
    inner: SpyLocal,
    on_read: Mutex<Option<Box<dyn Fn() + Send + Sync>>>,
}

impl HookLocal {
    fn new(inner: SpyLocal, on_read: Box<dyn Fn() + Send + Sync>) -> Self {
        Self {
            inner,
            on_read: Mutex::new(Some(on_read)),
        }
    }
}

impl UserRepository for HookLocal {
    async fn get_current_user(&self) -> Result<Option<User>, OrigaError> {
        let read = self.inner.get_current_user().await?;
        let hook = self.on_read.lock().unwrap().take();
        if let Some(hook) = hook {
            hook();
        }
        Ok(read)
    }

    async fn save(&self, user: &User) -> Result<(), OrigaError> {
        self.inner.save(user).await
    }

    async fn delete(&self, user_id: Ulid) -> Result<(), OrigaError> {
        self.inner.delete(user_id).await
    }
}

impl LocalUserPresence for HookLocal {
    async fn has_any_user(&self) -> Result<bool, OrigaError> {
        self.inner.has_any_user().await
    }
}

/// Удалённый шпион, запоминающий каждого пользователя, ушедшего на сервер.
struct RecordingRemote {
    inner: SpyRemote,
    pushed: Arc<Mutex<Vec<User>>>,
}

impl RemoteUserSource for RecordingRemote {
    async fn find_current_raw(&self) -> Result<Option<RemoteRow>, OrigaError> {
        self.inner.find_current_raw().await
    }

    async fn save_with_record_id(
        &self,
        record_id: i64,
        user: &User,
    ) -> Result<SavedWireRow, OrigaError> {
        self.pushed.lock().unwrap().push(user.clone());
        self.inner.save_with_record_id(record_id, user).await
    }

    async fn create(&self, user: &User) -> Result<SavedWireRow, OrigaError> {
        self.inner.create(user).await
    }

    async fn fetch_if_changed(
        &self,
        record_id: i64,
        seen_updated_at: &str,
    ) -> Result<Option<RemoteRow>, OrigaError> {
        self.inner
            .fetch_if_changed(record_id, seen_updated_at)
            .await
    }
}

fn remote_row(email: &str) -> Value {
    json!({
        "id": 7,
        "trailbase_id": "018f3f21-7f9f-7bbb-ade0-8d4d9e16c7e1",
        "username": "fixture",
        "email": email,
        "native_language": 0,
        "knowledge_set": "{\"study_cards\":{},\"lesson_history\":[]}",
        "updated_at": "2026-09-02T18:00:00Z"
    })
}

fn vocab_card(word: &str) -> Card {
    Card::Vocabulary(VocabularyCard::new_with_pos(
        Question::new(word.to_string()).expect("question"),
        None,
        None,
    ))
}

fn card_count(user: &User) -> usize {
    user.knowledge_set().study_cards().len()
}

/// Один прогон: синк с «действием пользователя» (три новых слова) внутри
/// окна чтения снапшота. Возвращает (локальный пользователь после синка,
/// последний отправленный на сервер пользователь).
fn run_sync_with_in_window_save(gated: bool) -> (User, User) {
    let local = SpyLocal::with_user(fixture_user("a@example.com"));
    let remote = RecordingRemote {
        inner: SpyRemote::new(vec![remote_row("a@example.com")]),
        pushed: Arc::new(Mutex::new(Vec::new())),
    };
    let meta = MetaStore::default();
    // Грязный флаг гонит проход полным путём (мимо дельта-проба).
    meta.mark_dirty_direct();

    let action_local = local.clone();
    let action_meta = meta.clone();
    let hook_local = HookLocal::new(
        local.clone(),
        Box::new(move || {
            // Synchronous store write: the hook runs inside an executor.
            let mut user = action_local
                .state
                .lock()
                .unwrap()
                .clone()
                .expect("user present");
            for word in ["犬", "猫", "鳥"] {
                user.create_card(vocab_card(word)).expect("card created");
            }
            *action_local.state.lock().unwrap() = Some(user);
            action_meta.mark_dirty_direct();
        }),
    );

    if gated {
        let gate: SyncGate = Arc::new(futures::lock::Mutex::new(()));
        futures::executor::block_on(sync_merge_gated(&hook_local, &remote, &meta, &gate))
            .expect("gated sync");
    } else {
        futures::executor::block_on(sync_merge(&hook_local, &remote, &meta)).expect("sync");
    }

    let local_after = futures::executor::block_on(local.get_current_user())
        .expect("local read")
        .expect("local user");
    let pushed = remote
        .pushed
        .lock()
        .unwrap()
        .last()
        .cloned()
        .expect("the full path pushes");
    (local_after, pushed)
}

#[test]
fn user_save_inside_full_sync_window_stays_in_the_local_store() {
    // Act
    let (local_after, _) = run_sync_with_in_window_save(false);

    // Assert
    assert_eq!(
        card_count(&local_after),
        3,
        "a save that landed inside the sync window must not be overwritten locally"
    );
}

#[test]
fn user_save_inside_full_sync_window_is_pushed_by_the_sync() {
    // Act
    let (_, pushed) = run_sync_with_in_window_save(false);

    // Assert
    assert_eq!(
        card_count(&pushed),
        3,
        "the sync's own push must carry the in-window save"
    );
}

#[test]
fn user_save_inside_gated_sync_window_stays_in_the_local_store() {
    // Act
    let (local_after, pushed) = run_sync_with_in_window_save(true);

    // Assert
    assert_eq!(
        card_count(&local_after),
        3,
        "gated path keeps the local save"
    );
    assert_eq!(card_count(&pushed), 3, "gated path pushes the local save");
}
