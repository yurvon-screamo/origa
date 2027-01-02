use super::cache::{blob_url_cache, ensure_leading_slash};
use super::provider::mime_type_for_path;
use super::verified_fetch::resolve_verified_text;
use super::*;
use origa::domain::OrigaError;
use origa::traits::CdnProvider;
use rstest::rstest;
use std::cell::RefCell;

/// Recording stub provider: serves a canned text and counts
/// `fetch_text` calls (external CDN boundary — a mock is appropriate).
struct StubCdn {
    body: String,
    calls: RefCell<Vec<String>>,
}

impl StubCdn {
    fn serving(body: &str) -> Self {
        Self {
            body: body.to_string(),
            calls: RefCell::new(Vec::new()),
        }
    }

    fn requested_paths(&self) -> Vec<String> {
        self.calls.borrow().clone()
    }
}

impl CdnProvider for StubCdn {
    fn fetch_text(&self, path: &str) -> impl Future<Output = Result<String, OrigaError>> {
        let path = path.to_string();
        async move {
            self.calls.borrow_mut().push(path);
            Ok(self.body.clone())
        }
    }

    async fn fetch_bytes(&self, _path: &str) -> Result<Vec<u8>, OrigaError> {
        Err(OrigaError::NetworkError {
            url: "stub".to_string(),
            reason: "not implemented".to_string(),
        })
    }
}

fn fresh_refetch(
    body: &'static str,
) -> impl FnOnce() -> futures::future::Ready<Result<String, OrigaError>> {
    move || futures::future::ready(Ok(body.to_string()))
}

fn failed_refetch() -> impl FnOnce() -> futures::future::Ready<Result<String, OrigaError>> {
    move || {
        futures::future::ready(Err(OrigaError::NetworkError {
            url: "refetch".to_string(),
            reason: "HTTP 503".to_string(),
        }))
    }
}

const STALE_BODY: &str = "stale registry";
const STALE_HASH: &str = "1111111111111111111111111111111111111111111111111111111111111111";
const FRESH_BODY: &str = "fresh registry";

#[tokio::test]
async fn diverged_cache_body_refetches_fresh_from_cdn() {
    // Arrange: a stale body in the cache, a manifest hash for the fixed
    // file, a working fresh refetch.
    let cdn = StubCdn::serving(STALE_BODY);

    // Act
    let resolved = resolve_verified_text(
        &cdn,
        "counters/counters.json",
        Some(STALE_HASH),
        fresh_refetch(FRESH_BODY),
    )
    .await
    .unwrap();

    // Assert
    assert_eq!(resolved, FRESH_BODY);
    assert_eq!(cdn.requested_paths(), vec!["counters/counters.json"]);
}

#[tokio::test]
async fn failed_refetch_keeps_stale_body_without_error() {
    // Arrange: a diverged body and a failing network — the pre-heal
    // behavior for this user was "working stale data", and the heal
    // must not turn it into a loader error.
    let cdn = StubCdn::serving(STALE_BODY);

    // Act
    let resolved = resolve_verified_text(
        &cdn,
        "counters/counters.json",
        Some(STALE_HASH),
        failed_refetch(),
    )
    .await
    .unwrap();

    // Assert
    assert_eq!(resolved, STALE_BODY);
}

#[tokio::test]
async fn refetched_body_that_still_diverges_is_served() {
    // Arrange: even the fresh network answer diverges (edge poisoning
    // class) — the best available body is still served, the divergence
    // is only logged.
    let cdn = StubCdn::serving(STALE_BODY);

    // Act
    let resolved = resolve_verified_text(
        &cdn,
        "counters/counters.json",
        Some(STALE_HASH),
        fresh_refetch(STALE_BODY),
    )
    .await
    .unwrap();

    // Assert
    assert_eq!(resolved, STALE_BODY);
}

