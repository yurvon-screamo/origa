//! Startup loading pipeline: critical resources with retry and
//! readiness tracking, the manifest phase, recovery planning, and
//! the retry/restart entry points the recovery banner calls.

use crate::loaders::{
    data_loader::{
        load_counters, load_grammar, load_kanji, load_kanji_components, load_vocabulary,
    },
    example_loader::load_examples,
    furigana_dict_loader::load_furigana_dict,
    jlpt_content_loader::load_jlpt_content,
    phrase_loader::load_phrases,
    pitch_audio_loader::load_pitch_audio,
};
use crate::repository::HybridUserRepository;
use crate::store::auth_store::AuthStore;
use crate::store::connectivity::ConnectivityStore;
use crate::store::offline_bundle_store::OfflineBundleStore;
use crate::utils::now_ms;
use futures::Future;
use leptos::prelude::*;
use leptos::task::spawn_local;
use origa::domain::OrigaError;

/// Whether a failed loader attempt deserves one more try (ADR-053):
/// a stalled neighbour (idle timeout) or a proven-unreachable CDN make
/// the retry pure latency — skip it. Transient errors (HTTP 5xx, an
/// immediate refusal on a live network) still retry once.
pub(super) fn should_retry_after_error(error: &OrigaError) -> bool {
    if crate::repository::cdn_provider::is_cdn_unreachable() {
        return false;
    }
    !crate::utils::net_timeout::is_idle_timeout(error)
        && !crate::repository::cdn_provider::CdnUnreachableError::is_match(error)
}

/// Critical resources of the startup pipeline (ADR-053): the app is
/// unusable without ALL of them, so a full failure renders the load
/// error screen while a partial one keeps the app open with what
/// loaded (product decision: never block on partial data).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CriticalResource {
    Vocabulary,
    Phrases,
    Kanji,
    Grammar,
    KanjiComponents,
}

pub const CRITICAL_RESOURCES: [CriticalResource; 5] = [
    CriticalResource::Vocabulary,
    CriticalResource::Phrases,
    CriticalResource::Kanji,
    CriticalResource::Grammar,
    CriticalResource::KanjiComponents,
];

/// Pure verdict: the load-error screen appears only when EVERY critical
/// resource failed (nothing to show); a partial success keeps the app
/// open with the loaded subset.
pub fn load_failure_verdict(critical_results: &[Result<(), OrigaError>; 5]) -> bool {
    critical_results.iter().all(Result::is_err)
}

/// Pure recovery plan for a PARTIAL critical failure: pauses in seconds
/// before each deferred restart of the pipeline. Empty when nothing
/// failed, and when everything failed — the load-error screen then has
/// its own Retry button (uwuwu#3080).
pub fn recovery_plan(critical_failed: &[bool]) -> Vec<u64> {
    let any_failed = critical_failed.iter().any(|failed| *failed);
    let all_failed = critical_failed.iter().all(|failed| *failed);
    if any_failed && !all_failed {
        vec![5, 15, 30, 60]
    } else {
        Vec::new()
    }
}

/// How one startup pipeline run concluded. `PartialFailure` carries the
/// recovery plan of the still missing critical dictionaries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PipelineOutcome {
    Complete,
    PartialFailure(Vec<u64>),
    FullFailure,
}

/// Pure retry plan: readiness flags of resources whose DOMAIN slot
/// never materialized (the loader failed) must be reset so the restart
/// actually re-runs them; successful loaders early-return on their
/// domain guard and stay untouched.
pub fn retry_plan(domain_loaded: &[bool; 5], readiness: &[bool; 5]) -> Vec<usize> {
    (0..CRITICAL_RESOURCES.len())
        .filter(|&i| !domain_loaded[i] && readiness[i])
        .collect()
}

