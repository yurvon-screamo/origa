use std::collections::HashMap;
use std::sync::atomic::{AtomicU8, Ordering};

use origa::domain::{
    DictionaryData, OrigaError, SUDACHIDICT_DIR, init_dictionary, is_dictionary_loaded,
};

use crate::repository::{
    DICTIONARY_FILE_NAMES, cdn_provider, cleanup_legacy_dictionary_cache,
    get_cached_dictionary_files, save_dictionary_file_to_cache,
};
use crate::utils::{now_ms, yield_to_browser};
use origa::traits::CdnProvider;

/// Lifecycle of the tokenizer dictionary (#521): it left the startup
/// overlay, so content-creation paths and rare arbitrary-text renders
/// gate on this instead. 0 = idle, 1 = loading, 2 = ready, 3 = failed.
static TOKENIZER_STATE: AtomicU8 = AtomicU8::new(0);

pub(crate) const TOKENIZER_IDLE: u8 = 0;
pub(crate) const TOKENIZER_LOADING: u8 = 1;
pub(crate) const TOKENIZER_READY: u8 = 2;
pub(crate) const TOKENIZER_FAILED: u8 = 3;

/// Test seam (uwuwu#2250): when set, the cell replaces the effective
/// tokenizer state in EVERY readiness decision of this module — the
/// entry check, the waiter loop and the `load_dictionary` early exit —
/// so a neighbour test that already warmed the process-wide `OnceLock`
/// dictionary cannot return `Ok` past a forced state. `u8::MAX` means
/// no override. Writes go to both the cell and the real state, so the
/// peek below observes exactly what a (buggy) writer would publish.
#[cfg(all(test, target_arch = "wasm32"))]
static TOKENIZER_TEST_STATE: AtomicU8 = AtomicU8::new(u8::MAX);

#[cfg(all(test, target_arch = "wasm32"))]
fn test_state_override() -> Option<u8> {
    let value = TOKENIZER_TEST_STATE.load(Ordering::Acquire);
    (value != u8::MAX).then_some(value)
}

#[cfg(not(all(test, target_arch = "wasm32")))]
fn test_state_override() -> Option<u8> {
    None
}

/// Effective lifecycle state: the test cell when forced, otherwise the
/// real `TOKENIZER_STATE`.
fn effective_tokenizer_state() -> u8 {
    test_state_override().unwrap_or_else(|| TOKENIZER_STATE.load(Ordering::Acquire))
}

/// Whether the dictionary counts as ready. A forced test state is
/// authoritative — in particular a forced LOADING/FAILED reads as not
/// ready even when the `OnceLock` segmenter is already warmed.
/// Whether no tokenizer warmup attempt is in flight: the dictionary is
/// installed, or the last attempt failed. The deferred startup recovery
/// (uwuwu#3080) waits on this so its retry never overlaps the
/// SudachiDict inflate (WKWebView jetsam budget).
#[cfg(target_arch = "wasm32")] // the only caller is the browser recovery task
pub fn tokenizer_warmup_settled() -> bool {
    matches!(
        effective_tokenizer_state(),
        TOKENIZER_READY | TOKENIZER_FAILED
    ) || (test_state_override().is_none() && is_dictionary_loaded())
}

fn tokenizer_ready() -> bool {
    effective_tokenizer_state() == TOKENIZER_READY
        || (test_state_override().is_none() && is_dictionary_loaded())
}

fn set_tokenizer_state(state: u8, ordering: Ordering) {
    #[cfg(all(test, target_arch = "wasm32"))]
    if test_state_override().is_some() {
        TOKENIZER_TEST_STATE.store(state, ordering);
    }
    TOKENIZER_STATE.store(state, ordering);
}

