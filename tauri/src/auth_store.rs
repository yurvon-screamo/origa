//! Tauri IPC commands for persistent auth KV storage (uwuwu#1903).
//!
//! The frontend (WASM) calls these commands through `invoke` to persist
//! the TrailBase session and the PKCE verifier. Before this change every
//! platform used `tauri-plugin-store` plaintext `auth.json` — on Android
//! that file sits in the package root and was included in Auto Backup.
//!
//! Now: desktop keeps the plugin store unchanged; on Android/iOS the
//! secure backend is primary (AndroidKeyStore / Keychain,
//! `secure_kv_android` / `secure_kv_ios`) and the plugin store is a
//! read-once legacy fallback behind `SecurePrimary`, which migrates the
//! value into the secure store, verifies it, and only then deletes the
//! legacy copy. A tombstone key in the secure store prevents a deleted
//! session (logout) from resurrecting out of a legacy copy whose cleanup
//! failed. Secure-read errors are fail-closed: on mobile the legacy
//! plaintext is never consulted after a secure `Backend`/`Decrypt`
//! error (the single exception is a failed migration *write*, which
//! returns the legacy value for this launch only — see the outcome
//! table on `SecurePrimary::get`).
//!
//! Every legacy write still calls `Store::save()` explicitly (fsync),
//! because the plugin's `auto_save` debounce is insufficient when the OS
//! can kill the process at any moment (ADR-010).

#[cfg(any(target_os = "android", target_os = "ios"))]
use std::sync::OnceLock;

use tauri::AppHandle;
#[cfg(target_os = "ios")]
use tauri::Manager;
use tauri_plugin_store::{JsonValue, StoreExt};

const STORE_FILE: &str = "auth.json";

/// Keys persisted through this IPC today (frontend `session.rs`). The
/// startup hygiene pass and the iOS legacy-file cleanup iterate exactly
/// this list — a new frontend key must be added here.
#[cfg(any(target_os = "android", target_os = "ios"))]
const KNOWN_KEYS: [&str; 2] = ["trailbase_session", "pkce_verifier"];

#[cfg(any(target_os = "android", target_os = "ios", test))]
fn tombstone_key(key: &str) -> String {
    format!("__tombstone__:{key}")
}

#[derive(Debug)]
pub enum AuthStoreError {
    Backend(String),
    #[cfg(any(target_os = "android", target_os = "ios", test))]
    Decrypt(String),
}

impl std::fmt::Display for AuthStoreError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Backend(msg) => write!(f, "auth backend: {msg}"),
            #[cfg(any(target_os = "android", target_os = "ios", test))]
            Self::Decrypt(msg) => write!(f, "auth decrypt: {msg}"),
        }
    }
}

impl std::error::Error for AuthStoreError {}

pub trait AuthKvStore: Send + Sync {
    fn get(&self, key: &str) -> Result<Option<String>, AuthStoreError>;
    fn set(&self, key: &str, value: &str) -> Result<(), AuthStoreError>;
    fn delete(&self, key: &str) -> Result<(), AuthStoreError>;
}

/// Extracts the inner `String` from a `JsonValue` (see git history: using
/// `to_string()` here double-encodes the value).
fn extract_string(value: JsonValue) -> Option<String> {
    value.as_str().map(|s| s.to_string())
}

fn read_value(app: &AppHandle, key: &str) -> Result<Option<String>, String> {
    let store = app.store(STORE_FILE).map_err(|e| e.to_string())?;
    Ok(store.get(key).and_then(extract_string))
}

fn write_value(app: &AppHandle, key: &str, value: &str) -> Result<(), String> {
    let store = app.store(STORE_FILE).map_err(|e| e.to_string())?;
    store.set(key, value.to_string());
    store.save().map_err(|e| e.to_string())?;
    Ok(())
}

fn delete_value(app: &AppHandle, key: &str) -> Result<(), String> {
    let store = app.store(STORE_FILE).map_err(|e| e.to_string())?;
    store.delete(key);
    store.save().map_err(|e| e.to_string())?;
    Ok(())
}

/// Desktop backend and mobile legacy fallback: the plugin store, verbatim.
struct LegacyStore {
    app: AppHandle,
}

impl AuthKvStore for LegacyStore {
    fn get(&self, key: &str) -> Result<Option<String>, AuthStoreError> {
        read_value(&self.app, key).map_err(AuthStoreError::Backend)
    }