pub(super) async fn load_with_retry<F, Fut>(loader: F, max_retries: usize) -> Result<(), OrigaError>
where
    F: Fn() -> Fut,
    Fut: Future<Output = Result<(), OrigaError>>,
{
    let mut attempt = 0;
    loop {
        match loader().await {
            Ok(()) => return Ok(()),
            Err(e) => {
                if attempt >= max_retries || !should_retry_after_error(&e) {
                    if attempt < max_retries {
                        tracing::info!("Skipping retry after stalled/unreachable error: {e}");
                    }
                    return Err(e);
                }
                tracing::info!("Retrying after error: {e}");
                attempt += 1;
            },
        }
    }
}

/// How a tracked loader's failure is logged. Full resources (vocabulary,
/// phrases, kanji, …) fail loudly; furigana and pitch are best-effort —
/// the app keeps working without them.
#[derive(Clone, Copy)]
pub(super) enum FailureSeverity {
    Error,
    Warn,
}

/// Runs one resource loader and flips its readiness flag the moment that
/// loader finishes — success or failure — instead of after the stage-wide
/// `join!` barrier, so the loading overlay reflects real per-resource
/// progress. The stage barriers themselves are preserved by the callers:
/// the loaders still run within their stage's `join!`, keeping the staged
/// memory plan (iOS jetsam) unchanged.
///
/// Known limitation (uwuwu#1454 round 4): the severity gate cannot
/// classify the error kind, so a non-network failure (a corrupted payload
/// surfacing as `Err`) while offline degrades to `warn!` — loaders that
/// can distinguish content bugs report them themselves (phrase batch,
/// JLPT parse and empty content, example cache).
pub(super) async fn tracked<F, Fut>(
    resource: &'static str,
    flag: RwSignal<bool>,
    severity: FailureSeverity,
    loader: F,
) -> Result<(), OrigaError>
where
    F: Fn() -> Fut,
    Fut: Future<Output = Result<(), OrigaError>>,
{
    let result = loader().await;
    match (&result, severity) {
        (Ok(()), _) => {},
        (Err(e), FailureSeverity::Warn) => tracing::warn!("Failed to load {resource}: {e}"),
        // Critical resources keep their severity gate: an offline start with
        // nothing cached fails all five tracked loads — expected
        // degradation (warn), while an online failure is an incident
        // (uwuwu#1454 network invariant; ADR-053 cache-first offline path
        // means cached starts never reach this branch at all).
        (Err(e), FailureSeverity::Error) => {
            crate::tracing_console::report_network_failure(&format!(
                "Failed to load {resource}: {e}"
            ));
        },
    }
    flag.set(true);
    result
}

/// Phase A of the startup pipeline: the cache-manifest check. When the
/// browser claims offline, a short HEAD probe settles the truth
/// (WKWebView lies about onLine in both directions): a live CDN still
/// gets its manifest validation (cache invalidation must keep working),
/// a dead one records the verdict and skips straight to the cache-first
/// stages (ADR-053).
async fn run_manifest_phase(connectivity: &ConnectivityStore) {
    let manifest_check_allowed = if connectivity.is_online.get_untracked() {
        true
    } else {
        crate::repository::cache_manager::probe_manifest_reachable().await
    };
    if manifest_check_allowed
        && let Err(e) = crate::repository::cache_manager::check_and_invalidate().await
    {
        tracing::warn!("Cache manifest check failed: {e}");
    }
}

pub fn start_dictionary_loading(
    auth_store: AuthStore,
    repository: HybridUserRepository,
    connectivity: ConnectivityStore,
    offline_store: OfflineBundleStore,
) {
    // Only the current generation may conclude the run — a stale run
    // resolving after a Retry must stay silent (ADR-053), and may not
    // schedule a recovery either.
    let generation = auth_store.load_generation.get_untracked();
    spawn_local(async move {
        let outcome =
            run_startup_pipeline(&auth_store, &repository, &connectivity, &offline_store).await;
        // The deferred recovery lives in the browser build only; the host
        // build has nobody to hand the outcome to.
        #[cfg(not(target_arch = "wasm32"))]
        let _ = (outcome, generation);
        #[cfg(target_arch = "wasm32")]
        if let PipelineOutcome::PartialFailure(plan) = outcome
            && auth_store.load_generation.get_untracked() == generation
        {
            crate::loaders::recovery::spawn_recovery_task(
                auth_store,
                repository,
                connectivity,
                offline_store,
                plan,
                generation,
            );
        }
    });
}

