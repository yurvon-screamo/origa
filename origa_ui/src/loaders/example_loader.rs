//! Examples loader: installs the word→refs index at startup and fetches
//! sentence data chunks lazily (mirrors `phrase_loader` + `phrase_data_loader`,
//! JSON-only — the index is small enough not to need an rkyv twin yet).

use futures::future::join_all;
use std::future::Future;
use std::pin::Pin;

use origa::dictionary::example::{
    ExampleDetail, cache_example_details, chunk_id_for_sentence, get_cached_example_detail,
    get_word_example_refs, init_example_index, is_example_chunk_loaded, is_examples_loaded,
};
use origa::domain::OrigaError;
use origa::traits::CdnProvider;

use crate::repository::cdn_provider;

/// CDN path of the generated TTS clip for an example sentence (#528).
///
/// IndexTTS-2.5 batch output, shipped as immutable opus under
/// `examples/audio/` (see `tts/` in the repo for the pipeline). The
/// `{id:06d}` padding matches the batch filenames, with one pinned
/// exception: a corrected recording may ship under a suffixed name
/// (`014743-v2`) instead of overwriting the published immutable key.
pub fn example_audio_path(sentence_id: u32) -> String {
    // #1981: the original recording of それは実際君の所為である speaks the
    // dictionary reading しょい while that example renders the contextual
    // せい (ADR-084). The regenerated clip says せい and ships under a NEW
    // immutable key — overwriting the published key would poison the
    // year-long edge cache (PR #182 class).
    let file = if sentence_id == 14743 {
        "014743-v2".to_string()
    } else {
        format!("{sentence_id:06}")
    };
    format!("examples/audio/{file}.opus")
}

const EXAMPLES_INDEX_PATH: &str = "examples/index.json";

/// Data chunks with a fetch currently in flight: concurrent consumers
/// (word page + lesson views) must share one fetch per chunk.
static INFLIGHT_CHUNKS: std::sync::RwLock<Option<std::collections::HashSet<u32>>> =
    std::sync::RwLock::new(None);

fn try_mark_chunk_inflight(chunk_id: u32) -> bool {
    let mut guard = INFLIGHT_CHUNKS.write().unwrap_or_else(|e| e.into_inner());
    guard
        .get_or_insert_with(std::collections::HashSet::new)
        .insert(chunk_id)
}

fn unmark_chunk_inflight(chunk_id: u32) {
    if let Ok(mut guard) = INFLIGHT_CHUNKS.write() {
        if let Some(set) = guard.as_mut() {
            set.remove(&chunk_id);
        }
    }
}

fn is_chunk_inflight(chunk_id: u32) -> bool {
    INFLIGHT_CHUNKS
        .read()
        .unwrap_or_else(|e| e.into_inner())
        .as_ref()
        .is_some_and(|set| set.contains(&chunk_id))
}

/// Wait budget for a competing fetch: 100 ms polls, up to 30 s. Mirrors
/// the session single-flight gate (`trailbase_session::RefreshGate`).
const CHUNK_WAIT_POLL_MS: u32 = 100;
const CHUNK_WAIT_POLLS: usize = 300;

/// Yield one poll slice so the winner can progress. WASM drives a real
/// timer; native uses a self-waking poll — a blocking sleep would stall
/// the single-threaded test executor together with the winner.
fn chunk_wait_sleep(ms: u32) -> Pin<Box<dyn Future<Output = ()>>> {
    #[cfg(target_arch = "wasm32")]
    {
        Box::pin(gloo_timers::future::TimeoutFuture::new(ms))
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = ms;
        let mut yielded = false;
        Box::pin(futures::future::poll_fn(move |cx| {
            if yielded {
                std::task::Poll::Ready(())
            } else {
                yielded = true;
                cx.waker().wake_by_ref();
                std::task::Poll::Pending
            }
        }))
    }
}

/// Waits out a competing fetch of the same chunk. Returns `false` only
/// when the budget runs out before the winner drops the inflight mark.
async fn wait_for_chunk_fetch(chunk_id: u32) -> bool {
    for _ in 0..CHUNK_WAIT_POLLS {
        if !is_chunk_inflight(chunk_id) {
            return true;
        }
        chunk_wait_sleep(CHUNK_WAIT_POLL_MS).await;
    }
    !is_chunk_inflight(chunk_id)
}

fn chunk_wait_timeout(chunk_id: u32) -> OrigaError {
    tracing::error!(chunk_id, "Example chunk fetch coordination timeout");
    OrigaError::ExampleParseError {
        reason: format!("chunk {chunk_id} fetch did not finish in time"),
    }
}

/// Startup: install the examples index. Idempotent.
pub async fn load_examples() -> Result<(), OrigaError> {
    if is_examples_loaded() {
        tracing::debug!("Examples already loaded");
        return Ok(());
    }
    let provider = cdn_provider();
    load_examples_via(provider).await
}

/// Resolve one sentence: from cache, otherwise fetch+install its chunk.
pub async fn load_example_detail(sentence_id: u32) -> Result<ExampleDetail, OrigaError> {
    if let Some(detail) = get_cached_example_detail(sentence_id) {
        return Ok(detail);
    }
    load_example_detail_via(cdn_provider(), sentence_id).await
}