    fn set(&self, key: &str, value: &str) -> Result<(), AuthStoreError> {
        write_value(&self.app, key, value).map_err(AuthStoreError::Backend)
    }

    fn delete(&self, key: &str) -> Result<(), AuthStoreError> {
        delete_value(&self.app, key).map_err(AuthStoreError::Backend)
    }
}

/// Mobile composition: secure primary + legacy fallback with lazy
/// migration. Outcome table (plan COMMON-1):
/// - get hit -> value, legacy untouched.
/// - get miss + tombstone -> None, best-effort legacy cleanup.
/// - get miss + legacy value -> migrate (set + verify), delete legacy on
///   success; on secure write/verify failure return the legacy value for
///   this launch only and keep the legacy copy for the next retry.
/// - get secure Backend error -> Err, legacy NOT consulted (fail-closed).
/// - get secure Decrypt error -> record wiped, tombstone written, Err,
///   legacy never consulted.
/// - set -> secure set + verify; legacy delete is best-effort (secure is
///   authoritative on hit) but its failure is logged loudly.
/// - delete -> secure delete, tombstone written (failure = Err, logout
///   not confirmed), then best-effort legacy delete.
#[cfg(any(target_os = "android", target_os = "ios", test))]
struct SecurePrimary {
    secure: Box<dyn AuthKvStore>,
    legacy: Box<dyn AuthKvStore>,
}

#[cfg(any(target_os = "android", target_os = "ios", test))]
impl SecurePrimary {
    fn wipe_decrypted_record(&self, key: &str) {
        if let Err(e) = self.secure.delete(key) {
            tracing::error!("[auth-store] wipe of undecryptable '{key}' failed: {e}");
        }
        if let Err(e) = self.secure.set(&tombstone_key(key), "1") {
            tracing::error!("[auth-store] tombstone for '{key}' failed: {e}");
        }
    }

    fn get_miss(&self, key: &str) -> Result<Option<String>, AuthStoreError> {
        match self.secure.get(&tombstone_key(key)) {
            Err(AuthStoreError::Decrypt(msg)) => {
                // An undecryptable tombstone must NOT be deleted: a
                // following secure miss would find no tombstone and
                // resurrect the legacy session this tombstone exists
                // to suppress (logout with a failed legacy cleanup).
                // Rewrite a valid tombstone instead; this call still
                // fails closed, and the next get reads the rewritten
                // tombstone as Ok(None) + legacy cleanup. A successful
                // login set clears the tombstone either way.
                if let Err(e) = self.secure.set(&tombstone_key(key), "1") {
                    tracing::error!(
                        "[auth-store] tombstone rewrite for '{key}' failed: {e}; \
                         leaving the undecryptable record in place (fail-closed)"
                    );
                }
                Err(AuthStoreError::Decrypt(msg))
            },
            Err(e) => Err(e),
            Ok(Some(_)) => {
                if let Err(e) = self.legacy.delete(key) {
                    tracing::error!(
                        "[auth-store] legacy cleanup for tombstoned '{key}' failed: {e}"
                    );
                }
                Ok(None)
            },
            Ok(None) => self.migrate_from_legacy(key),
        }
    }

    fn migrate_from_legacy(&self, key: &str) -> Result<Option<String>, AuthStoreError> {
        let Some(value) = self.legacy.get(key)? else {
            return Ok(None);
        };
        let migrated = self
            .secure
            .set(key, &value)
            .and_then(|()| match self.secure.get(key) {
                Ok(Some(got)) if got == value => Ok(()),
                Ok(_) => Err(AuthStoreError::Backend(format!(
                    "secure verify mismatch for '{key}'"
                ))),
                Err(e) => Err(e),
            });
        match migrated {
            Ok(()) => {
                if let Err(e) = self.legacy.delete(key) {
                    tracing::error!(
                        "[auth-store] legacy delete after migration of '{key}' failed: {e}"
                    );
                }
                Ok(Some(value))
            },
            Err(e) => {
                tracing::warn!(
                    "[auth-store] migration of '{key}' failed ({e}); \
                     serving legacy value this launch only"
                );
                Ok(Some(value))
            },
        }
    }
}