/// Claims the load-owner role from IDLE or FAILED (the only states a
/// fresh attempt may start from); any other state means another task
/// owns the load. Under a forced test state the claim is simulated
/// against the effective state — the real atomic may hold READY from
/// a neighbour's warmup while the cell says FAILED.
fn try_claim_tokenizer_load() -> bool {
    if test_state_override().is_some() {
        return match effective_tokenizer_state() {
            TOKENIZER_IDLE | TOKENIZER_FAILED => {
                set_tokenizer_state(TOKENIZER_LOADING, Ordering::Release);
                true
            },
            _ => false,
        };
    }
    TOKENIZER_STATE
        .compare_exchange(
            TOKENIZER_IDLE,
            TOKENIZER_LOADING,
            Ordering::AcqRel,
            Ordering::Acquire,
        )
        .is_ok()
        || TOKENIZER_STATE
            .compare_exchange(
                TOKENIZER_FAILED,
                TOKENIZER_LOADING,
                Ordering::AcqRel,
                Ordering::Acquire,
            )
            .is_ok()
}

/// RAII restore for [`force_tokenizer_state_for_test`]: dropping the
/// guard returns the cell and the real state to their pre-test values,
/// so no neighbour test in the group session observes the forced state
/// (the `UnreachableGuard` precedent in `kanji_drawing_wasm_tests`).
#[cfg(all(test, target_arch = "wasm32"))]
pub(crate) struct TokenizerStateTestGuard {
    prev_override: u8,
    prev_real: u8,
}

#[cfg(all(test, target_arch = "wasm32"))]
impl Drop for TokenizerStateTestGuard {
    fn drop(&mut self) {
        TOKENIZER_TEST_STATE.store(self.prev_override, Ordering::Release);
        TOKENIZER_STATE.store(self.prev_real, Ordering::Release);
    }
}

/// Forces the effective tokenizer state for one test; the returned
/// guard restores both cells on drop.
#[cfg(all(test, target_arch = "wasm32"))]
pub(crate) fn force_tokenizer_state_for_test(state: u8) -> TokenizerStateTestGuard {
    let guard = TokenizerStateTestGuard {
        prev_override: TOKENIZER_TEST_STATE.load(Ordering::Acquire),
        prev_real: TOKENIZER_STATE.load(Ordering::Acquire),
    };
    TOKENIZER_TEST_STATE.store(state, Ordering::Release);
    guard
}

/// Reads the effective state a production writer would publish to —
/// the same value every readiness decision in this module observes.
#[cfg(all(test, target_arch = "wasm32"))]
pub(crate) fn peek_tokenizer_state_for_test() -> u8 {
    effective_tokenizer_state()
}

/// Publishes a terminal state into the forced cell (and the real
/// state) — the exit ramp for a test that parked a background waiter
/// in the loader loop: without it the detached waiter would spin on
/// `yield_to_browser` for the rest of the group session after the
/// guard drops (uwuwu#2250 review Low).
#[cfg(all(test, target_arch = "wasm32"))]
pub(crate) fn set_tokenizer_state_for_test(state: u8) {
    set_tokenizer_state(state, Ordering::Release);
}

/// Awaits tokenizer readiness, loading it on demand. Concurrent callers
/// coalesce onto the in-flight load (yield-loop wait); a caller arriving
/// after a failed load retries it.
pub async fn ensure_tokenizer_loaded() -> Result<(), OrigaError> {
    if tokenizer_ready() {
        set_tokenizer_state(TOKENIZER_READY, Ordering::Relaxed);
        return Ok(());
    }

    if try_claim_tokenizer_load() {
        let result = load_dictionary().await;
        set_tokenizer_state(
            if result.is_ok() {
                TOKENIZER_READY
            } else {
                TOKENIZER_FAILED
            },
            Ordering::Release,
        );
        return result;
    }

    // Another task is loading: wait for it to conclude, then report the
    // resulting state (its failure surfaces here, the next caller
    // retries).
    loop {
        yield_to_browser().await;
        if tokenizer_ready() {
            set_tokenizer_state(TOKENIZER_READY, Ordering::Relaxed);
            return Ok(());
        }
        match effective_tokenizer_state() {
            TOKENIZER_READY => return Ok(()),
            TOKENIZER_FAILED => {
                return Err(OrigaError::TokenizerError {
                    reason: "tokenizer dictionary failed to load".to_string(),
                });
            },
            TOKENIZER_IDLE => return Box::pin(ensure_tokenizer_loaded()).await,
            _ => {},
        }
    }
}

