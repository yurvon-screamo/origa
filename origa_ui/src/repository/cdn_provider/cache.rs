//! The Cache API store: blob-url cache, marker entries, text/bytes IO.

use super::CDN_CACHE_NAME;
use origa::domain::OrigaError;
use std::collections::HashMap;
use std::collections::VecDeque;
use std::sync::{Mutex, OnceLock};
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::JsFuture;

/// Insertion-ordered blob URL cache with bounded LRU-ish (FIFO) eviction.
/// Tracks keys in `order` so the oldest materialised URL can be revoked when
/// the cap is reached, preventing unbounded `Blob`/`ArrayBuffer` leaks.
static BLOB_URL_CACHE: OnceLock<Mutex<BlobUrlCache>> = OnceLock::new();

const MAX_BLOB_URL_CACHE_SIZE: usize = 500;

pub(super) struct BlobUrlCache {
    pub(super) urls: HashMap<String, String>,
    pub(super) order: VecDeque<String>,
}

impl BlobUrlCache {
    pub(super) fn get(&self, key: &str) -> Option<&String> {
        self.urls.get(key)
    }

    pub(super) fn insert(&mut self, key: String, url: String) {
        if self.urls.insert(key.clone(), url).is_some() {
            return;
        }
        while self.order.len() >= MAX_BLOB_URL_CACHE_SIZE {
            let Some(evicted_key) = self.order.pop_front() else {
                break;
            };
            if let Some(evicted_url) = self.urls.remove(&evicted_key) {
                let _ = web_sys::Url::revoke_object_url(&evicted_url);
            }
        }
        self.order.push_back(key);
    }

    #[cfg(test)]
    pub(super) fn remove(&mut self, key: &str) {
        if self.urls.remove(key).is_some() {
            self.order.retain(|k| k != key);
        }
    }
}

pub(super) fn blob_url_cache() -> &'static Mutex<BlobUrlCache> {
    BLOB_URL_CACHE.get_or_init(|| {
        Mutex::new(BlobUrlCache {
            urls: HashMap::new(),
            order: VecDeque::new(),
        })
    })
}

pub(super) async fn open_cache() -> Result<web_sys::Cache, OrigaError> {
    let window = web_sys::window().ok_or_else(|| OrigaError::RepositoryError {
        reason: "No window found".to_string(),
    })?;

    let caches = window.caches().map_err(|e| OrigaError::RepositoryError {
        reason: format!("Cache API not available: {:?}", e),
    })?;

    let cache = JsFuture::from(caches.open(CDN_CACHE_NAME))
        .await
        .map_err(|e| OrigaError::RepositoryError {
            reason: format!("Failed to open cache: {:?}", e),
        })?;

    cache.dyn_into().map_err(|e| OrigaError::RepositoryError {
        reason: format!("Failed to cast Cache: {:?}", e),
    })
}

/// Store a simple marker value in the CDN cache.
pub async fn store_cache_marker(key: &str, value: &str) -> Result<(), OrigaError> {
    let cache = open_cache().await?;
    let response = web_sys::Response::new_with_opt_str(Some(value)).map_err(|e| {
        OrigaError::RepositoryError {
            reason: format!("Failed to create marker response: {:?}", e),
        }
    })?;
    let url = cdn_cache_url(key);
    let request =
        web_sys::Request::new_with_str(&url).map_err(|e| OrigaError::RepositoryError {
            reason: format!("Failed to create marker request: {:?}", e),
        })?;
    JsFuture::from(cache.put_with_request(&request, &response))
        .await
        .map_err(|e| OrigaError::RepositoryError {
            reason: format!("Failed to store marker: {:?}", e),
        })?;
    Ok(())
}

pub(super) fn ensure_leading_slash(path: &str) -> String {
    if path.starts_with('/') {
        path.to_string()
    } else {
        format!("/{}", path)
    }
}

/// Absolute URL used as the Cache API key for `path`.
///
/// The Cache API rejects request URLs that are not HTTP(S): a relative path
/// resolves against the WebView origin (`tauri://localhost` on iOS and desktop
/// production builds) and WebKit throws `Request url is not HTTP/HTTPS`. Keys
/// are therefore always built on the full CDN base.
///
/// Unlike [`crate::core::config::cdn_url`], preserves any `?v=` query string —
/// phrase chunks and versioned content use it as a content hash, so it must be
/// part of the cache key or a content change would keep serving the stale entry.
pub(crate) fn cdn_cache_url(path: &str) -> String {
    let base = env!("ORIGA_CDN_BASE_URL").trim_end_matches('/');
    format!("{}{}", base, ensure_leading_slash(path))
}

pub(super) async fn get_text_from_cache(cache: &web_sys::Cache, path: &str) -> Option<String> {
    let url = cdn_cache_url(path);
    let result = JsFuture::from(cache.match_with_str(&url)).await.ok()?;
    if result.is_null() || result.is_undefined() {
        return None;
    }
    let response: web_sys::Response = result.dyn_into().ok()?;
    if !response.ok() {
        return None;
    }
    let text = JsFuture::from(response.text().ok()?).await.ok()?;
    text.as_string()
}

pub(super) async fn get_bytes_from_cache(cache: &web_sys::Cache, path: &str) -> Option<Vec<u8>> {
    let url = cdn_cache_url(path);
    let result = JsFuture::from(cache.match_with_str(&url)).await.ok()?;
    if result.is_null() || result.is_undefined() {
        return None;
    }
    let response: web_sys::Response = result.dyn_into().ok()?;
    if !response.ok() {
        return None;
    }
    let ab = JsFuture::from(response.array_buffer().ok()?).await.ok()?;
    let arr = js_sys::Uint8Array::new(&ab);
    Some(arr.to_vec())
}

pub(super) async fn save_response_to_cache(
    cache: &web_sys::Cache,
    path: &str,
    response: &web_sys::Response,
) -> Result<(), OrigaError> {
    let url = cdn_cache_url(path);
    let request =
        web_sys::Request::new_with_str(&url).map_err(|e| OrigaError::RepositoryError {
            reason: format!("Failed to create cache request: {:?}", e),
        })?;

    JsFuture::from(cache.put_with_request(&request, response))
        .await
        .map_err(|e| OrigaError::RepositoryError {
            reason: format!("Failed to save to cache: {:?}", e),
        })?;

    Ok(())
}