/// Provider-parameterized index load (tests drive this with a mock).
pub async fn load_examples_via<P: CdnProvider>(provider: &P) -> Result<(), OrigaError> {
    if is_examples_loaded() {
        return Ok(());
    }
    // The index gates the whole examples family: its online failure (a
    // 404 / broken deploy) kills examples for the session, so it follows
    // the same severity gate as the chunks — and it is the most
    // flood-safe point of the family (one fetch per startup). A payload
    // that arrived but does not parse is a content bug and reports as
    // `error!` regardless of connectivity.
    let json = match provider.fetch_text(EXAMPLES_INDEX_PATH).await {
        Ok(json) => json,
        Err(e) => {
            crate::tracing_console::report_network_failure(&format!(
                "Examples index fetch failed: {e:?}"
            ));
            return Err(e);
        },
    };
    if let Err(e) = init_example_index(&json) {
        tracing::error!(error = ?e, "Examples index payload failed to parse");
        return Err(e);
    }
    tracing::info!(
        "Examples index loaded: {} words / {} sentences",
        origa::dictionary::example::example_word_count(),
        origa::dictionary::example::example_sentence_count()
    );
    Ok(())
}

async fn fetch_chunk_via<P: CdnProvider>(provider: &P, chunk_id: u32) -> Result<(), OrigaError> {
    let path = format!("examples/data/s{chunk_id:04}.json");
    match provider.fetch_text(&path).await {
        Ok(json) => {
            if let Err(e) = cache_example_details(&json) {
                // The fetch succeeded, the payload did not parse/cache
                // — a content bug regardless of connectivity (the same
                // rule the JLPT loader pins). The fetch branch above
                // carries the per-word bound note.
                tracing::error!(
                    chunk_id = chunk_id,
                    error = ?e,
                    "Example chunk payload failed to parse/cache"
                );
                return Err(e);
            }
        },
        Err(e) => {
            // Bounded per word view: `load_word_examples_via` may
            // fetch up to three distinct chunks for one word, so a
            // dead CDN costs up to three events per view (uwuwu#1454
            // round 4 — the honest bound; single-flight dedups
            // concurrent callers of the same chunk). Online failure
            // of a load-bearing fetch is an incident, offline is
            // expected degradation. Callers drop the `Err`, so
            // without this the failure is fully silent.
            crate::tracing_console::report_network_failure(&format!(
                "Example chunk fetch failed: chunk {chunk_id}, {e:?}"
            ));
            return Err(e);
        },
    }
    Ok(())
}

pub async fn load_example_detail_via<P: CdnProvider>(
    provider: &P,
    sentence_id: u32,
) -> Result<ExampleDetail, OrigaError> {
    let chunk_id = chunk_id_for_sentence(sentence_id);
    // The lesson prefetch and the card render resolve the same slot, and
    // the examples page loads a batch with `join_all`. A loser of the
    // single-flight race must wait for the winner to install the chunk:
    // reading the cache while the fetch is still in flight is the race
    // that produced a false «unavailable» card.
    if !wait_for_chunk_fetch(chunk_id).await {
        return Err(chunk_wait_timeout(chunk_id));
    }
    if let Some(detail) = get_cached_example_detail(sentence_id) {
        return Ok(detail);
    }
    if !is_example_chunk_loaded(chunk_id) {
        if try_mark_chunk_inflight(chunk_id) {
            let fetched = fetch_chunk_via(provider, chunk_id).await;
            unmark_chunk_inflight(chunk_id);
            fetched?;
        } else if !wait_for_chunk_fetch(chunk_id).await {
            // Another consumer took the mark after our first wait.
            return Err(chunk_wait_timeout(chunk_id));
        }
    }
    get_cached_example_detail(sentence_id).ok_or(OrigaError::ExampleParseError {
        reason: format!("sentence {sentence_id} not present in chunk {chunk_id}"),
    })
}

/// A word's example: resolved sentence + this word's highlight offsets
/// (a shared sentence carries per-word offsets in the index).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct WordExample {
    pub detail: ExampleDetail,
    pub start: i32,
    pub end: i32,
}

/// Resolve every ref of a word; failed chunks become per-ref errors.
pub async fn load_word_examples(word: &str) -> Vec<Result<WordExample, OrigaError>> {
    let provider = cdn_provider();
    load_word_examples_via(provider, word).await
}

pub async fn load_word_examples_via<P: CdnProvider>(
    provider: &P,
    word: &str,
) -> Vec<Result<WordExample, OrigaError>> {
    let refs = get_word_example_refs(word);
    // Parallel resolution (mirrors `phrase_data_loader::load_phrase_details_batch_via`):
    // refs of one word often live in different chunks.
    let jobs = refs.iter().map(|r| async move {
        load_example_detail_via(provider, r.sentence_id())
            .await
            .map(|detail| WordExample {
                detail,
                start: r.start(),
                end: r.end(),
            })
    });
    join_all(jobs).await
}

#[cfg(test)]
#[path = "example_loader_tests.rs"]
mod tests;