#[tokio::test]
async fn verified_cache_body_skips_the_refetch() {
    // Arrange: body hash matches the manifest — the refetch closure
    // panics if invoked (zero-call assertion via panic = the refetch
    // must not run on the happy path).
    let body = "current registry";
    let hash: String = origa::dictionary::cdn_blob::sha256_bytes(body.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    let cdn = StubCdn::serving(body);

    // Act
    let resolved = resolve_verified_text(
        &cdn,
        "counters/counters.json",
        Some(&hash),
        || -> futures::future::Ready<Result<String, OrigaError>> {
            panic!("refetch must not run for a verified body")
        },
    )
    .await
    .unwrap();

    // Assert
    assert_eq!(resolved, body);
}

#[tokio::test]
async fn unverified_body_without_manifest_hash_skips_the_refetch() {
    // Arrange: no manifest available (offline start / native build) —
    // the cache is trusted at the pre-heal level.
    let cdn = StubCdn::serving(STALE_BODY);

    // Act
    let resolved = resolve_verified_text(
        &cdn,
        "counters/counters.json",
        None,
        || -> futures::future::Ready<Result<String, OrigaError>> {
            panic!("refetch must not run without a manifest hash")
        },
    )
    .await
    .unwrap();

    // Assert
    assert_eq!(resolved, STALE_BODY);
}

// text_freshness: the pure decision core of the self-heal in
// fetch_text_verified — a body matching the manifest hash is current,
// a tracked file with a divergent hash is stale, and a missing hash
// (offline start, untracked path) leaves the cache trusted.
// Inputs are grouped into one case tuple: qlty counts rstest's
// generated case-meta arguments as function parameters, and three
// naked #[case] arguments cross the project threshold (6).
#[rstest]
#[case::hash_matches_body_is_verified(
    ("abc", Some("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad")),
    TextFreshness::Verified
)]
#[case::hash_divergence_is_stale(("abc", Some("deadbeef")), TextFreshness::Stale)]
#[case::missing_hash_is_unverified(("abc", None), TextFreshness::Unverified)]
fn text_freshness_classifies_body_against_manifest_hash(
    #[case] input: (&str, Option<&str>),
    #[case] expected: TextFreshness,
) {
    let (body, manifest_hash) = input;
    assert_eq!(text_freshness(body, manifest_hash), expected);
}

// Bug A — root cause (proven via curl by the architect):
//
// Railway's Hikari reverse proxy applies `Content-Encoding: gzip` to `.opus`
// responses on-the-fly whenever the client advertises `Accept-Encoding` (every
// browser / WebView does this automatically; it is a "forbidden header name"
// and cannot be disabled from JS).
//
//   curl -H 'Accept-Encoding: identity'  → no Content-Encoding, 3139 bytes ✅
//   curl -H 'Accept-Encoding: gzip'      → Content-Encoding: gzip, 3145 bytes ❌
//   curl -H 'Accept-Encoding: br'        → Content-Encoding: gzip (!), 3145 bytes ❌
//
// Gzip makes the file LARGER (3145 > 3139) — negative compression for an
// already-compressed Opus stream. Chromium's <audio> element historically
// does not apply transport-layer decompression (crbug 1029876 / 596361 /
// 1247420), so it hands the raw gzip bytes to the media decoder which then
// fails with `ERR_CONTENT_DECODING_FAILED`.
//
// The fix is "always-blob-URL playback": the Fetch API transparently
// decompresses `Content-Encoding`, after which the resulting bytes are
// stored in a Blob. The `blob:` URL handed to <audio> therefore has no
// transport encoding and decodes correctly.
//
// As a consequence, `resolve_audio_url` must NEVER return the raw CDN URL
// as a synchronous fallback. The contract below is a compile-time
// regression guard: callers must receive `Option<String>` and either await
// the prefetched blob URL or fall back to TTS — never play the CDN URL.

/// Compile-time contract: `resolve_audio_url` returns `Option<String>`.
///
/// Before Slice-2 this function returned `String` (the CDN URL when the
/// blob URL had not been prefetched yet). That is precisely the code path
/// that triggered `ERR_CONTENT_DECODING_FAILED`. If this test fails to
/// compile, the contract has regressed.
#[test]
fn resolve_audio_url_contract_returns_option() {
    let _type_witness: fn(&str) -> Option<String> = resolve_audio_url;
    // Touch the symbol so the assignment is not dead-code eliminated.
    let _ = _type_witness as fn(&str) -> Option<String>;
}

#[test]
fn unreachable_flag_round_trips_between_mark_and_clear() {
    clear_cdn_unreachable();
    assert!(!is_cdn_unreachable());

    mark_cdn_unreachable("test");
    assert!(is_cdn_unreachable());

    clear_cdn_unreachable();
    assert!(!is_cdn_unreachable());
}

#[test]
fn unreachable_refusal_marker_is_recognizable() {
    let refusal = OrigaError::NetworkError {
        url: "probe".to_string(),
        reason: "cdn unreachable: skipping request after probe verdict".to_string(),
    };
    assert!(CdnUnreachableError::is_match(&refusal));

    let stalled = OrigaError::NetworkError {
        url: "probe".to_string(),
        reason: "idle timeout after 10000 ms without data".to_string(),
    };
    assert!(!CdnUnreachableError::is_match(&stalled));

    let http = OrigaError::NetworkError {
        url: "probe".to_string(),
        reason: "HTTP 503".to_string(),
    };
    assert!(!CdnUnreachableError::is_match(&http));
}