/// Resets the on-demand lifecycle state (the dictionary itself stays
/// loaded for the process — `OnceLock` semantics). Called on logout so a
/// fresh session re-attempts after a transient failure.
pub fn reset_tokenizer_lifecycle() {
    if tokenizer_ready() {
        set_tokenizer_state(TOKENIZER_READY, Ordering::Relaxed);
    } else {
        set_tokenizer_state(TOKENIZER_IDLE, Ordering::Relaxed);
    }
}

/// Processing order of the fetch→inflate→persist pipeline: the eight
/// lindera files deflated on the CDN (words first — the largest single
/// inflate, cheapest while every other file is still compressed), then
/// `metadata.json` which is stored uncompressed. lindera walks the trie in
/// place, so no pre-built rkyv blob is needed — the raw files ARE the
/// runtime structure.
const PIPELINE_ORDER: &[&str] = &[
    "dict.words",
    "matrix.mtx",
    "dict.trie",
    "dict.vals",
    "dict.valsidx",
    "dict.wordsidx",
    "unk.bin",
    "char_def.bin",
    "metadata.json",
];
const METADATA_FILE: &str = "metadata.json";

/// Full CDN path of a file inside the versioned SudachiDict directory
/// (e.g. `dict.words` → `dictionaries/sudachidict-20260723/dict.words`).
pub fn dict_path(file: &str) -> String {
    format!("dictionaries/{SUDACHIDICT_DIR}/{file}")
}

/// A cached set of files is usable when every expected file name is
/// present. Callers pass map keys, which are unique by construction —
/// duplicate detection is not part of this contract.
pub fn dictionary_file_set_is_complete(names: &[&str]) -> bool {
    DICTIONARY_FILE_NAMES
        .iter()
        .all(|expected| names.contains(expected))
}

/// Only the eight lindera files are deflate-compressed on the CDN;
/// metadata.json is stored uncompressed.
fn is_inflatable(file_name: &str) -> bool {
    file_name != METADATA_FILE
}

/// Load the SudachiDict tokenizer dictionary.
///
/// Cache-hit path: the v2 cache already holds RAW (inflated) files — no
/// decompression happens, which removes the dominant CPU cost of every
/// repeated start.
///
/// Cache-miss path: files are fetched deflated (from the CDN cache or the
/// network), inflated one at a time and persisted to the v2 cache right
/// away, so the inflate cost is paid exactly once per dictionary version.
/// Peak WASM heap stays bounded by `sum(raw processed so far) + deflated
/// current file + its transient JS copy during the cache write`.
pub async fn load_dictionary() -> Result<(), OrigaError> {
    if tokenizer_ready() {
        tracing::debug!("📖 Dictionary already loaded");
        return Ok(());
    }
    let start = now_ms();
    tracing::info!("📖 Loading tokenizer dictionary...");

    // Acquire = warm cache read OR cold fetch+inflate; tracked separately
    // from init so startup logs attribute time to IO vs CPU.
    let acquire_start = now_ms();
    let files = match get_cached_dictionary_files().await {
        Some(raw_files) => {
            tracing::debug!("📖 Raw dictionary cache hit ({} files)", raw_files.len());
            cleanup_legacy_dictionary_cache().await;
            raw_files
        },
        None => fetch_inflate_and_cache_raw().await?,
    };
    let acquire_ms = now_ms() - acquire_start;

    let init_start = now_ms();
    let data = assemble_dictionary_data(files)?;
    init_dictionary(data)?;
    let init_ms = now_ms() - init_start;

    tracing::info!(
        "📖 Dictionary loaded ({:.2}s total, acquire {:.2}s, init {:.2}s)",
        (now_ms() - start) / 1000.0,
        acquire_ms / 1000.0,
        init_ms / 1000.0
    );
    Ok(())
}

