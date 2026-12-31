use origa::dictionary::pitch_audio::get_audio_for_reading;
use origa::domain::{Card, JapaneseChar, StudyCard};

use leptos::prelude::{GetUntracked, Set};

use crate::loaders::example_loader::example_audio_path;
use crate::loaders::kanji_art_manifest::{ensure_kanji_art_manifest, kanji_art_exists};
use crate::loaders::kanji_bundle_store::{KanjiBundleType, is_level_loaded, load_bundle};
use crate::loaders::precache_loader::{DownloadResult, PreCacheProgress, batch_download};
use crate::ui_components::get_reading_from_text;

fn kata_to_hira(text: &str) -> String {
    text.chars()
        .map(|c| {
            if ('\u{30A1}'..='\u{30F6}').contains(&c) {
                char::from_u32(c as u32 - 0x60).unwrap_or(c)
            } else {
                c
            }
        })
        .collect()
}

/// Build CDN resource paths for a card's kanji SVGs.
///
/// If the kanji's JLPT bundle is already loaded in memory (via
/// kanji_bundle_store), the SVG is available without a CDN request —
/// return empty vec. Otherwise return the individual CDN paths as before
/// (backward compat with clients that don't have bundles on CDN yet).
fn kanji_svg_resources(kanji_text: &str, jlpt: Option<&str>) -> Vec<String> {
    // If a JLPT bundle is loaded for this level, skip CDN prefetch —
    // kanji_animation.rs will find the SVG in the in-memory store.
    if let Some(level) = jlpt {
        if is_level_loaded(level) {
            return vec![];
        }
    }

    // Fallback: individual CDN paths, filtered by the art manifest
    // (#540) — a kanji the CDN has no art for must produce no request at
    // all instead of a doomed 404. `None` (manifest not loaded/offline)
    // keeps the pre-manifest unfiltered behavior.
    kanji_text
        .chars()
        .filter(|c| c.is_kanji())
        .flat_map(|c| {
            let kanji_str = c.to_string();
            let encoded = urlencoding::encode(&kanji_str);
            [
                (
                    format!("kanji_animations/{encoded}.svg"),
                    kanji_art_exists(KanjiBundleType::Animations, c),
                ),
                (
                    format!("kanji_frames/{encoded}.svg"),
                    kanji_art_exists(KanjiBundleType::Frames, c),
                ),
            ]
        })
        .filter_map(|(path, exists)| match exists {
            Some(false) => None,
            _ => Some(path),
        })
        .collect()
}

fn vocabulary_resources(word: &str) -> Vec<String> {
    let mut resources = Vec::new();

    let reading = get_reading_from_text(word);
    let reading_hira = kata_to_hira(&reading);
    if let Some(entry) = get_audio_for_reading(word, &reading_hira) {
        resources.push(entry.cdn_path());
    }

    // Vocabulary kanji SVGs: no JLPT level known, always CDN fallback.
    // kanji_animation.rs will still check the in-memory store at render time.
    resources.extend(kanji_svg_resources(word, None));

    resources
}

fn phrase_resources(phrase_id: &ulid::Ulid) -> Vec<String> {
    vec![format!("phrases/audio/{phrase_id}.opus")]
}

fn get_card_cdn_resources(card: &StudyCard) -> Vec<String> {
    match card.card() {
        Card::Vocabulary(v) => vocabulary_resources(v.word().text()),
        Card::Phrase(p) => phrase_resources(p.phrase_id()),
        Card::Kanji(k) => kanji_svg_resources(k.kanji().text(), Some(&k.jlpt().to_string())),
        Card::Grammar(_) => vec![],
        // Пример (#528 v3): текст грузится лениво на показе, но
        // сгенерированное TTS-аудио прекешируем заранее — мгновенный
        // тап на play, как у фраз.
        Card::Example(e) => vec![example_audio_path(e.sentence_id())],
        // uwuwu#1038: клипы связок тоже TTS и тоже immutable — тот же
        // контракт мгновенного тапа. Ключ выводится из реестра чтений,
        // того же источника, что и ответ карточки (без нового индекса).
        Card::Counter(c) => {
            let suffix = c.suffix();
            origa::dictionary::counters::get_counter(suffix)
                .map(|entry| {
                    entry
                        .readings()
                        .iter()
                        .map(|r| {
                            origa::dictionary::counters::counter_audio_path(
                                suffix,
                                r.number(),
                                r.reading(),
                            )
                        })
                        .collect()
                })
                .unwrap_or_default()
        },
    }
}