/// One startup pipeline run, stages A to E.
pub(crate) async fn run_startup_pipeline(
    auth_store: &AuthStore,
    repository: &HybridUserRepository,
    connectivity: &ConnectivityStore,
    offline_store: &OfflineBundleStore,
) -> PipelineOutcome {
    // Only the current generation may set terminal signals — a
    // stale run resolving after a Retry must stay silent (ADR-053).
    let generation = auth_store.load_generation.get_untracked();

    run_manifest_phase(connectivity).await;

    // Phase B: staged loading to minimize peak WASM linear memory.
    //
    // The iOS WKWebView process has a ~1.5 GB jetsam limit. Loading all
    // resources simultaneously via futures::join! caused ~27 concurrent
    // HTTP requests and ~144 MB of response bodies in the JS heap at once,
    // plus dictionary deflate-decompression and JSON parsing
    // — pushing peak memory past the limit and killing the process with an
    // OOM jetsam kill (not a Rust panic the hook can catch).
    //
    // Stages are ordered heaviest-first so the most memory-intensive work
    // happens while the JS heap is relatively empty. After each loader
    // returns, its raw bytes are consumed into static OnceLock structures
    // and the intermediate Vec/String buffers are dropped.
    //
    // Sizes (CDN, compressed):
    //   Stage 1 — vocab+phrases+furigana+pitch: ~91 MB text
    //   Stage 2 — kanji+grammar+kanji components: ~6 MB text
    //
    // The tokenizer dictionary (SudachiDict, ~344 MB raw) is NOT part of
    // the overlay anymore (#521): renders answer from the precompute
    // store, and content-creation paths gate on
    // `ensure_tokenizer_loaded`. It still loads in the background after
    // the light phases — after them, so its inflate never overlaps the
    // heavy stage above (iOS jetsam budget).

    // Stage 1: medium resources in parallel. Each readiness flag flips
    // as ITS loader finishes — the overlay counter no longer waits for
    // the whole stage before moving past "1 из 8".
    let (vocab_r, phrases_r, furigana_r, pitch_r) = futures::join!(
        tracked(
            "vocabulary",
            auth_store.is_vocabulary_loaded,
            FailureSeverity::Error,
            load_vocabulary,
        ),
        tracked(
            "phrases",
            auth_store.is_phrases_loaded,
            FailureSeverity::Error,
            load_phrases,
        ),
        tracked(
            "furigana",
            auth_store.is_furigana_loaded,
            FailureSeverity::Warn,
            load_furigana_dict,
        ),
        tracked(
            "pitch audio",
            auth_store.is_pitch_audio_loaded,
            FailureSeverity::Warn,
            load_pitch_audio,
        ),
    );
    // Failures are logged and flags flipped inside `tracked`; the
    // critical results feed the failure verdict below, the
    // best-effort ones are consumed here.
    let _ = (furigana_r, pitch_r);

    // Stage 2: light resources in parallel.
    let (kanji_r, grammar_r, components_r, counters_r) = futures::join!(
        tracked(
            "kanji",
            auth_store.is_kanji_loaded,
            FailureSeverity::Error,
            || load_with_retry(load_kanji, 1),
        ),
        tracked(
            "grammar",
            auth_store.is_grammar_loaded,
            FailureSeverity::Error,
            load_grammar,
        ),
        tracked(
            "kanji components",
            auth_store.is_kanji_components_loaded,
            FailureSeverity::Error,
            || load_with_retry(load_kanji_components, 1),
        ),
        // Счётные суффиксы — Warn: сбой загрузки не роняет критический
        // вердикт, приложение работает без counter-карт (issue #415).
        tracked(
            "counters",
            auth_store.is_counters_loaded,
            FailureSeverity::Warn,
            || load_with_retry(load_counters, 1),
        ),
    );
    // Счётчики не входят в критический вердикт (см. FailureSeverity::Warn).
    let _ = counters_r;

    // Full critical failure verdict (ADR-053): every critical
    // resource down and nothing cached to fall back on → the load
    // error screen. A partial failure keeps the app open with what
    // loaded. Only the current generation may conclude the run.
    let critical_results = [vocab_r, phrases_r, kanji_r, grammar_r, components_r];
    if load_failure_verdict(&critical_results) {
        if auth_store.load_generation.get_untracked() == generation {
            // Offline start with nothing cached lands here too — the
            // screen is correct UX, the Sentry event is not an incident
            // (uwuwu#1454 network invariant).
            crate::tracing_console::report_network_failure(
                "All critical resources failed — rendering the load error screen",
            );
            auth_store.load_failure.set(true);
            auth_store.recovery_pending.set(false);
        }
        return PipelineOutcome::FullFailure;
    }

    // A partial failure keeps the app open and schedules the deferred
    // recovery (uwuwu#3080); a successful restart clears the plan.
    let plan = recovery_plan(&critical_results.map(|result| result.is_err()));
    if auth_store.load_generation.get_untracked() == generation {
        auth_store.recovery_pending.set(!plan.is_empty());
    }

    // All startup writers of the user record run in sequence here;
    // see `loaders::startup_user_writers` for the invariant.
    crate::loaders::startup_user_writers::run_before_content(repository).await;

    // Background tokenizer warmup (#521): the dictionary left the
    // overlay, but content-creation flows (add word, set imports)
    // still need it — so the warmup starts HERE, in parallel with the
    // light phases below, and is typically ready by the time the
    // overlay lifts. Memory-wise this stays inside the iOS jetsam
    // budget: the heavy stage-1 barrier above has completed and
    // dropped its buffers; the remaining phases are light. Failures
    // are non-fatal — creation paths retry on demand via
    // `ensure_tokenizer_loaded`.
    spawn_local({
        let auth_store = auth_store.clone();
        async move {
            let warmup_started = now_ms();
            match crate::loaders::dictionary::ensure_tokenizer_loaded().await {
                Ok(()) => {
                    tracing::info!(
                        "📖 Tokenizer dictionary warmed up in the background ({:.2}s)",
                        (now_ms() - warmup_started) / 1000.0
                    );
                },
                Err(e) => tracing::warn!("Background tokenizer warmup failed: {e}"),
            }
            auth_store.is_dictionary_loaded.set(true);
        }
    });

    // Phase C: jlpt_content (depends on kanji + grammar). The loader
    // already reported its failures with the network invariant (parse
    // failures: one aggregated unconditional `error!` per process;
    // fetch failures: one aggregated severity-routed event per
    // attempt) — this line stays a debug breadcrumb, not a second
    // event on the same root.
    if let Err(e) = load_with_retry(load_jlpt_content, 1).await {
        tracing::debug!("Failed to load jlpt_content: {e}");
    }

    // Phase D: post-load data seeding (BEFORE signaling completion).
    // uwuwu #3447: kanji companion cards are gone — adding a kanji creates
    // the kanji card only; word reading is checked by deck words.
    crate::loaders::startup_user_writers::run_seeder(repository).await;

    // Phase D-2: examples index (the word page degrades to an empty
    // state when it is missing). The loader severity-routes the fetch
    // failure itself (uwuwu#1454: the index gates the whole examples
    // family — an online 404/broken deploy would otherwise kill
    // examples for the session with no event); this line stays a
    // debug breadcrumb, not a second report on the same root.
    if let Err(e) = load_examples().await {
        tracing::debug!("Failed to load examples index: {e}");
    }

    // Phase E: auto per-card pre-cache (background, only when online)
    if connectivity.is_online.get_untracked() {
        if let Some(user) = auth_store.user.get_untracked() {
            // Validate cache if marked as complete
            let cache_state = offline_store.card_cache_state.get_untracked();
            if cache_state == crate::store::offline_bundle_store::CardCacheState::Complete {
                const CARD_CACHE_MARKER_KEY: &str = "/__origa_card_cache_complete__";
                let is_cache_valid =
                    crate::repository::cdn_provider::is_cached(CARD_CACHE_MARKER_KEY).await;
                if !is_cache_valid {
                    tracing::warn!("Card cache marker not found, resetting to Idle");
                    offline_store.set_card_cache_state(
                        crate::store::offline_bundle_store::CardCacheState::Idle,
                    );
                }
            }

            let cards: Vec<origa::domain::StudyCard> = user
                .knowledge_set()
                .study_cards()
                .values()
                .cloned()
                .collect();

            if !cards.is_empty() {
                crate::loaders::card_precache_loader::start_card_precache(
                    cards,
                    offline_store.clone(),
                );
            }
        }
    }

    // Signal completion only after all migrations finish
    if auth_store.load_generation.get_untracked() == generation {
        auth_store.is_jlpt_content_loaded.set(true);
    }
    if plan.is_empty() {
        PipelineOutcome::Complete
    } else {
        PipelineOutcome::PartialFailure(plan)
    }
}

