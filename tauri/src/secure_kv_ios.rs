//! iOS secure backend: Keychain generic-password items via hand-declared
//! Security/CoreFoundation FFI (no new dependency — `security-framework`
//! is outside the Design Spec allow-list, and the repo already hand-rolls
//! objc2 bridges: `share_intake`, `store_review`).
//!
//! Items use `kSecAttrAccessibleWhenUnlockedThisDeviceOnly`: readable only
//! while the device is unlocked and never migrated to another device via
//! backup/restore. Service is a fixed bundle-scoped name; the account is
//! the KV key. There is no AEAD layer here, so every non-success status
//! except "item not found" maps to `AuthStoreError::Backend` (device
//! locked / interaction not allowed is an operational error, not record
//! corruption).
//!
//! Compile evidence on non-Apple hosts is impossible (`cfg(ios)`); the CI
//! `ios-check` job (check+clippy for `aarch64-apple-ios`) is the gate.

use std::ffi::{CString, c_char, c_void};
use std::path::Path;
use std::sync::OnceLock;

use crate::auth_store::{AuthKvStore, AuthStoreError};

const SERVICE: &str = "net.uwuwu.origa.auth";

const ERR_SEC_SUCCESS: i32 = 0;
const ERR_SEC_ITEM_NOT_FOUND: i32 = -25300;
const ERR_SEC_DUPLICATE_ITEM: i32 = -25299;

type CfRef = *const c_void;
type CfDict = *mut c_void;

#[allow(non_camel_case_types)]
type os_status = i32;

#[link(name = "Security", kind = "framework")]
unsafe extern "C" {
    fn SecItemAdd(attributes: CfRef, result: *mut CfRef) -> os_status;
    fn SecItemCopyMatching(query: CfRef, result: *mut CfRef) -> os_status;
    fn SecItemUpdate(query: CfRef, attributes_to_update: CfRef) -> os_status;
    fn SecItemDelete(query: CfRef) -> os_status;
}

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFStringCreateWithCString(alloc: CfRef, c_str: *const c_char, encoding: u32) -> CfRef;
    fn CFDataCreate(alloc: CfRef, bytes: *const u8, length: usize) -> CfRef;
    fn CFDataGetLength(data: CfRef) -> usize;
    fn CFDataGetBytePtr(data: CfRef) -> *const u8;
    fn CFDictionaryCreateMutable(
        alloc: CfRef,
        capacity: isize,
        key_callbacks: CfRef,
        value_callbacks: CfRef,
    ) -> CfDict;
    fn CFDictionarySetValue(dict: CfDict, key: CfRef, value: CfRef);
    fn CFRelease(cf: CfRef);

    static kSecClass: CfRef;
    static kSecClassGenericPassword: CfRef;
    static kSecAttrService: CfRef;
    static kSecAttrAccount: CfRef;
    static kSecAttrAccessible: CfRef;
    static kSecAttrAccessibleWhenUnlockedThisDeviceOnly: CfRef;
    static kSecValueData: CfRef;
    static kSecReturnData: CfRef;
    static kCFBooleanTrue: CfRef;
    // Callback structs are passed by address only; their declared size is
    // never read through Rust.
    static kCFTypeDictionaryKeyCallBacks: [usize; 4];
    static kCFTypeDictionaryValueCallBacks: [usize; 4];
}

/// kCFStringEncodingUTF8.
const K_CF_STRING_ENCODING_UTF8: u32 = 0x0800_0100;

/// RAII release for a Create-rule CF object.
struct CfGuard(CfRef);

impl Drop for CfGuard {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { CFRelease(self.0) };
        }
    }
}

fn cf_string(value: &str) -> Result<CfGuard, AuthStoreError> {
    let c_str = CString::new(value)
        .map_err(|_| AuthStoreError::Backend("keychain key contains NUL".to_string()))?;
    let created = unsafe {
        CFStringCreateWithCString(std::ptr::null(), c_str.as_ptr(), K_CF_STRING_ENCODING_UTF8)
    };
    if created.is_null() {
        return Err(AuthStoreError::Backend("CFStringCreate failed".to_string()));
    }
    Ok(CfGuard(created))
}

