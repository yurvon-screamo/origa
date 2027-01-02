//! Backfill of example meanings on the home page (uwuwu#3488): the cache
//! gap, the chunk fetch through a mock CDN, and the meaning patch. The
//! tests hold the crate-wide example-store lock: the detail cache is a
//! process global.

use std::cell::RefCell;

use futures::future::Future;
use origa::domain::{NativeLanguage, OrigaError};
use origa::traits::CdnProvider;

use super::super::dashboard_stats::RecentlyStudiedItem;
use super::{apply_cached_example_meanings, backfill_via, missing_example_sentence_ids};
use crate::loaders::example_loader::example_store_lock;

const CHUNK_JSON: &str =
    r#"[{"i":5000,"x":"海が深い。","ru":"Море глубокое.","en":"The sea is deep."}]"#;

/// Mock CDN: answers stubbed path prefixes, everything else is a network
/// error.
struct MockCdn {
    body: Option<&'static str>,
    fetches: RefCell<Vec<String>>,
}

impl CdnProvider for MockCdn {
    fn fetch_text(&self, path: &str) -> impl Future<Output = Result<String, OrigaError>> {
        self.fetches.borrow_mut().push(path.to_string());
        let hit = self
            .body
            .filter(|_| path.starts_with("examples/data/s0005"));
        async move {
            hit.map(str::to_string).ok_or(OrigaError::NetworkError {
                url: path.to_string(),
                reason: "not stubbed".to_string(),
            })
        }
    }

    fn fetch_bytes(&self, path: &str) -> impl Future<Output = Result<Vec<u8>, OrigaError>> {
        std::future::ready(Err(OrigaError::NetworkError {
            url: path.to_string(),
            reason: "no blobs in examples (JSON-only loader)".to_string(),
        }))
    }
}

fn item(word: &str, sentence_id: Option<u32>) -> RecentlyStudiedItem {
    RecentlyStudiedItem {
        card_id: word.to_string(),
        card_type: "vocabulary".to_string(),
        japanese: word.to_string(),
        meaning: String::new(),
        reading: None,
        short_description: None,
        example_sentence_id: sentence_id,
        example_word: None,
    }
}

fn reset() -> std::sync::MutexGuard<'static, ()> {
    let guard = example_store_lock();
    origa::dictionary::example::reset_example_data_for_test();
    guard
}

#[test]
fn missing_ids_cover_only_example_cards_without_cached_details() {
    let _guard = reset();
    origa::dictionary::example::cache_example_details(CHUNK_JSON).expect("chunk caches");

    let items = vec![
        item("深い", Some(5000)),
        item("首相", Some(2500)),
        item("首相", Some(2500)),
        item("図", None),
    ];

    let missing = missing_example_sentence_ids(&items);
    assert_eq!(
        missing,
        vec![2500],
        "cached and non-example cards are not loaded"
    );
}

#[test]
fn patch_fills_example_meanings_from_cache_and_leaves_other_cards() {
    let _guard = reset();
    let mut items = vec![item("首相", Some(2500)), item("図", None)];
    apply_cached_example_meanings(&mut items, &NativeLanguage::Russian);
    assert!(items[0].meaning.is_empty(), "nothing cached yet");

    origa::dictionary::example::cache_example_details(CHUNK_JSON).expect("chunk caches");
    items = vec![
        item("深い", Some(5000)),
        item("深い", Some(2500)),
        item("図", None),
    ];
    apply_cached_example_meanings(&mut items, &NativeLanguage::Russian);
    assert_eq!(items[0].meaning, "Море глубокое.");
    assert!(
        items[1].meaning.is_empty(),
        "details missing → stays hidden"
    );
    assert!(
        items[2].meaning.is_empty(),
        "non-example card is not touched"
    );
}

#[tokio::test]
#[expect(
    clippy::await_holding_lock,
    reason = "the std lock serializes tests over the process-global example stores; the awaited loads run on the test's single-threaded runtime, so no cross-task deadlock is possible"
)]
async fn backfill_loads_missing_chunks_and_counts_failures() {
    let _guard = reset();
    let cdn = MockCdn {
        body: Some(CHUNK_JSON),
        fetches: RefCell::new(Vec::new()),
    };

    let failed = backfill_via(&cdn, &[5000, 2500, 5000]).await;

    assert_eq!(failed, 1, "one chunk is not on the CDN");
    let fetches = cdn.fetches.borrow();
    assert_eq!(
        fetches.iter().filter(|p| p.contains("s0005")).count(),
        1,
        "the same chunk is fetched once"
    );
    let mut items = vec![item("深い", Some(5000))];
    apply_cached_example_meanings(&mut items, &NativeLanguage::Russian);
    assert_eq!(
        items[0].meaning, "Море глубокое.",
        "the landed chunk is applied"
    );
}