/// Persistence sink for the fetch→inflate→persist pipeline. Production
/// writes each raw file into the Cache API; tests inject failures to pin
/// the best-effort contract (a cache failure must never kill the load).
trait RawFileSink {
    async fn persist(&self, path: &str, raw: &[u8]) -> Result<(), OrigaError>;
}

/// Production sink: the v2 raw Cache API entry for one dictionary file.
struct CacheApiSink;

impl RawFileSink for CacheApiSink {
    async fn persist(&self, path: &str, raw: &[u8]) -> Result<(), OrigaError> {
        save_dictionary_file_to_cache(path, raw).await
    }
}

/// Fetch deflated files from the CDN one at a time (words first), inflate
/// them and hand each raw file to the sink right away — no buffer clones:
/// the single-file cache API borrows the bytes and only the Cache API's
/// own JS-side copy coexists with the raw Vec. Cache persistence is
/// best-effort: a sink failure is logged and the load continues, because
/// the v2 raw cache (~344 MB, single 223 MB entries) can exceed the Cache
/// API quota on quota-tight WebViews — a refused cache write must never
/// take the tokenizer down. Fetch and inflate failures stay fatal: they
/// mean "no data", not "cache did not persist".
async fn fetch_inflate_and_persist_via<P: CdnProvider, S: RawFileSink>(
    provider: &P,
    sink: &S,
) -> Result<Vec<(String, Vec<u8>)>, OrigaError> {
    let mut raw_files: Vec<(String, Vec<u8>)> = Vec::with_capacity(PIPELINE_ORDER.len());
    for file in PIPELINE_ORDER {
        let path = dict_path(file);
        let compressed = provider.fetch_bytes(&path).await?;
        let raw = if is_inflatable(file) {
            inflate(&compressed)?
        } else {
            compressed
        };
        yield_to_browser().await;
        if let Err(e) = sink.persist(&path, &raw).await {
            tracing::warn!("Failed to cache raw dictionary file {path}: {e:?}");
        } else {
            tracing::debug!("📖 Cached raw {path} ({} bytes)", raw.len());
        }
        raw_files.push((path, raw));
    }

    Ok(raw_files)
}

async fn fetch_inflate_and_cache_raw() -> Result<Vec<(String, Vec<u8>)>, OrigaError> {
    let files = fetch_inflate_and_persist_via(cdn_provider(), &CacheApiSink).await?;
    // The retired v1 cache is deleted only after the full v2 set is stored,
    // so an offline user never loses a working dictionary to a half-finished
    // migration. Wasm-only side effect — kept out of the hermetic pipeline
    // core above (native tests exercise the core without a window).
    cleanup_legacy_dictionary_cache().await;
    Ok(files)
}

/// Group raw file bytes under their bare names (dropping the versioned
/// directory prefix) and assemble `DictionaryData`.
fn assemble_dictionary_data(files: Vec<(String, Vec<u8>)>) -> Result<DictionaryData, OrigaError> {
    let mut by_name: HashMap<String, Vec<u8>> = HashMap::with_capacity(files.len());
    for (path, bytes) in files {
        let name = path.rsplit('/').next().unwrap_or(&path).to_string();
        by_name.insert(name.clone(), bytes);
    }

    if !dictionary_file_set_is_complete(&by_name.keys().map(String::as_str).collect::<Vec<_>>()) {
        return Err(OrigaError::TokenizerError {
            reason: "dictionary file set incomplete after load".to_string(),
        });
    }

    let mut get = |name: &str| -> Result<Vec<u8>, OrigaError> {
        by_name
            .remove(name)
            .ok_or_else(|| OrigaError::TokenizerError {
                reason: format!("dictionary file missing: {name}"),
            })
    };

    Ok(DictionaryData {
        char_def: get("char_def.bin")?,
        matrix: get("matrix.mtx")?,
        dict_trie: get("dict.trie")?,
        dict_vals_idx: get("dict.valsidx")?,
        dict_vals: get("dict.vals")?,
        unk: get("unk.bin")?,
        words_idx: get("dict.wordsidx")?,
        words: get("dict.words")?,
        metadata: get("metadata.json")?,
    })
}