#[cfg(any(target_os = "android", target_os = "ios", test))]
impl AuthKvStore for SecurePrimary {
    fn get(&self, key: &str) -> Result<Option<String>, AuthStoreError> {
        match self.secure.get(key) {
            Ok(Some(value)) => Ok(Some(value)),
            Ok(None) => self.get_miss(key),
            Err(AuthStoreError::Decrypt(msg)) => {
                self.wipe_decrypted_record(key);
                Err(AuthStoreError::Decrypt(msg))
            },
            Err(e) => Err(e),
        }
    }

    fn set(&self, key: &str, value: &str) -> Result<(), AuthStoreError> {
        self.secure.set(key, value)?;
        match self.secure.get(key) {
            Ok(Some(got)) if got == value => {},
            Ok(_) => {
                return Err(AuthStoreError::Backend(format!(
                    "secure verify mismatch for '{key}'"
                )));
            },
            Err(e) => return Err(e),
        }
        if let Err(e) = self.secure.delete(&tombstone_key(key)) {
            tracing::warn!("[auth-store] clearing tombstone for '{key}' failed: {e}");
        }
        if let Err(e) = self.legacy.delete(key) {
            tracing::error!("[auth-store] legacy delete after set of '{key}' failed: {e}");
        }
        Ok(())
    }

    fn delete(&self, key: &str) -> Result<(), AuthStoreError> {
        self.secure.delete(key)?;
        self.secure
            .set(&tombstone_key(key), "1")
            .map_err(|e| AuthStoreError::Backend(format!("tombstone write failed: {e}")))?;
        if let Err(e) = self.legacy.delete(key) {
            tracing::error!("[auth-store] legacy delete for '{key}' failed: {e}");
        }
        Ok(())
    }
}

/// One-time-per-process hygiene on mobile: for every known key that is
/// already authoritative in the secure store (hit or tombstone), delete
/// the legacy copy. On iOS additionally delete the legacy file outright
/// once no known key remains in it (the file was already excluded from
/// backup before the first legacy read).
#[cfg(any(target_os = "android", target_os = "ios"))]
fn startup_hygiene(app: &AppHandle, store: &SecurePrimary) {
    #[cfg(not(target_os = "ios"))]
    let _ = app;
    static DONE: OnceLock<()> = OnceLock::new();
    DONE.get_or_init(|| {
        for key in KNOWN_KEYS {
            delete_legacy_if_authoritative(store, key);
        }
        #[cfg(target_os = "ios")]
        remove_legacy_file_if_empty(app, store);
    });
}

#[cfg(any(target_os = "android", target_os = "ios"))]
fn delete_legacy_if_authoritative(store: &SecurePrimary, key: &str) {
    let authoritative = matches!(store.secure.get(key), Ok(Some(_)))
        || matches!(store.secure.get(&tombstone_key(key)), Ok(Some(_)));
    if authoritative && let Err(e) = store.legacy.delete(key) {
        tracing::warn!("[auth-store] hygiene legacy delete '{key}': {e}");
    }
}

#[cfg(target_os = "ios")]
fn remove_legacy_file_if_empty(app: &AppHandle, store: &SecurePrimary) {
    let Ok(data_dir) = app.path().app_data_dir() else {
        return;
    };
    let legacy_path = data_dir.join(STORE_FILE);
    let all_gone = KNOWN_KEYS
        .iter()
        .all(|key| matches!(store.legacy.get(key), Ok(None)));
    if all_gone
        && legacy_path.exists()
        && let Err(e) = std::fs::remove_file(&legacy_path)
    {
        tracing::warn!("[auth-store] removing migrated legacy file failed: {e}");
    }
}

#[cfg(target_os = "android")]
fn mobile_store(app: &AppHandle) -> Box<dyn AuthKvStore> {
    let store = SecurePrimary {
        secure: Box::new(crate::secure_kv_android::AndroidSecureKv),
        legacy: Box::new(LegacyStore { app: app.clone() }),
    };
    startup_hygiene(app, &store);
    Box::new(store)
}

#[cfg(target_os = "ios")]
fn mobile_store(app: &AppHandle) -> Box<dyn AuthKvStore> {
    if let Ok(data_dir) = app.path().app_data_dir() {
        crate::secure_kv_ios::exclude_legacy_from_backup_once(&data_dir.join(STORE_FILE));
    }
    let store = SecurePrimary {
        secure: Box::new(crate::secure_kv_ios::IosSecureKv),
        legacy: Box::new(LegacyStore { app: app.clone() }),
    };
    startup_hygiene(app, &store);
    Box::new(store)
}