#[tokio::test]
async fn bypass_refetch_refuses_instantly_when_cdn_unreachable() {
    // The guard clears the global flag on ANY exit path, so a failing
    // assert cannot leak the verdict into parallel/later tests.
    struct UnreachableGuard;
    impl Drop for UnreachableGuard {
        fn drop(&mut self) {
            clear_cdn_unreachable();
        }
    }
    clear_cdn_unreachable();
    mark_cdn_unreachable("test");
    let _guard = UnreachableGuard;

    let started = std::time::Instant::now();
    let error = fetch_text_bypassing_cache("/heal-probe/never-cached.json")
        .await
        .expect_err("unreachable CDN must refuse the bypass fetch");

    assert!(CdnUnreachableError::is_match(&error), "got: {error:?}");
    assert!(
        started.elapsed().as_millis() < 900,
        "the refusal must be instant — no idle-deadline wait"
    );
}

#[test]
fn fetch_decision_matrix_prefers_cache_and_refuses_dead_network() {
    use super::FetchDecision::*;

    assert_eq!(fetch_decision(true, false), ServeFromCache);
    assert_eq!(fetch_decision(true, true), ServeFromCache);
    assert_eq!(fetch_decision(false, false), FetchFromNetwork);
    assert_eq!(fetch_decision(false, true), FailOffline);
}

#[test]
fn ensure_leading_slash_adds_missing() {
    assert_eq!(
        ensure_leading_slash("phrases/audio/x.opus"),
        "/phrases/audio/x.opus"
    );
}

#[test]
fn ensure_leading_slash_preserves_existing() {
    assert_eq!(
        ensure_leading_slash("/phrases/audio/x.opus"),
        "/phrases/audio/x.opus"
    );
}

#[test]
fn blob_url_cache_returns_none_for_uncached_key() {
    // Bug A contract: cache miss MUST surface as None to the caller so the
    // caller can fall back to TTS or await prefetch — it MUST NOT be silently
    // substituted with the raw CDN URL (see module-level root cause comment).
    let unique = "/blob-cache-probe-uncached-7e3a9f1c-e2d4-4b8a-9c11-1f5a2c7e9b8d";
    // Defensive cleanup in case a prior test populated this slot.
    if let Ok(mut cache) = blob_url_cache().lock() {
        cache.remove(unique);
    }
    let result = get_cached_blob_url(unique);
    assert!(
        result.is_none(),
        "uncached path must resolve to None; got {:?}",
        result
    );
}

#[test]
fn blob_url_cache_round_trips_inserted_value() {
    let key = "/blob-cache-probe-roundtrip-3f8a1c0b-9d2e-4a6f-b117-2c4d8e1f0a3b";
    let value = "blob:roundtrip-test";
    {
        let mut cache = blob_url_cache().lock().expect("blob cache poisoned");
        cache.insert(key.to_string(), value.to_string());
    }
    assert_eq!(get_cached_blob_url(key).as_deref(), Some(value));
    // Cleanup so this test remains idempotent.
    if let Ok(mut cache) = blob_url_cache().lock() {
        cache.remove(key);
    }
}

#[test]
fn mime_type_for_path_known_extensions() {
    assert_eq!(mime_type_for_path("phrases/audio/abc.opus"), "audio/opus");
    assert_eq!(mime_type_for_path("/x.mp3"), "audio/mpeg");
    assert_eq!(mime_type_for_path("/x.wav"), "audio/wav");
    assert_eq!(mime_type_for_path("/x.ogg"), "audio/ogg");
    assert_eq!(mime_type_for_path("/x.m4a"), "audio/mp4");
    assert_eq!(mime_type_for_path("/x.webm"), "audio/webm");
}

#[test]
fn mime_type_for_path_unknown_defaults_to_opus() {
    // Current CDN only serves opus; the default keeps decode working for
    // the existing content while other extensions map explicitly above.
    assert_eq!(mime_type_for_path("noext"), "audio/opus");
    assert_eq!(mime_type_for_path("file.unknown"), "audio/opus");
}

#[test]
fn blob_url_cache_insert_updates_existing_key_without_duplication() {
    let key = "/blob-cache-probe-update-1a2b3c4d-1111-2222-3333-444455556666";
    {
        let mut cache = blob_url_cache().lock().expect("blob cache poisoned");
        cache.insert(key.to_string(), "blob:first".to_string());
        // Re-inserting the same key must not append a duplicate order entry.
        cache.insert(key.to_string(), "blob:second".to_string());
        assert_eq!(cache.order.iter().filter(|k| *k == key).count(), 1);
    }
    assert_eq!(get_cached_blob_url(key).as_deref(), Some("blob:second"));
    if let Ok(mut cache) = blob_url_cache().lock() {
        cache.remove(key);
    }
}