fn cf_data(bytes: &[u8]) -> Result<CfGuard, AuthStoreError> {
    let created = unsafe { CFDataCreate(std::ptr::null(), bytes.as_ptr(), bytes.len()) };
    if created.is_null() {
        return Err(AuthStoreError::Backend("CFDataCreate failed".to_string()));
    }
    Ok(CfGuard(created))
}

/// Builds a mutable dictionary from `(key, value)` CF pairs. The caller
/// owns the returned dictionary; the pair guards only need to outlive the
/// set (the dictionary retains its keys and values).
fn cf_dict(pairs: &[(CfRef, CfRef)]) -> Result<CfDict, AuthStoreError> {
    let dict = unsafe {
        CFDictionaryCreateMutable(
            std::ptr::null(),
            0,
            std::ptr::addr_of!(kCFTypeDictionaryKeyCallBacks) as CfRef,
            std::ptr::addr_of!(kCFTypeDictionaryValueCallBacks) as CfRef,
        )
    };
    if dict.is_null() {
        return Err(AuthStoreError::Backend(
            "CFDictionaryCreateMutable failed".to_string(),
        ));
    }
    for &(key, value) in pairs {
        unsafe { CFDictionarySetValue(dict, key, value) };
    }
    Ok(dict)
}

fn backend_err(op: &str, status: os_status) -> AuthStoreError {
    AuthStoreError::Backend(format!("keychain {op} failed with OSStatus {status}"))
}

struct QueryParts {
    _class_key: CfRef,
    _service_key: CfRef,
    _account_key: CfRef,
    _service: CfGuard,
    _account: CfGuard,
}

impl QueryParts {
    fn new(account: &str) -> Result<Self, AuthStoreError> {
        Ok(Self {
            _class_key: unsafe { kSecClass },
            _service_key: unsafe { kSecAttrService },
            _account_key: unsafe { kSecAttrAccount },
            _service: cf_string(SERVICE)?,
            _account: cf_string(account)?,
        })
    }

    fn base_pairs(&self) -> [(CfRef, CfRef); 3] {
        [
            (unsafe { kSecClass }, unsafe { kSecClassGenericPassword }),
            (unsafe { kSecAttrService }, self._service.0),
            (unsafe { kSecAttrAccount }, self._account.0),
        ]
    }
}

pub struct IosSecureKv;

impl AuthKvStore for IosSecureKv {
    fn get(&self, key: &str) -> Result<Option<String>, AuthStoreError> {
        let parts = QueryParts::new(key)?;
        let return_pair = (unsafe { kSecReturnData }, unsafe { kCFBooleanTrue });
        let mut pairs = parts.base_pairs().to_vec();
        pairs.push(return_pair);
        let dict = cf_dict(&pairs)?;
        let query = CfGuard(dict as CfRef);

        let mut result: CfRef = std::ptr::null();
        let status = unsafe { SecItemCopyMatching(query.0, &mut result) };
        if status == ERR_SEC_ITEM_NOT_FOUND {
            return Ok(None);
        }
        if status != ERR_SEC_SUCCESS {
            return Err(backend_err("get", status));
        }
        if result.is_null() {
            return Err(AuthStoreError::Backend(
                "keychain get returned no data".to_string(),
            ));
        }
        let data = CfGuard(result);
        let len = unsafe { CFDataGetLength(data.0) };
        let ptr = unsafe { CFDataGetBytePtr(data.0) };
        if ptr.is_null() && len > 0 {
            return Err(AuthStoreError::Backend(
                "keychain data pointer is null".to_string(),
            ));
        }
        let bytes = if len == 0 {
            &[][..]
        } else {
            unsafe { std::slice::from_raw_parts(ptr, len) }
        };
        let text = String::from_utf8(bytes.to_vec())
            .map_err(|e| AuthStoreError::Decrypt(format!("keychain value is not UTF-8: {e}")))?;
        Ok(Some(text))
    }