fn build_store(app: &AppHandle) -> Box<dyn AuthKvStore> {
    #[cfg(any(target_os = "android", target_os = "ios"))]
    {
        mobile_store(app)
    }
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    {
        let _ = app;
        Box::new(LegacyStore { app: app.clone() })
    }
}

/// Reads a string value for `key` from the persistent store.
///
/// Returns `None` if the key does not exist.
#[tauri::command]
pub fn auth_store_get(app: AppHandle, key: String) -> Result<Option<String>, String> {
    build_store(&app).get(&key).map_err(|e| e.to_string())
}

/// Writes `value` for `key`, durable before returning: desktop fsyncs
/// via the plugin store save; Android fsyncs the ciphertext file before
/// the atomic rename (SecureAuthKv.set); iOS relies on the Keychain.
#[tauri::command]
pub fn auth_store_set(app: AppHandle, key: String, value: String) -> Result<(), String> {
    build_store(&app)
        .set(&key, &value)
        .map_err(|e| e.to_string())
}

/// Deletes `key` from the store and fsyncs to disk before returning.
#[tauri::command]
pub fn auth_store_delete(app: AppHandle, key: String) -> Result<(), String> {
    build_store(&app).delete(&key).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{HashMap, HashSet};
    use std::sync::Mutex;

    #[test]
    fn extract_string_from_json_string_value() {
        let value = JsonValue::String("hello_world".to_string());
        assert_eq!(extract_string(value), Some("hello_world".to_string()));
    }

    #[test]
    fn extract_string_from_json_object_value() {
        let json = r#"{"auth_token":"xyz","refresh_token":"abc"}"#;
        let value = JsonValue::String(json.to_string());
        let extracted = extract_string(value);
        assert_eq!(extracted.as_deref(), Some(json));

        let parsed: serde_json::Value =
            serde_json::from_str(&extracted.unwrap()).expect("must parse as JSON object");
        assert_eq!(parsed["auth_token"], "xyz");
    }

    #[test]
    fn extract_string_returns_none_for_non_string_value() {
        let value = JsonValue::Bool(true);
        assert_eq!(extract_string(value), None);
    }

    #[test]
    fn extract_string_does_not_double_encode() {
        let json = r#"{"key":"value"}"#;
        let value = JsonValue::String(json.to_string());

        let extracted = extract_string(value).unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&extracted).unwrap();
        assert!(parsed.is_object(), "extracted string must be a JSON object");

        let double_encoded = JsonValue::String(json.to_string()).to_string();
        let parsed_wrong: serde_json::Value = serde_json::from_str(&double_encoded).unwrap();
        assert!(
            parsed_wrong.is_string(),
            "to_string() produces a JSON string, not object"
        );
    }

    #[derive(Default)]
    struct FakeState {
        data: HashMap<String, String>,
        fail_get_backend: bool,
        fail_get_backend_keys: HashSet<String>,
        fail_get_decrypt: bool,
        fail_decrypt_keys: HashSet<String>,
        fail_set_keys: HashSet<String>,
        fail_delete: bool,
        fail_delete_keys: HashSet<String>,
        corrupt_on_set: bool,
        get_calls: usize,
    }

    #[derive(Clone)]
    struct Fake {
        state: std::sync::Arc<Mutex<FakeState>>,
    }

    impl Fake {
        fn new(data: &[(&str, &str)]) -> Self {
            Self {
                state: std::sync::Arc::new(Mutex::new(FakeState {
                    data: data
                        .iter()
                        .map(|(k, v)| (k.to_string(), v.to_string()))
                        .collect(),
                    ..FakeState::default()
                })),
            }
        }

        fn stored(&self, key: &str) -> Option<String> {
            self.state.lock().expect("fake lock").data.get(key).cloned()
        }

        fn get_calls(&self) -> usize {
            self.state.lock().expect("fake lock").get_calls
        }

        fn with<F>(initial: &[(&str, &str)], configure: F) -> Self
        where
            F: FnOnce(&mut FakeState),
        {
            let fake = Self::new(initial);
            configure(&mut fake.state.lock().expect("fake lock"));
            fake
        }
    }

    impl AuthKvStore for Fake {
        fn get(&self, key: &str) -> Result<Option<String>, AuthStoreError> {
            let mut state = self.state.lock().expect("fake lock");
            state.get_calls += 1;
            if state.fail_get_decrypt || state.fail_decrypt_keys.contains(key) {
                return Err(AuthStoreError::Decrypt("bad tag".to_string()));
            }
            if state.fail_get_backend || state.fail_get_backend_keys.contains(key) {
                return Err(AuthStoreError::Backend("backend down".to_string()));
            }
            Ok(state.data.get(key).cloned())
        }

        fn set(&self, key: &str, value: &str) -> Result<(), AuthStoreError> {
            let mut state = self.state.lock().expect("fake lock");
            if state.fail_set_keys.contains(key) {
                return Err(AuthStoreError::Backend("set failed".to_string()));
            }
            let stored = if state.corrupt_on_set {
                "corrupted".to_string()
            } else {
                value.to_string()
            };
            state.data.insert(key.to_string(), stored);
            Ok(())
        }

        fn delete(&self, key: &str) -> Result<(), AuthStoreError> {
            let mut state = self.state.lock().expect("fake lock");
            if state.fail_delete || state.fail_delete_keys.contains(key) {
                return Err(AuthStoreError::Backend("delete failed".to_string()));
            }
            state.data.remove(key);
            Ok(())
        }
    }

    fn primary(secure: Fake, legacy: Fake) -> SecurePrimary {
        SecurePrimary {
            secure: Box::new(secure),
            legacy: Box::new(legacy),
        }
    }

    const K: &str = "trailbase_session";

    #[test]
    fn secure_hit_ignores_legacy() {
        let store = primary(
            Fake::new(&[(K, "secure-value")]),
            Fake::new(&[(K, "legacy-value")]),
        );
        assert_eq!(store.get(K).unwrap().as_deref(), Some("secure-value"));
    }

    #[test]
    fn successful_migration_deletes_legacy_after_verify() {
        let secure = Fake::new(&[]);
        let legacy = Fake::new(&[(K, "legacy-value")]);
        let store = primary(secure.clone(), legacy.clone());
        let value = store.get(K).unwrap();
        assert_eq!(value.as_deref(), Some("legacy-value"));
        assert_eq!(secure.stored(K).as_deref(), Some("legacy-value"));
        assert_eq!(
            legacy.stored(K),
            None,
            "legacy copy deleted after verified migration"
        );
    }

    #[test]
    fn backend_error_never_reads_legacy() {
        let legacy = Fake::new(&[(K, "legacy-value")]);
        let store = SecurePrimary {
            secure: Box::new(Fake::with(&[], |s| s.fail_get_backend = true)),
            legacy: Box::new(legacy.clone()),
        };
        let err = store.get(K).expect_err("backend error must propagate");
        assert!(matches!(err, AuthStoreError::Backend(_)));
        assert_eq!(
            legacy.get_calls(),
            0,
            "legacy must not be consulted after secure Backend error"
        );
    }

    #[test]
    fn decrypt_error_wipes_record_tombstones_and_ignores_legacy() {
        let secure = Fake::with(&[(K, "unreadable")], |s| s.fail_get_decrypt = true);
        let legacy = Fake::new(&[(K, "legacy-value")]);
        let store = primary(secure.clone(), legacy.clone());
        let err = store.get(K).expect_err("decrypt error must propagate");
        assert!(matches!(err, AuthStoreError::Decrypt(_)));
        assert_eq!(secure.stored(K), None, "undecryptable record wiped");
        assert_eq!(secure.stored(&tombstone_key(K)).as_deref(), Some("1"));
        assert_eq!(
            legacy.get_calls(),
            0,
            "legacy never consulted on Decrypt error"
        );
        assert_eq!(
            legacy.stored(K).as_deref(),
            Some("legacy-value"),
            "legacy copy untouched by wipe"
        );
    }

    #[test]
    fn tombstone_decrypt_failure_never_resurrects_legacy() {
        // Logout left a tombstone + a stale legacy copy; later the
        // tombstone ciphertext itself became undecryptable. The
        // tombstone record must survive (rewritten valid), the get
        // must fail closed, and legacy must never be served — not on
        // this call and not on the next one.
        // Main key record is gone (secure miss), tombstone undecryptable.
        let secure = Fake::with(&[(tombstone_key(K).as_str(), "1")], |s| {
            s.fail_decrypt_keys.insert(tombstone_key(K));
        });
        let legacy = Fake::new(&[(K, "legacy-value")]);
        let store = primary(secure.clone(), legacy.clone());
        let err = store
            .get(K)
            .expect_err("undecryptable tombstone must fail closed");
        assert!(matches!(err, AuthStoreError::Decrypt(_)));
        assert_eq!(
            secure.stored(&tombstone_key(K)).as_deref(),
            Some("1"),
            "tombstone record must not be deleted on its own Decrypt error"
        );
        assert_eq!(
            legacy.get_calls(),
            0,
            "legacy never consulted when the tombstone cannot be read"
        );
        // Next get: tombstone was rewritten valid by the Fake set, but
        // decryption still fails for the key — still fail-closed, the
        // legacy session does not resurrect.
        let err = store.get(K).expect_err("second get must also fail closed");
        assert!(matches!(err, AuthStoreError::Decrypt(_)));
        assert_eq!(legacy.stored(K).as_deref(), Some("legacy-value"));
    }

    #[test]
    fn migrate_write_failure_serves_legacy_this_launch_and_keeps_copy() {
        let secure = Fake::with(&[], |s| {
            s.fail_set_keys.insert(K.to_string());
        });
        let legacy = Fake::new(&[(K, "legacy-value")]);
        let store = primary(secure.clone(), legacy.clone());
        assert_eq!(store.get(K).unwrap().as_deref(), Some("legacy-value"));
        assert_eq!(secure.stored(K), None);
        assert_eq!(
            legacy.stored(K).as_deref(),
            Some("legacy-value"),
            "retry next launch"
        );
    }

    #[test]
    fn migrate_verify_mismatch_serves_legacy_this_launch() {
        let secure = Fake::with(&[], |s| s.corrupt_on_set = true);
        let store = primary(secure, Fake::new(&[(K, "legacy-value")]));
        assert_eq!(store.get(K).unwrap().as_deref(), Some("legacy-value"));
    }

    #[test]
    fn delete_with_failing_legacy_cleanup_does_not_resurrect_session() {
        let secure = Fake::new(&[(K, "secure-value")]);
        let legacy = Fake::with(&[(K, "legacy-value")], |s| s.fail_delete = true);
        let store = primary(secure, legacy);
        store
            .delete(K)
            .expect("tombstone makes delete succeed despite legacy failure");
        // Second get: secure miss + tombstone -> None, legacy still holds
        // the stale value but is never served again.
        assert_eq!(store.get(K).unwrap(), None);
    }

    #[test]
    fn delete_tombstone_failure_is_error() {
        let secure = Fake::with(&[(K, "secure-value")], |s| {
            s.fail_set_keys.insert(tombstone_key(K));
        });
        let store = primary(secure, Fake::new(&[]));
        let err = store
            .delete(K)
            .expect_err("logout must not confirm without tombstone");
        assert!(matches!(err, AuthStoreError::Backend(_)));
    }

    #[test]
    fn set_with_failing_legacy_delete_still_ok_and_secure_authoritative() {
        let secure = Fake::new(&[]);
        let legacy = Fake::with(&[(K, "old")], |s| s.fail_delete = true);
        let store = primary(secure, legacy);
        store
            .set(K, "new")
            .expect("secure authoritative despite legacy cleanup failure");
        assert_eq!(store.get(K).unwrap().as_deref(), Some("new"));
    }

    #[test]
    fn set_secure_failure_propagates_and_legacy_untouched() {
        let secure = Fake::with(&[], |s| {
            s.fail_set_keys.insert(K.to_string());
        });
        let store = primary(secure, Fake::new(&[(K, "old")]));
        assert!(store.set(K, "new").is_err());
    }

    #[test]
    fn tombstone_hit_returns_none_and_cleans_legacy() {
        // Deleted session (logout) with a stale legacy copy: the get must
        // serve None (never the legacy value) and remove the legacy key.
        let secure = Fake::new(&[(tombstone_key(K).as_str(), "1")]);
        let legacy = Fake::new(&[(K, "legacy-value")]);
        let store = primary(secure, legacy.clone());
        assert_eq!(store.get(K).unwrap(), None);
        assert_eq!(
            legacy.stored(K),
            None,
            "tombstoned get cleans the legacy key up"
        );
    }

    #[test]
    fn backend_error_on_tombstone_read_never_reads_legacy() {
        // Secure main key misses cleanly, but reading the tombstone itself
        // fails with Backend: fail-closed Err, legacy never consulted
        // (a miss here must not fall through to migration).
        let secure = Fake::with(&[], |s| {
            s.fail_get_backend_keys.insert(tombstone_key(K));
        });
        let legacy = Fake::new(&[(K, "legacy-value")]);
        let store = primary(secure, legacy.clone());
        let err = store
            .get(K)
            .expect_err("backend error on tombstone read must propagate");
        assert!(matches!(err, AuthStoreError::Backend(_)));
        assert_eq!(
            legacy.get_calls(),
            0,
            "legacy must not be consulted after a tombstone Backend error"
        );
    }

    #[test]
    fn set_clears_tombstone_and_serves_new_value() {
        // A fresh login after logout: set must clear the tombstone so the
        // new session is served, and drop the stale legacy copy.
        let secure = Fake::new(&[(tombstone_key(K).as_str(), "1")]);
        let legacy = Fake::new(&[(K, "stale")]);
        let store = primary(secure.clone(), legacy.clone());
        store.set(K, "new-session").expect("login set succeeds");
        assert_eq!(secure.stored(&tombstone_key(K)), None, "tombstone cleared");
        assert_eq!(legacy.stored(K), None, "stale legacy copy dropped");
        assert_eq!(store.get(K).unwrap().as_deref(), Some("new-session"));
    }

    #[test]
    fn set_verify_mismatch_is_error_and_legacy_untouched() {
        // Secure write lands corrupted bytes: the verify read mismatches,
        // set must fail and the previous legacy session must survive.
        let secure = Fake::with(&[], |s| s.corrupt_on_set = true);
        let legacy = Fake::new(&[(K, "old")]);
        let store = primary(secure, legacy.clone());
        let err = store
            .set(K, "new")
            .expect_err("verify mismatch must fail the set");
        assert!(matches!(err, AuthStoreError::Backend(_)));
        assert_eq!(
            legacy.stored(K).as_deref(),
            Some("old"),
            "previous session survives a failed set"
        );
    }

    #[test]
    fn delete_secure_failure_propagates_and_legacy_untouched() {
        // Secure delete fails: logout is NOT confirmed (Err), the secure
        // record stays, and legacy is not touched either.
        let secure = Fake::with(&[(K, "secure-value")], |s| {
            s.fail_delete_keys.insert(K.to_string());
        });
        let legacy = Fake::new(&[(K, "legacy-value")]);
        let store = primary(secure.clone(), legacy.clone());
        let err = store
            .delete(K)
            .expect_err("secure delete failure must propagate");
        assert!(matches!(err, AuthStoreError::Backend(_)));
        assert_eq!(secure.stored(K).as_deref(), Some("secure-value"));
        assert_eq!(legacy.stored(K).as_deref(), Some("legacy-value"));
    }

    #[test]
    fn migrate_with_failing_legacy_delete_still_serves_secure_value() {
        // Migration verifies into secure, but the legacy delete fails:
        // the value is still served from legacy this launch, and the
        // next get hits secure (authoritative) despite the stale copy.
        let secure = Fake::new(&[]);
        let legacy = Fake::with(&[(K, "legacy-value")], |s| s.fail_delete = true);
        let store = primary(secure.clone(), legacy.clone());
        assert_eq!(store.get(K).unwrap().as_deref(), Some("legacy-value"));
        assert_eq!(secure.stored(K).as_deref(), Some("legacy-value"));
        assert_eq!(
            legacy.stored(K).as_deref(),
            Some("legacy-value"),
            "failed legacy delete leaves the stale copy behind"
        );
        // Second get must be a secure hit, not a re-migration: legacy
        // reads must not increase (test review round 4, Low).
        let legacy_reads_before = legacy.get_calls();
        assert_eq!(store.get(K).unwrap().as_deref(), Some("legacy-value"));
        assert_eq!(
            legacy.get_calls(),
            legacy_reads_before,
            "secure authoritative on second get — legacy not consulted again"
        );
    }
}
