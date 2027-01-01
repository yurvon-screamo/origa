//! Part of `cdn_provider.rs`, extracted without behavior change (uwuwu#3493).

use super::*;

impl BlobUrlCache {
    pub(crate) fn get(&self, key: &str) -> Option<&String> {
        self.urls.get(key)
    }

    pub(crate) fn insert(&mut self, key: String, url: String) {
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
    pub(crate) fn remove(&mut self, key: &str) {
        if self.urls.remove(key).is_some() {
            self.order.retain(|k| k != key);
        }
    }
}
pub(crate) async fn open_cache() -> Result<web_sys::Cache, OrigaError> {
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
pub(crate) async fn get_text_from_cache(cache: &web_sys::Cache, path: &str) -> Option<String> {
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
pub(crate) async fn get_bytes_from_cache(cache: &web_sys::Cache, path: &str) -> Option<Vec<u8>> {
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
/// Delete a single entry from the CDN Cache API (uwuwu #1451): precache
/// cleanup removes legacy phrase JSON keys after their blob replacements
/// are cached, so the double-stored bundle copies stop occupying the
/// storage budget. Best-effort by contract — callers log failures.
pub async fn delete_from_cache(path: &str) -> Result<(), OrigaError> {
    let cache = open_cache().await?;
    let url = cdn_cache_url(&ensure_leading_slash(path));
    let request =
        web_sys::Request::new_with_str(&url).map_err(|e| OrigaError::RepositoryError {
            reason: format!(
                "Failed to create cache delete request for {path:?}: {:?}",
                e
            ),
        })?;
    JsFuture::from(cache.delete_with_request(&request))
        .await
        .map_err(|e| OrigaError::RepositoryError {
            reason: format!("Failed to delete {path:?} from cache: {:?}", e),
        })?;
    Ok(())
}
