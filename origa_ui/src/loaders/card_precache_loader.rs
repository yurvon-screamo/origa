use origa::dictionary::pitch_audio::get_audio_for_reading;
use origa::domain::{Card, JapaneseChar, StudyCard};

use leptos::prelude::{GetUntracked, Set};

use crate::loaders::card_precache_queue::{self, Tier};
use crate::loaders::example_loader::example_audio_path;
use crate::loaders::kanji_art_manifest::{ensure_kanji_art_manifest, kanji_art_exists};
use crate::loaders::kanji_bundle_store::{KanjiBundleType, is_level_loaded, load_bundle};
use crate::loaders::precache_loader::{DownloadResult, PreCacheProgress};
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
    card_resources(card.card())
}

fn card_resources(card: &Card) -> Vec<String> {
    match card {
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

/// The pre-cache plan (uwuwu#3486): every resource of the user's cards in
/// two tiers. Audio runs first — it is what a card on screen waits for;
/// per-file kanji SVG of vocabulary words run last — it is the bulk of
/// the request count and nothing on screen blocks on it.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct PrecacheResourcePlan {
    pub audio_tier: Vec<String>,
    pub svg_tier: Vec<String>,
}

fn push_unique(
    target: &mut Vec<String>,
    seen: &mut std::collections::HashSet<String>,
    path: String,
) {
    if seen.insert(path.clone()) {
        target.push(path);
    }
}

pub fn precache_resource_plan(cards: &[StudyCard]) -> PrecacheResourcePlan {
    let mut plan = PrecacheResourcePlan::default();
    let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
    for card in cards {
        for path in get_card_cdn_resources(card) {
            if path.starts_with("kanji_") {
                push_unique(&mut plan.svg_tier, &mut seen, path);
            } else {
                push_unique(&mut plan.audio_tier, &mut seen, path);
            }
        }
    }
    plan
}

/// Puts the resources of the lesson's cards (in lesson order) at the head
/// of the background queue.
pub fn prioritize_lesson_cards(cards: &[Card]) {
    let paths: Vec<String> = cards.iter().flat_map(card_resources).collect();
    card_precache_queue::prioritize_global(paths);
}

/// Settles a finished pre-cache run: the cache-state transition plus the
/// severity-routed report. The queue never fails — it tallies, so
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
/// the queue (best-effort; on-demand fetch covers the gaps) and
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

    let plan = precache_resource_plan(cards);
    let total = plan.audio_tier.len() + plan.svg_tier.len();
    tracing::info!(
        card_count = cards.len(),
        resource_count = total,
        "Pre-caching card resources"
    );

    // The queue runs at most 1–2 background requests at a time, audio tier
    // first; the lesson's cards are moved to the head by `prioritize`.
    let completed = std::rc::Rc::new(std::cell::Cell::new(0usize));
    let on_done = {
        let completed = completed.clone();
        move |path: &str| {
            let done = completed.get() + 1;
            completed.set(done);
            on_progress(PreCacheProgress {
                completed: done,
                total,
                current_file: path.to_string(),
            });
        }
    };
    let audio = card_precache_queue::enqueue_global_with_progress(
        plan.audio_tier,
        Tier::Audio,
        on_done.clone(),
    );
    let svg = card_precache_queue::enqueue_global_with_progress(plan.svg_tier, Tier::Svg, on_done);
    audio.finished().await;
    svg.finished().await;
    let (a_total, a_ok) = audio.result();
    let (s_total, s_ok) = svg.result();
    DownloadResult {
        total: a_total + s_total,
        succeeded: a_ok + s_ok,
    }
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

/// uwuwu#3486: the pre-cache plan is tiered, not alphabetical. A phrase
/// and a vocabulary card together must put the phrase audio before every
/// vocabulary kanji SVG — the alphabetical order of the old
/// `sort(); dedup()` put `phrases/audio` behind the whole `kanji_*` tail.
#[test]
fn precache_plan_puts_audio_before_every_svg() {
    use origa::domain::{ExampleCard, PhraseCard, Question, VocabularyCard};
    let _guard = crate::loaders::kanji_art_manifest::STATE_TEST_LOCK
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    // No manifest installed: the raw per-kanji paths.
    crate::loaders::kanji_art_manifest::reset_kanji_art_state();
    use ulid::Ulid;

    let word = |text: &str| Question::new(text.to_string()).expect("a valid question");
    let vocabulary = VocabularyCard::new_with_pos(word("日本語"), None, None);
    let cards = vec![
        StudyCard::new(Card::Vocabulary(vocabulary)),
        StudyCard::new(Card::Phrase(PhraseCard::new(Ulid::new()))),
        StudyCard::new(Card::Example(ExampleCard::new("猫", 12345))),
    ];
    let plan = precache_resource_plan(&cards);
    assert!(
        !plan.svg_tier.is_empty(),
        "vocabulary kanji yield SVG paths"
    );
    assert!(
        !plan.audio_tier.is_empty(),
        "phrase and example yield audio paths"
    );
    assert!(
        plan.audio_tier.iter().all(|p| !p.starts_with("kanji_")),
        "no SVG in the audio tier: {:?}",
        plan.audio_tier
    );
    assert!(
        plan.audio_tier
            .iter()
            .any(|p| p.starts_with("phrases/audio/")),
        "phrase audio is in the first tier: {:?}",
        plan.audio_tier
    );
    assert!(
        plan.svg_tier.iter().all(|p| p.starts_with("kanji_")),
        "the second tier is SVG only: {:?}",
        plan.svg_tier
    );
    crate::loaders::kanji_art_manifest::reset_kanji_art_state();
}

/// The plan deduplicates repeated cards: the same card twice yields each
/// resource once, order preserved (the old `sort(); dedup()` contract,
/// minus the sort).
#[test]
fn precache_plan_deduplicates_repeated_cards() {
    use origa::domain::PhraseCard;
    use ulid::Ulid;

    let id = Ulid::new();
    let cards = vec![
        StudyCard::new(Card::Phrase(PhraseCard::new(id))),
        StudyCard::new(Card::Phrase(PhraseCard::new(id))),
    ];
    let plan = precache_resource_plan(&cards);
    assert_eq!(
        plan.audio_tier,
        vec![format!("phrases/audio/{id}.opus")],
        "one entry per unique path"
    );
    assert!(plan.svg_tier.is_empty());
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