/// Raw-deflate decompression (no zlib header), same scheme the CDN deploy
/// produces.
fn inflate(data: &[u8]) -> Result<Vec<u8>, OrigaError> {
    use std::io::Read;
    let mut decoder = flate2::read::DeflateDecoder::new(data);
    // Pre-size the output buffer (~8x the deflated size for the word list)
    // so the 223 MB words buffer never doubles through a realloc spike.
    let mut out = Vec::with_capacity(data.len() * 8);
    decoder
        .read_to_end(&mut out)
        .map_err(|e| OrigaError::TokenizerError {
            reason: format!("failed to inflate dictionary file: {e}"),
        })?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn complete_set() -> Vec<&'static str> {
        DICTIONARY_FILE_NAMES.to_vec()
    }

    fn set_without(name: &str) -> Vec<&'static str> {
        complete_set().into_iter().filter(|n| *n != name).collect()
    }

    fn set_with_extra_file() -> Vec<&'static str> {
        let mut names = complete_set();
        names.push("unexpected.bin");
        names
    }

    #[rstest::rstest]
    #[case::complete_set(complete_set(), true)]
    #[case::missing_words(set_without("dict.words"), false)]
    #[case::missing_metadata(set_without("metadata.json"), false)]
    #[case::extra_file_alongside_complete_set(set_with_extra_file(), true)]
    fn file_set_completeness_classifies_cached_names(
        #[case] names: Vec<&str>,
        #[case] expected: bool,
    ) {
        assert_eq!(dictionary_file_set_is_complete(&names), expected);
    }

    #[test]
    fn metadata_is_not_inflatable_but_lindera_files_are() {
        assert!(is_inflatable("dict.words"));
        assert!(is_inflatable("char_def.bin"));
        assert!(!is_inflatable("metadata.json"));
    }

    #[test]
    fn inflate_round_trips_raw_deflate_stream() {
        use std::io::Write;
        let mut encoder =
            flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::default());
        encoder.write_all(b"payload for the tokenizer").unwrap();
        let compressed = encoder.finish().unwrap();

        let raw = inflate(&compressed).unwrap();

        assert_eq!(raw, b"payload for the tokenizer");
    }

    fn deflate(payload: &[u8]) -> Vec<u8> {
        use std::io::Write;
        let mut encoder =
            flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::default());
        encoder.write_all(payload).unwrap();
        encoder.finish().unwrap()
    }

    /// CdnProvider mock over the external CDN boundary: serves a tiny valid
    /// payload for every pipeline path (deflated for the eight lindera
    /// files, raw JSON for metadata.json) and fails for anything else.
    struct TinyDictCdn;

    impl CdnProvider for TinyDictCdn {
        fn fetch_text(&self, path: &str) -> impl Future<Output = Result<String, OrigaError>> {
            std::future::ready(Err(OrigaError::NetworkError {
                url: path.to_string(),
                reason: "text fetch is not stubbed in pipeline tests".to_string(),
            }))
        }

        fn fetch_bytes(&self, path: &str) -> impl Future<Output = Result<Vec<u8>, OrigaError>> {
            let result = match PIPELINE_ORDER.iter().find(|f| dict_path(f) == path) {
                Some(file) if !is_inflatable(file) => Ok(br#"{"name":"sudachidict"}"#.to_vec()),
                Some(_) => Ok(deflate(b"tiny-raw-payload")),
                None => Err(OrigaError::NetworkError {
                    url: path.to_string(),
                    reason: "not stubbed".to_string(),
                }),
            };
            std::future::ready(result)
        }
    }

    /// CdnProvider mock that cannot fetch anything — an offline CDN.
    struct OfflineCdn;

    impl CdnProvider for OfflineCdn {
        fn fetch_text(&self, path: &str) -> impl Future<Output = Result<String, OrigaError>> {
            std::future::ready(Err(OrigaError::NetworkError {
                url: path.to_string(),
                reason: "offline".to_string(),
            }))
        }

        fn fetch_bytes(&self, path: &str) -> impl Future<Output = Result<Vec<u8>, OrigaError>> {
            std::future::ready(Err(OrigaError::NetworkError {
                url: path.to_string(),
                reason: "offline".to_string(),
            }))
        }
    }

    /// Sink whose every write is rejected, mirroring an exhausted Cache API
    /// quota (`QuotaExceededError` on put — the v0.7.6-rc1 regression
    /// trigger on quota-tight WebViews).
    struct QuotaExhaustedSink;

    impl RawFileSink for QuotaExhaustedSink {
        async fn persist(&self, path: &str, _raw: &[u8]) -> Result<(), OrigaError> {
            Err(OrigaError::RepositoryError {
                reason: format!("Cache put failed for {path}: simulated QuotaExceededError"),
            })
        }
    }

    struct RecordingSink {
        persisted: std::cell::RefCell<Vec<String>>,
    }

    impl RawFileSink for RecordingSink {
        async fn persist(&self, path: &str, _raw: &[u8]) -> Result<(), OrigaError> {
            self.persisted.borrow_mut().push(path.to_string());
            Ok(())
        }
    }

    #[tokio::test]
    async fn quota_exhausted_cache_write_does_not_kill_the_dictionary_load() {
        // Arrange
        let provider = TinyDictCdn;
        let sink = QuotaExhaustedSink;

        // Act
        let files = fetch_inflate_and_persist_via(&provider, &sink).await;

        // Assert
        let files = files
            .expect("a cache-write failure must not kill the dictionary load (v0.7.5 semantics)");
        assert_eq!(files.len(), PIPELINE_ORDER.len());
        for (path, raw) in &files {
            let bare_name = path.rsplit('/').next().unwrap_or(path);
            if is_inflatable(bare_name) {
                assert_eq!(raw, b"tiny-raw-payload", "{path} must be inflated");
            }
        }
    }

    #[tokio::test]
    async fn successful_pipeline_persists_every_file() {
        // Arrange
        let sink = RecordingSink {
            persisted: std::cell::RefCell::new(Vec::new()),
        };

        // Act
        let files = fetch_inflate_and_persist_via(&TinyDictCdn, &sink)
            .await
            .expect("the tiny pipeline must load");

        // Assert: best-effort must not degrade into never-persisting.
        assert_eq!(files.len(), PIPELINE_ORDER.len());
        assert_eq!(sink.persisted.borrow().len(), PIPELINE_ORDER.len());
    }

    #[tokio::test]
    async fn fetch_failure_stays_fatal_for_the_pipeline() {
        // Arrange: a healthy sink cannot compensate for missing data.
        let sink = RecordingSink {
            persisted: std::cell::RefCell::new(Vec::new()),
        };

        // Act
        let files = fetch_inflate_and_persist_via(&OfflineCdn, &sink).await;

        // Assert: "no data" is fatal — only cache persistence is best-effort.
        assert!(
            files.is_err(),
            "a fetch failure must stay fatal (best-effort covers writes only)"
        );
        assert!(
            sink.persisted.borrow().is_empty(),
            "nothing may be persisted when no file was fetched"
        );
    }
}