pub fn start_card_precache(
    cards: Vec<StudyCard>,
    offline_store: crate::store::offline_bundle_store::OfflineBundleStore,
) {
    use crate::store::offline_bundle_store::CardCacheState;

    let current_state = offline_store.card_cache_state.get_untracked();
    if should_skip_precache(current_state) {
        tracing::info!(
            current_state = ?current_state,
            "Card pre-cache already in progress or complete, skipping re-trigger"
        );
        return;
    }

    tracing::info!(card_count = cards.len(), "Starting card pre-cache");
    offline_store.set_card_cache_state(CardCacheState::Running);
    let store_clone = offline_store.clone();

    leptos::task::spawn_local(async move {
        let result =
            precache_all_cards(&cards, move |p| store_clone.card_cache_progress.set(p)).await;
        settle_precache_outcome(result, &store_clone).await;
    });
}

/// Settles a finished pre-cache run: the cache-state transition plus the
/// severity-routed report. `batch_download` never fails — it tallies, so
/// outright failure is `succeeded == 0`: for an online user an incident
/// (the requested content is not there), offline it is expected
/// degradation (uwuwu#1454 network invariant). The session state returns
/// to Idle so the run can be retried; marking Complete with zero files
/// would poison the cache for the whole session. The marker is stored on
/// every finished attempt — it means the precache window is closed, not
/// that every clip is present; the marker is only consulted when the
/// state is Complete, so an Idle session still retries on startup
/// (uwuwu#1038 counter-audio E2E installs a 404 route and waits for the
/// marker). Partial runs keep the per-file `warn!`s from
/// `batch_download` (best-effort; on-demand fetch covers the gaps) and
/// settle as Complete.
async fn settle_precache_outcome(
    result: DownloadResult,
    store: &crate::store::offline_bundle_store::OfflineBundleStore,
) {
    let failed = result.total.saturating_sub(result.succeeded);
    if result.total > 0 && result.succeeded == 0 {
        crate::tracing_console::report_network_failure(&format!(
            "Card pre-cache failed outright ({}/{} files), returning to Idle",
            result.succeeded, result.total
        ));
        store.set_card_cache_state(crate::store::offline_bundle_store::CardCacheState::Idle);
        store_precache_marker().await;
        return;
    }
    tracing::info!(
        succeeded = result.succeeded,
        failed,
        total = result.total,
        "Card pre-cache complete"
    );
    store.set_card_cache_state(crate::store::offline_bundle_store::CardCacheState::Complete);
    store_precache_marker().await;
}

/// Stores the precache-completion marker on every settled attempt —
/// see [`settle_precache_outcome`] for the Idle/Complete contract.
async fn store_precache_marker() {
    if let Err(e) =
        crate::repository::cdn_provider::store_cache_marker("/__origa_card_cache_complete__", "ok")
            .await
    {
        tracing::warn!(error = ?e, "Failed to store card cache marker");
    }
}

/// A pre-cache run is only valid from `Idle`. `Running` means another run is
/// already in flight (must not be clobbered), and `Complete` means the cache
/// for this session is settled (must not be silently re-triggered by an
/// accidental reactive re-render).
fn should_skip_precache(state: crate::store::offline_bundle_store::CardCacheState) -> bool {
    use crate::store::offline_bundle_store::CardCacheState;
    state != CardCacheState::Idle
}