    fn set(&self, key: &str, value: &str) -> Result<(), AuthStoreError> {
        let parts = QueryParts::new(key)?;
        let data = cf_data(value.as_bytes())?;
        let accessible = unsafe { kSecAttrAccessibleWhenUnlockedThisDeviceOnly };

        // Update first (preserves the item), add only when missing.
        let query = CfGuard(cf_dict(&parts.base_pairs())? as CfRef);
        let update_pairs = [
            (unsafe { kSecValueData }, data.0),
            (unsafe { kSecAttrAccessible }, accessible),
        ];
        let update = CfGuard(cf_dict(&update_pairs)? as CfRef);
        let status = unsafe { SecItemUpdate(query.0, update.0) };
        match status {
            ERR_SEC_SUCCESS => return Ok(()),
            ERR_SEC_ITEM_NOT_FOUND => {},
            other => return Err(backend_err("update", other)),
        }

        let mut add_pairs = parts.base_pairs().to_vec();
        add_pairs.push((unsafe { kSecValueData }, data.0));
        add_pairs.push((unsafe { kSecAttrAccessible }, accessible));
        let add = CfGuard(cf_dict(&add_pairs)? as CfRef);
        let status = unsafe { SecItemAdd(add.0, std::ptr::null_mut()) };
        match status {
            ERR_SEC_SUCCESS => Ok(()),
            ERR_SEC_DUPLICATE_ITEM => {
                let status = unsafe { SecItemUpdate(query.0, update.0) };
                if status == ERR_SEC_SUCCESS {
                    Ok(())
                } else {
                    Err(backend_err("update-after-duplicate", status))
                }
            },
            other => Err(backend_err("add", other)),
        }
    }

    fn delete(&self, key: &str) -> Result<(), AuthStoreError> {
        let parts = QueryParts::new(key)?;
        let query = CfGuard(cf_dict(&parts.base_pairs())? as CfRef);
        let status = unsafe { SecItemDelete(query.0) };
        match status {
            ERR_SEC_SUCCESS | ERR_SEC_ITEM_NOT_FOUND => Ok(()),
            other => Err(backend_err("delete", other)),
        }
    }
}

static BACKUP_EXCLUDED: OnceLock<()> = OnceLock::new();

/// Marks the legacy plaintext `auth.json` as excluded from iOS backup
/// before the first legacy read of this process (plan COMMON-2: the
/// migration window). Runs once per process; a failure is logged by the
/// caller-visible return and never fatal — the composition continues,
/// and the file is deleted outright once migration completes.
pub fn exclude_legacy_from_backup_once(legacy_path: &Path) {
    BACKUP_EXCLUDED.get_or_init(|| {
        if !exclude_from_backup(legacy_path) {
            tracing::warn!(
                "[auth-store] could not exclude legacy auth.json from iOS backup: {}",
                legacy_path.display()
            );
        }
    });
}

fn exclude_from_backup(path: &Path) -> bool {
    use objc2::runtime::{AnyClass, AnyObject};

    let path_string = objc2_foundation::NSString::from_str(&path.to_string_lossy());
    unsafe {
        let Some(url_class) = AnyClass::get(c"NSURL") else {
            return false;
        };
        let url: *mut AnyObject = objc2::msg_send![url_class, fileURLWithPath: &*path_string];
        if url.is_null() {
            return false;
        }
        let Some(number_class) = AnyClass::get(c"NSNumber") else {
            return false;
        };
        let yes: *mut AnyObject = objc2::msg_send![number_class, numberWithBool: true];
        if yes.is_null() {
            return false;
        }
        let mut error: *mut AnyObject = std::ptr::null_mut();
        let ok: bool = objc2::msg_send![
            url,
            setResourceValue: yes,
            forKey: objc2_foundation::NSURLIsExcludedFromBackupKey,
            error: &mut error
        ];
        ok
    }
}