/// Whether each critical dictionary (in `CRITICAL_RESOURCES` order) is
/// installed in its domain slot.
fn critical_domain_loaded() -> [bool; 5] {
    [
        origa::dictionary::vocabulary::is_vocabulary_loaded(),
        origa::dictionary::phrase::is_phrases_loaded(),
        origa::dictionary::kanji::is_kanji_loaded(),
        origa::dictionary::grammar::is_grammar_loaded(),
        origa::dictionary::kanji_components::is_kanji_components_loaded(),
    ]
}

/// Resets the readiness flags of resources whose domain slot never
/// installed (failed loaders) so a Retry actually re-runs them; the
/// successful ones early-return on their domain guards. The final
/// JLPT flag always restarts — the new pipeline sets it again.
fn reset_failed_readiness(auth_store: &AuthStore) {
    let domain_loaded = critical_domain_loaded();
    let readiness = [
        auth_store.is_vocabulary_loaded.get_untracked(),
        auth_store.is_phrases_loaded.get_untracked(),
        auth_store.is_kanji_loaded.get_untracked(),
        auth_store.is_grammar_loaded.get_untracked(),
        auth_store.is_kanji_components_loaded.get_untracked(),
    ];

    for index in retry_plan(&domain_loaded, &readiness) {
        match CRITICAL_RESOURCES[index] {
            CriticalResource::Vocabulary => auth_store.is_vocabulary_loaded.set(false),
            CriticalResource::Phrases => auth_store.is_phrases_loaded.set(false),
            CriticalResource::Kanji => auth_store.is_kanji_loaded.set(false),
            CriticalResource::Grammar => auth_store.is_grammar_loaded.set(false),
            CriticalResource::KanjiComponents => auth_store.is_kanji_components_loaded.set(false),
        }
    }
    auth_store.is_jlpt_content_loaded.set(false);
}

/// Retry entry point (ADR-053): clears the failure, lifts the
/// unreachable verdict (Retry always tries the network — it never
/// trusts a stale probe), bumps the generation so the old run goes
/// silent, and restarts the pipeline. Idempotent by construction:
/// re-running a successful loader is a domain-guard early-return.
pub(crate) fn retry_load(
    auth_store: AuthStore,
    repository: HybridUserRepository,
    connectivity: ConnectivityStore,
    offline_store: OfflineBundleStore,
) {
    restart_load(&auth_store);
    start_dictionary_loading(auth_store, repository, connectivity, offline_store);
}

/// `retry_load` without the restart: the state a retry installs. Returns
/// the generation the coming run will carry.
pub(crate) fn restart_load(auth_store: &AuthStore) -> u64 {
    auth_store.load_failure.set(false);
    auth_store
        .load_generation
        .update(|generation| *generation += 1);
    crate::repository::cdn_provider::clear_cdn_unreachable();
    reset_failed_readiness(auth_store);
    auth_store.is_data_loading_started.set(true);
    auth_store.load_generation.get_untracked()
}