pub async fn precache_all_cards(
    cards: &[StudyCard],
    on_progress: impl Fn(PreCacheProgress) + Clone + 'static,
) -> DownloadResult {
    // The art manifest gates every kanji SVG path below (#540): await it
    // BEFORE building the resource lists, so kanji without CDN art
    // produce no doomed 404 requests. A failed fetch only disables the
    // filtering (pre-manifest behavior).
    if let Err(e) = ensure_kanji_art_manifest().await {
        tracing::warn!("Pre-cache proceeds without the kanji art manifest: {e:?}");
    }

    // Lazy-load kanji JLPT bundles for levels present in kanji cards.
    // This populates the in-memory kanji_bundle_store so that
    // kanji_svg_resources returns empty (no CDN per-file fetch needed).
    let jlpt_levels: std::collections::HashSet<String> = cards
        .iter()
        .filter_map(|c| match c.card() {
            Card::Kanji(k) => Some(k.jlpt().to_string()),
            _ => None,
        })
        .collect();

    for level in &jlpt_levels {
        if !is_level_loaded(level) {
            tracing::info!(level = %level, "Loading kanji JLPT bundle for precache");
            // Load both animations and frames
            if let Err(e) = load_bundle(KanjiBundleType::Animations, level).await {
                tracing::warn!(level = %level, error = ?e, "Failed to load kanji animations bundle");
            }
            if let Err(e) = load_bundle(KanjiBundleType::Frames, level).await {
                tracing::warn!(level = %level, error = ?e, "Failed to load kanji frames bundle");
            }
        }
    }

    let all_paths: Vec<String> = cards.iter().flat_map(get_card_cdn_resources).collect();

    let mut unique_paths = all_paths;
    unique_paths.sort();
    unique_paths.dedup();

    tracing::info!(
        card_count = cards.len(),
        resource_count = unique_paths.len(),
        "Pre-caching card resources"
    );

    batch_download(unique_paths, on_progress).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::offline_bundle_store::CardCacheState;

    #[test]
    fn should_skip_precache_is_false_for_idle() {
        assert!(!should_skip_precache(CardCacheState::Idle));
    }

    #[test]
    fn should_skip_precache_is_true_for_running() {
        assert!(should_skip_precache(CardCacheState::Running));
    }

    #[test]
    fn should_skip_precache_is_true_for_complete() {
        assert!(should_skip_precache(CardCacheState::Complete));
    }

    #[test]
    fn kata_to_hira_converts_standard_katakana() {
        assert_eq!(kata_to_hira("ヤク"), "やく");
        assert_eq!(kata_to_hira("ア"), "あ");
        assert_eq!(kata_to_hira("ン"), "ん");
    }

    #[test]
    fn kata_to_hira_preserves_hiragana() {
        assert_eq!(kata_to_hira("やく"), "やく");
    }

    #[test]
    fn kata_to_hira_preserves_other() {
        assert_eq!(kata_to_hira("hello"), "hello");
        assert_eq!(kata_to_hira("123"), "123");
    }

    #[test]
    fn kata_to_hira_empty() {
        assert_eq!(kata_to_hira(""), "");
    }

    #[test]
    fn kanji_svg_resources_extracts_kanji_chars() {
        let _guard = crate::loaders::kanji_art_manifest::STATE_TEST_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        // No manifest installed: the raw per-kanji path behavior.
        crate::loaders::kanji_art_manifest::reset_kanji_art_state();
        let resources = kanji_svg_resources("日本語", None);
        assert!(resources.contains(&"kanji_animations/%E6%97%A5.svg".to_string()));
        assert!(resources.contains(&"kanji_frames/%E6%97%A5.svg".to_string()));
        assert!(resources.contains(&"kanji_animations/%E6%9C%AC.svg".to_string()));
        assert!(resources.contains(&"kanji_frames/%E6%9C%AC.svg".to_string()));
        assert!(resources.contains(&"kanji_animations/%E8%AA%9E.svg".to_string()));
        assert!(resources.contains(&"kanji_frames/%E8%AA%9E.svg".to_string()));
    }

    #[test]
    fn kanji_svg_resources_drops_kanji_absent_from_the_art_manifest() {
        let _guard = crate::loaders::kanji_art_manifest::STATE_TEST_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        // Arrange: the manifest knows 日 but not 語 — 語 must produce no
        // doomed request paths (#540).
        crate::loaders::kanji_art_manifest::install_manifest_for_test(
            crate::loaders::kanji_art_manifest::KanjiArtManifest {
                frames: ['日'].into_iter().collect(),
                animations: ['日'].into_iter().collect(),
            },
        );

        // Act
        let resources = kanji_svg_resources("日本語", None);

        // Assert
        assert!(
            resources.contains(&"kanji_frames/%E6%97%A5.svg".to_string()),
            "listed kanji keeps its paths"
        );
        assert!(
            !resources.iter().any(|r| r.contains("%E8%AA%9E")),
            "unlisted kanji produces no paths"
        );
        crate::loaders::kanji_art_manifest::reset_kanji_art_state();
    }

    #[test]
    fn kanji_svg_resources_without_manifest_keeps_unfiltered_paths() {
        let _guard = crate::loaders::kanji_art_manifest::STATE_TEST_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        // Arrange: no manifest installed (offline first run / old CDN).
        crate::loaders::kanji_art_manifest::reset_kanji_art_state();

        // Act
        let resources = kanji_svg_resources("日本語", None);

        // Assert: pre-manifest behavior — every kanji yields both paths.
        assert_eq!(resources.len(), 6);
        crate::loaders::kanji_art_manifest::reset_kanji_art_state();
    }

    #[test]
    fn kanji_svg_resources_skips_hiragana() {
        let resources = kanji_svg_resources("ねこ", None);
        assert!(resources.is_empty());
    }

    #[test]
    fn kanji_svg_resources_skips_katakana() {
        let resources = kanji_svg_resources("ネコ", None);
        assert!(resources.is_empty());
    }
}

/// #528: example cards precache their generated TTS clip — the same
/// instant-on-play contract phrases have. The path must be the ONLY
/// resource (the sentence text itself loads lazily on card show).
#[test]
fn example_card_precaches_its_tts_clip() {
    use crate::loaders::example_loader::example_audio_path;
    use origa::domain::ExampleCard;

    let card = StudyCard::new(Card::Example(ExampleCard::new("猫", 12345)));
    assert_eq!(
        get_card_cdn_resources(&card),
        vec![example_audio_path(12345)]
    );
}

/// The cache-state transitions pinned live (uwuwu#1454 review round 2):
/// an outright failure returns to Idle (a retry is possible, the session
/// cache is not poisoned as Complete), a partial run settles Complete.
#[cfg(all(target_arch = "wasm32", test))]
mod wasm_tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)] // helpers of a WASM test module sit outside `#[test]` bodies
    use super::*;
    use crate::core::log_capture;
    use crate::core::tauri_mock::OnlineOverride;
    use crate::store::offline_bundle_store::{CardCacheState, OfflineBundleStore};
    use leptos::prelude::*;
    use wasm_bindgen_test::*;

    wasm_bindgen_test_configure!(run_in_browser);

    fn store_in_idle() -> OfflineBundleStore {
        let store = OfflineBundleStore::new();
        store.set_card_cache_state(CardCacheState::Idle);
        store
    }

    #[wasm_bindgen_test]
    async fn outright_failure_online_returns_to_idle_with_error() {
        init_leptos_executor();
        let _online = OnlineOverride::install(true);
        let _reachable = crate::core::tauri_mock::CdnReachableGuard::install();
        let store = store_in_idle();
        log_capture::install();
        log_capture::take_events();

        settle_precache_outcome(
            DownloadResult {
                total: 6,
                succeeded: 0,
            },
            &store,
        )
        .await;

        assert_eq!(
            store.card_cache_state.get_untracked(),
            CardCacheState::Idle,
            "a zero-success run must not settle as Complete"
        );
        let events = log_capture::take_events();
        assert!(
            events
                .iter()
                .any(|(level, m)| *level == tracing::Level::ERROR
                    && m.contains("Card pre-cache failed outright")),
            "online outright failure = incident, got {events:?}"
        );
    }

    #[wasm_bindgen_test]
    async fn outright_failure_offline_returns_to_idle_with_warn() {
        init_leptos_executor();
        let _offline = OnlineOverride::install(false);
        let store = store_in_idle();
        log_capture::install();
        log_capture::take_events();

        settle_precache_outcome(
            DownloadResult {
                total: 6,
                succeeded: 0,
            },
            &store,
        )
        .await;

        assert_eq!(store.card_cache_state.get_untracked(), CardCacheState::Idle);
        let events = log_capture::take_events();
        assert!(
            events
                .iter()
                .any(|(level, m)| *level == tracing::Level::WARN && m.contains("(offline)")),
            "offline outright failure = degradation, got {events:?}"
        );
    }

    #[wasm_bindgen_test]
    async fn marker_is_stored_on_every_settled_attempt() {
        // uwuwu#1454 review round 12: the marker is the precache-window
        // barrier for the #1038 counter-audio E2E, so it must be present
        // on BOTH outcomes — an outright failure (Idle) and a partial
        // success (Complete). Pinned at the transition level, not through
        // the E2E corpus (whose "all downloads failed" state is incidental).
        init_leptos_executor();
        let _online = OnlineOverride::install(true);
        let _reachable = crate::core::tauri_mock::CdnReachableGuard::install();
        let store = store_in_idle();
        const MARKER: &str = "/__origa_card_cache_complete__";
        crate::repository::cdn_provider::purge_entry(MARKER)
            .await
            .expect("marker purge before the Idle branch must succeed");

        settle_precache_outcome(
            DownloadResult {
                total: 6,
                succeeded: 0,
            },
            &store,
        )
        .await;
        assert_eq!(store.card_cache_state.get_untracked(), CardCacheState::Idle);
        assert!(
            crate::repository::cdn_provider::is_cached(MARKER).await,
            "outright failure closes the precache window: marker missing"
        );

        crate::repository::cdn_provider::purge_entry(MARKER)
            .await
            .expect("marker purge between the branches must succeed");
        settle_precache_outcome(
            DownloadResult {
                total: 6,
                succeeded: 3,
            },
            &store,
        )
        .await;
        assert_eq!(
            store.card_cache_state.get_untracked(),
            CardCacheState::Complete
        );
        assert!(
            crate::repository::cdn_provider::is_cached(MARKER).await,
            "partial success closes the precache window: marker missing"
        );
        crate::repository::cdn_provider::purge_entry(MARKER)
            .await
            .expect("marker purge cleanup must succeed");
    }

    #[wasm_bindgen_test]
    async fn partial_run_settles_complete() {
        init_leptos_executor();
        let _online = OnlineOverride::install(true);
        let _reachable = crate::core::tauri_mock::CdnReachableGuard::install();
        let store = store_in_idle();
        log_capture::install();
        log_capture::take_events();

        settle_precache_outcome(
            DownloadResult {
                total: 6,
                succeeded: 3,
            },
            &store,
        )
        .await;

        assert_eq!(
            store.card_cache_state.get_untracked(),
            CardCacheState::Complete,
            "a partial run keeps the useful cache and settles Complete"
        );
        let events = log_capture::take_events();
        assert!(
            events
                .iter()
                .all(|(level, _)| *level != tracing::Level::ERROR),
            "partial failure is best-effort: {events:?}"
        );
    }

    /// `settle_precache_outcome` creates signals through the store, and
    /// both branches await CDN storage (the marker write) — the executor
    /// a mount initializes is needed in each case (see
    /// review_request_wasm_tests for the same dependency).
    fn init_leptos_executor() {
        let wrapper = crate::test_support::create_wrapper();
        crate::test_support::mount_to_wrapper(&wrapper, move || {
            view! { <div data-testid="card-precache-test-mount"></div> }.into_any()
        });
    }
}

/// uwuwu#1038: counter bindings get the same instant-on-play precache as
/// phrases and examples — every reading of the card's suffix maps to its
/// immutable clip, with the key derived by the shared contract.
#[test]
fn counter_card_precaches_every_binding_clip() {
    use origa::dictionary::counters::{counter_audio_path, init_minimal_counters};
    use origa::domain::CounterCard;

    init_minimal_counters();
    let card = StudyCard::new(Card::Counter(CounterCard::new("本")));
    let resources = get_card_cdn_resources(&card);
    let expected: Vec<String> = [1_u8, 2, 3, 0]
        .iter()
        .map(|number| {
            counter_audio_path(
                "本",
                *number,
                origa::dictionary::counters::get_counter("本")
                    .unwrap()
                    .reading_for(*number)
                    .unwrap(),
            )
        })
        .collect();
    assert_eq!(resources, expected);
    assert!(resources.iter().all(|p| p.starts_with("counters/audio/")));
    assert!(
        resources.contains(&"counters/audio/0000000000PDGQF71X2WG9STTS.opus".to_string()),
        "本 × 1 keeps the generator's exact key"
    );
}
