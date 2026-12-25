use crate::i18n::t;
use crate::loaders::{
    data_loader::{load_counters, load_grammar, load_kanji, load_radicals, load_vocabulary},
    example_loader::load_examples,
    furigana_dict_loader::load_furigana_dict,
    jlpt_content_loader::load_jlpt_content,
    loading_message::{
        LOADING_RESOURCES_TOTAL, LoadingFlags, format_loading_message, loading_message_state,
    },
    phrase_loader::load_phrases,
    pitch_audio_loader::load_pitch_audio,
};
use crate::pages::shared::{
    LoadErrorScreen, ResourceDownloadConsent, is_resource_download_consented,
};
use crate::pages::{
    Counters, CountersDetail, Examples, Grammar, GrammarDetail, Home, Kanji, KanjiDetail, Lesson,
    Login, Onboarding, Phrases, Profile, Sets, WordDetail, Words,
};
use crate::store::auth_store::AuthStore;
use crate::store::connectivity::ConnectivityStore;
use crate::store::offline_bundle_store::OfflineBundleStore;
use crate::ui_components::{
    BottomTabBar, Button, ButtonSize, LoadingOverlay, Sidebar, bottom_nav_visible_for,
    is_nav_hidden_path,
};
use crate::utils::now_ms;
use futures::Future;
use leptos::prelude::*;
use leptos::task::spawn_local;
use leptos_router::components::*;
use leptos_router::hooks::use_location;
use leptos_router::path;
use origa::domain::{OrigaError, User};
use origa::traits::UserRepository;

use crate::repository::HybridUserRepository;

/// Whether a failed loader attempt deserves one more try (ADR-053):
/// a stalled neighbour (idle timeout) or a proven-unreachable CDN make
/// the retry pure latency — skip it. Transient errors (HTTP 5xx, an
/// immediate refusal on a live network) still retry once.
fn should_retry_after_error(error: &OrigaError) -> bool {
    if crate::repository::cdn_provider::is_cdn_unreachable() {
        return false;
    }
    !crate::utils::net_timeout::is_idle_timeout(error)
        && !crate::repository::cdn_provider::CdnUnreachableError::is_match(error)
}

/// Bottom padding strategy of the shell `<main>`: where the bottom tab bar
/// is on screen the shell reserves the bar's clearance (`app-main-with-nav`,
/// #845) — the bar already carries the device inset as its own padding.
/// Where the bar is hidden (lesson/onboarding fullscreen flows, the login
/// shell) nothing reserves the bottom, and the edge-to-edge WebView draws
/// content to the physical bottom edge — the last controls slide under the
/// translucent Android system nav bar on 3-button devices. There the device
/// inset is reserved directly (`pb-safe-b` = env(safe-area-inset-bottom));
/// on desktop the inset is 0, so the reserve is a no-op there.
///
/// The predicate is path/auth-based; CSS owns one width branch: at ≥1024px
/// the bar is `lg:hidden`, so `.app-main-with-nav` substitutes the device
/// inset for the bar clearance (see `input.css`). The wide layout therefore
/// reserves the system zone even while the predicate reports the bar visible.
///
/// Return contract: a class-list **suffix** with a LEADING SPACE (`" …"`),
/// meant to be concatenated into `main_class`'s format string right after
/// the base classes — never a standalone value (the leading space would
/// leak into a bare class attribute). The tests assert the exact strings.
pub fn main_bottom_pad_for(is_authenticated: bool, path: &str) -> &'static str {
    if bottom_nav_visible_for(is_authenticated, path) {
        " app-main-with-nav"
    } else {
        " pb-safe-b"
    }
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
    Radicals,
}

pub const CRITICAL_RESOURCES: [CriticalResource; 5] = [
    CriticalResource::Vocabulary,
    CriticalResource::Phrases,
    CriticalResource::Kanji,
    CriticalResource::Grammar,
    CriticalResource::Radicals,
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
pub fn recovery_plan(critical_failed: &[bool; 5]) -> Vec<u64> {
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

/// Whether the recovery banner is on screen: a pending plan, the app
/// itself open (no loading overlay of a retry in flight) and no
/// load-error screen (it carries its own Retry button).
pub fn recovery_banner_visible(
    recovery_pending: bool,
    all_data_loaded: bool,
    load_failure: bool,
) -> bool {
    recovery_pending && all_data_loaded && !load_failure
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

async fn load_with_retry<F, Fut>(loader: F, max_retries: usize) -> Result<(), OrigaError>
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
enum FailureSeverity {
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
async fn tracked<F, Fut>(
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
    //   Stage 2 — kanji+grammar+radicals: ~4 MB text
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
    let (kanji_r, grammar_r, radicals_r, counters_r) = futures::join!(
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
            "radicals",
            auth_store.is_radicals_loaded,
            FailureSeverity::Error,
            || load_with_retry(load_radicals, 1),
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
    let critical_results = [vocab_r, phrases_r, kanji_r, grammar_r, radicals_r];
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
    let critical_failed = critical_results
        .iter()
        .map(Result::is_err)
        .collect::<Vec<_>>();
    let plan = recovery_plan(critical_failed.as_slice().try_into().expect("five results"));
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
    // Стартовая миграция компаньонов кандзи удалена: guard от
    // removed-слов живёт в
    // KnowledgeSet::create_companion_vocab_cards, досоздание компаньонов
    // выполняют пайплайны добавления кандзи (онбординг/sets/ручное).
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
        origa::dictionary::radical::is_radicals_loaded(),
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
        auth_store.is_radicals_loaded.get_untracked(),
    ];

    for index in retry_plan(&domain_loaded, &readiness) {
        match CRITICAL_RESOURCES[index] {
            CriticalResource::Vocabulary => auth_store.is_vocabulary_loaded.set(false),
            CriticalResource::Phrases => auth_store.is_phrases_loaded.set(false),
            CriticalResource::Kanji => auth_store.is_kanji_loaded.set(false),
            CriticalResource::Grammar => auth_store.is_grammar_loaded.set(false),
            CriticalResource::Radicals => auth_store.is_radicals_loaded.set(false),
        }
    }
    auth_store.is_jlpt_content_loaded.set(false);
}

/// Retry entry point (ADR-053): clears the failure, lifts the
/// unreachable verdict (Retry always tries the network — it never
/// trusts a stale probe), bumps the generation so the old run goes
/// silent, and restarts the pipeline. Idempotent by construction:
/// re-running a successful loader is a domain-guard early-return.
fn retry_load(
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

/// Partial startup failure (uwuwu#3080): some dictionaries are missing
/// and a deferred recovery is scheduled or exhausted. Rendered in the
/// routes shell, once per app; hidden while a retry shows the loading
/// overlay or the load-error screen is up.
#[component]
pub fn RecoveryBanner() -> impl IntoView {
    let i18n = crate::i18n::use_i18n();
    let auth_store = use_context::<AuthStore>().expect("AuthStore not provided");
    let repository =
        use_context::<HybridUserRepository>().expect("repository context not provided");
    let connectivity = use_context::<ConnectivityStore>().expect("ConnectivityStore not provided");
    let offline_bundle =
        use_context::<OfflineBundleStore>().expect("OfflineBundleStore not provided");

    let visible = {
        let auth_store = auth_store.clone();
        let _ = repository.clone();
        let _ = connectivity.clone();
        let _ = offline_bundle.clone();
        Signal::derive(move || {
            let all_data_loaded = auth_store.is_all_data_loaded().get();
            recovery_banner_visible(
                auth_store.recovery_pending.get_untracked(),
                all_data_loaded,
                auth_store.load_failure.get_untracked(),
            )
        })
    };

    // The retry closures own their stores: `Show` re-runs its children.
    let (auth_store, repository, connectivity, offline_bundle) = (
        auth_store.clone(),
        repository.clone(),
        connectivity.clone(),
        offline_bundle.clone(),
    );
    // The retry closure owns its stores: `Show` keeps it behind `Fn`.
    let auth_store_for_retry = auth_store.clone();
    let repository_for_retry = repository.clone();
    let connectivity_for_retry = connectivity.clone();
    let offline_bundle_for_retry = offline_bundle.clone();
    view! {
        <Show when=move || visible.get()>
            <div
                class="flex flex-wrap items-center justify-center gap-x-3 gap-y-1 px-4 pt-2 bg-[var(--warning)] text-[var(--bg-paper)] text-label"
                role="status"
                aria-live="polite"
                data-testid="recovery-banner"
            >
                <span>{t!(i18n, ui.recovery_banner.text)}</span>
                <Button
                    size=ButtonSize::Small
                    test_id="recovery-banner-retry"
                    on_click=Callback::new({
                        let auth_store = auth_store_for_retry.clone();
                        let repository = repository_for_retry.clone();
                        let connectivity = connectivity_for_retry.clone();
                        let offline_bundle = offline_bundle_for_retry.clone();
                        move |_| {
                            retry_load(
                                auth_store.clone(),
                                repository.clone(),
                                connectivity.clone(),
                                offline_bundle.clone(),
                            )
                        }
                    })
                >
                    {t!(i18n, ui.recovery_banner.retry)}
                </Button>
            </div>
        </Show>
    }
}

#[component]
pub fn ProtectedRoute(children: ChildrenFn) -> impl IntoView {
    let auth_store = use_context::<AuthStore>().expect("AuthStore not provided");

    let is_authenticated = auth_store.is_authenticated();
    let is_all_data_loaded = auth_store.is_all_data_loaded();
    let is_checking = auth_store.is_checking_session;

    // Guideline 4.2.3(ii) consent gate: the mandatory ~145 MB resource fetch
    // only starts after the user approves it on the consent screen. Both
    // trigger points are gated — this effect (auto-start) and the view branch
    // below (consent screen vs loading overlay).
    let download_consented = RwSignal::new(is_resource_download_consented());

    let repository =
        use_context::<HybridUserRepository>().expect("repository context not provided");
    let connectivity = use_context::<ConnectivityStore>().expect("ConnectivityStore not provided");
    let offline_bundle =
        use_context::<OfflineBundleStore>().expect("OfflineBundleStore not provided");

    Effect::new({
        let auth_store = auth_store.clone();
        let repository = repository.clone();
        let connectivity = connectivity.clone();
        let offline_bundle = offline_bundle.clone();
        move |_| {
            if !download_consented.get() {
                return;
            }
            if !is_checking.get()
                && is_authenticated.get()
                && !is_all_data_loaded.get()
                && !auth_store.is_data_loading_started.get()
            {
                auth_store.is_data_loading_started.set(true);
                start_dictionary_loading(
                    auth_store.clone(),
                    repository.clone(),
                    connectivity.clone(),
                    offline_bundle.clone(),
                );
            }
        }
    });

    move || {
        // Pre-existing login-swallowed-error fix (surfaced by the
        // offline specs): while a login submit is in flight the
        // NOT-authenticated branch must keep <Login/> mounted — routing
        // it through the overlay unmounts the form and its server_error
        // signal, so the failure arrived as a silently collapsed form.
        // The overlay still covers authenticated syncing (onboarding,
        // sync checkpoints) and session checks as before.
        let session_checking_or_authenticated_sync = auth_store.is_checking_session.get()
            || (is_authenticated.get() && auth_store.is_syncing.get());
        if session_checking_or_authenticated_sync {
            let loading_msg: Signal<String> = Signal::derive(move || {
                crate::i18n::use_i18n()
                    .get_keys()
                    .common()
                    .loading()
                    .inner()
                    .to_string()
            });
            view! {
                <LoadingOverlay message=loading_msg />
            }
            .into_any()
        } else if is_authenticated.get() && !is_all_data_loaded.get() && !download_consented.get() {
            let auth_store_for_start = auth_store.clone();
            let repository_for_start = repository.clone();
            let connectivity_for_start = connectivity.clone();
            let offline_bundle_for_start = offline_bundle.clone();
            view! {
                <ResourceDownloadConsent
                    on_start=move |_| {
                        // The consent screen persists the approval (its click
                        // handler) and hands off to the standard loading
                        // overlay. `is_data_loading_started` is set first so
                        // the auto-start effect (reacting to the consent flip)
                        // does not launch a second fetch.
                        auth_store_for_start.is_data_loading_started.set(true);
                        download_consented.set(true);
                        start_dictionary_loading(
                            auth_store_for_start.clone(),
                            repository_for_start.clone(),
                            connectivity_for_start.clone(),
                            offline_bundle_for_start.clone(),
                        );
                    }
                />
            }
            .into_any()
        } else if is_authenticated.get() && auth_store.load_failure.get() {
            // R3-L1: the failure branch outranks the readiness check —
            // after a full failure every readiness flag is also true
            // (tracked flips them on errors), so ordering here decides
            // between the error screen and a hollow "successful" open.
            let auth_store_for_retry = auth_store.clone();
            let repository_for_retry = repository.clone();
            let connectivity_for_retry = connectivity.clone();
            let offline_bundle_for_retry = offline_bundle.clone();
            view! {
                <LoadErrorScreen
                    on_retry=Callback::new(move |_| {
                        retry_load(
                            auth_store_for_retry.clone(),
                            repository_for_retry.clone(),
                            connectivity_for_retry.clone(),
                            offline_bundle_for_retry.clone(),
                        );
                    })
                />
            }
            .into_any()
        } else if is_authenticated.get() && !is_all_data_loaded.get() && download_consented.get() {
            let store = auth_store.clone();
            let loading_msg: Signal<String> = Signal::derive(move || {
                let i18n = crate::i18n::use_i18n();
                let flags = LoadingFlags {
                    vocabulary: store.is_vocabulary_loaded.get(),
                    kanji: store.is_kanji_loaded.get(),
                    grammar: store.is_grammar_loaded.get(),
                    radicals: store.is_radicals_loaded.get(),
                    phrases: store.is_phrases_loaded.get(),
                    pitch_audio: store.is_pitch_audio_loaded.get(),
                    furigana: store.is_furigana_loaded.get(),
                    jlpt_content: store.is_jlpt_content_loaded.get(),
                };
                let state = loading_message_state(&flags);
                let fetching_template = i18n
                    .get_keys()
                    .ui()
                    .loading_fetching_progress()
                    .inner()
                    .to_string();
                let finalizing_template = i18n
                    .get_keys()
                    .ui()
                    .loading_finalizing_progress()
                    .inner()
                    .to_string();
                format_loading_message(state, &fetching_template, &finalizing_template)
            });
            // Progress bar mirrors the "X of Y" message (Guideline 4.2.3(ii)).
            let progress: Signal<Option<(u32, u32)>> = Signal::derive(move || {
                let completed = [
                    store.is_vocabulary_loaded.get(),
                    store.is_kanji_loaded.get(),
                    store.is_grammar_loaded.get(),
                    store.is_radicals_loaded.get(),
                    store.is_phrases_loaded.get(),
                    store.is_pitch_audio_loaded.get(),
                    store.is_furigana_loaded.get(),
                    store.is_jlpt_content_loaded.get(),
                ]
                .into_iter()
                .filter(|loaded| *loaded)
                .count() as u32;
                Some((completed, LOADING_RESOURCES_TOTAL as u32))
            });
            view! {
                <LoadingOverlay
                    message=loading_msg
                    progress
                    test_id="app-loading-overlay"
                />
            }
            .into_any()
        } else if is_authenticated.get() {
            children().into_any()
        } else {
            view! { <Login/> }.into_any()
        }
    }
}

#[component]
pub fn AppRoutes() -> impl IntoView {
    // External share intake (IN-2/IN-3): listens for host share events
    // and polls the cold-start pending slot. No-op in the web build.
    crate::core::share_intake::start_share_intake();
    crate::core::shortcut_links::start_shortcut_listener();
    // CI selftest probes (Android smoke feature step, task
    // 20261104060604): dormant outside Android.
    crate::core::selftest::start_selftest_listener();

    // Capability matrix (P-1): detect and report degradations to Sentry.
    leptos::task::spawn_local(async move {
        let caps = crate::core::capabilities::CaptureCapabilities::detect().await;
        tracing::info!(
            platform = %caps.platform,
            mic = caps.live_microphone,
            ocr = caps.native_ocr,
            picker = caps.native_picker,
            "capture capabilities"
        );
    });

    // Navigate to /words when a share arrives while the user is elsewhere
    // (the protected route redirects to login when unauthenticated — the
    // payload stays parked until the first authenticated visit).
    {
        let navigate = leptos_router::hooks::use_navigate();
        leptos::task::spawn_local(async move {
            loop {
                gloo_timers::future::TimeoutFuture::new(500).await;
                // Shortcut deep-link: navigate to /words (the consume
                // loop on the Words page opens the drawer on the target tab).
                if crate::core::shortcut_links::has_shortcut_tab() {
                    let pathname = leptos::prelude::document()
                        .location()
                        .and_then(|loc| loc.pathname().ok())
                        .unwrap_or_default();
                    let is_public =
                        pathname.starts_with("/login") || pathname.starts_with("/onboarding");
                    if !is_public && !pathname.starts_with("/words") {
                        navigate("/words", Default::default());
                    }
                }
                if crate::core::share_intake::has_pending_share() {
                    let pathname = leptos::prelude::document()
                        .location()
                        .and_then(|loc| loc.pathname().ok())
                        .unwrap_or_default();
                    // Public routes mean the user is unauthenticated —
                    // navigating to /words would fight the ProtectedRoute
                    // guard and reset the login form every tick. The
                    // payload stays parked until the user authenticates.
                    let is_public =
                        pathname.starts_with("/login") || pathname.starts_with("/onboarding");
                    if !is_public && !pathname.starts_with("/words") {
                        navigate("/words", Default::default());
                    }
                }
            }
        });
    }

    let auth_store = use_context::<AuthStore>().expect("AuthStore not provided");
    let repository = auth_store.repository().clone();
    let current_user: RwSignal<Option<User>> = RwSignal::new(None);
    let location = use_location();

    Effect::new({
        let repository = repository.clone();
        let auth_store_for_effect = auth_store.clone();
        move |_| {
            let _ = auth_store_for_effect.is_authenticated().get();
            let repository = repository.clone();
            spawn_local(async move {
                if let Ok(Some(user)) = repository.get_current_user().await {
                    current_user.set(Some(user));
                }
            });
        }
    });

    // One Memo per mount — `is_authenticated()` constructs a fresh Memo on
    // every call, which inside a Signal::derive would mean a new Memo per
    // recompute.
    let is_authenticated = auth_store.is_authenticated();

    let sidebar_visible = Signal::derive(move || {
        let path = location.pathname.get();
        let has_user = current_user.with(|u| u.is_some());
        is_authenticated.get() && !is_nav_hidden_path(&path) && has_user
    });

    // The bottom-tab clearance follows the BAR's visibility (auth + path),
    // not the sidebar's (which also requires the loaded user): the bar is
    // shown right after login, so the reserve must appear with it — a
    // fixed 80px under a 60px+inset bar left page content underneath (#845).
    let main_class = move || {
        let nav_pad = main_bottom_pad_for(is_authenticated.get(), &location.pathname.get());
        // Non-sidebar <main> is a flex column so pages can fill the shell via flex-1
        // (e.g., lesson card centering). See ADR-027; height + safe-area stay on the shell.
        if sidebar_visible.get() {
            format!("paper-texture main-with-sidebar pt-safe-t-half{nav_pad}")
        } else {
            format!("paper-texture pt-safe-t-half min-h-[100dvh] flex flex-col{nav_pad}")
        }
    };

    view! {
        <Show when=move || sidebar_visible.get()>
            <Sidebar current_user test_id="sidebar" />
        </Show>
        <main class=main_class data-testid="app-main">
            <RecoveryBanner />
            <Routes fallback=|| view! { <Login/> }>
                <Route path=path!("/") view=|| view! { <ProtectedRoute><Home/></ProtectedRoute> } />
                <Route path=path!("login") view=Login />
                <Route path=path!("onboarding") view=|| view! { <ProtectedRoute><Onboarding/></ProtectedRoute> } />
                <Route path=path!("home") view=|| view! { <ProtectedRoute><Home/></ProtectedRoute> } />
                <Route path=path!("profile") view=|| view! { <ProtectedRoute><Profile/></ProtectedRoute> } />
                <Route path=path!("words") view=|| view! { <ProtectedRoute><Words/></ProtectedRoute> } />
                <Route path=path!("words/:word") view=|| view! { <ProtectedRoute><WordDetail/></ProtectedRoute> } />
                <Route path=path!("grammar/:id") view=|| view! { <ProtectedRoute><GrammarDetail/></ProtectedRoute> } />
                <Route path=path!("grammar") view=|| view! { <ProtectedRoute><Grammar/></ProtectedRoute> } />
                <Route path=path!("phrases") view=|| view! { <ProtectedRoute><Phrases/></ProtectedRoute> } />
                <Route path=path!("examples") view=|| view! { <ProtectedRoute><Examples/></ProtectedRoute> } />
                <Route path=path!("counters/:id") view=|| view! { <ProtectedRoute><CountersDetail/></ProtectedRoute> } />
                <Route path=path!("counters") view=|| view! { <ProtectedRoute><Counters/></ProtectedRoute> } />
                <Route path=path!("kanji/:id") view=|| view! { <ProtectedRoute><KanjiDetail/></ProtectedRoute> } />
                <Route path=path!("kanji") view=|| view! { <ProtectedRoute><Kanji/></ProtectedRoute> } />
                <Route path=path!("lesson") view=|| view! { <ProtectedRoute><Lesson/></ProtectedRoute> } />
                <Route path=path!("sets") view=|| view! { <ProtectedRoute><Sets/></ProtectedRoute> } />
            </Routes>
            <BottomTabBar test_id="bottom-tab" />
        </main>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bottom_pad_reserves_tab_bar_clearance_where_the_bar_is_visible() {
        // Arrange: authenticated shell on a regular (nav-bar) route.
        // Act
        let with_bar = main_bottom_pad_for(true, "/home");
        let with_bar_subroute = main_bottom_pad_for(true, "/words/ペン");

        // Assert: the shell reserves the bar's clearance (#845), the bar
        // itself already carries the device inset as padding.
        assert_eq!(with_bar, " app-main-with-nav");
        assert_eq!(with_bar_subroute, " app-main-with-nav");
    }

    #[test]
    fn bottom_pad_reserves_the_device_inset_where_the_bar_is_hidden() {
        // Arrange: fullscreen flows hide the bar, so the edge-to-edge
        // WebView needs the bottom inset reserved directly — otherwise the
        // last controls slide under the translucent Android system nav
        // (Samsung 3-button).
        // Act
        let lesson = main_bottom_pad_for(true, "/lesson");
        let onboarding = main_bottom_pad_for(true, "/onboarding");

        // Assert
        assert_eq!(lesson, " pb-safe-b");
        assert_eq!(onboarding, " pb-safe-b");
    }

    #[test]
    fn bottom_pad_reserves_the_device_inset_when_unauthenticated() {
        // Arrange: login hides the bar too (no session → no bar).
        // Act
        let login = main_bottom_pad_for(false, "/login");
        let home_unauth = main_bottom_pad_for(false, "/home");

        // Assert
        assert_eq!(login, " pb-safe-b");
        assert_eq!(home_unauth, " pb-safe-b");
    }

    async fn succeeding_loader() -> Result<(), OrigaError> {
        Ok(())
    }

    async fn failing_loader() -> Result<(), OrigaError> {
        Err(OrigaError::TokenizerError {
            reason: "tracked loader probe".to_string(),
        })
    }

    #[test]
    fn tracked_success_sets_the_readiness_flag() {
        // Arrange: signals live in the reactive arena — create, run and
        // assert inside one Owner scope (the project's signal-test
        // pattern), so the tests behave identically with and without the
        // `sandboxed-arenas` feature unification.
        Owner::new().with(|| {
            let flag = RwSignal::new(false);

            // Act
            let result = futures::executor::block_on(tracked(
                "probe",
                flag,
                FailureSeverity::Warn,
                succeeding_loader,
            ));

            // Assert
            assert!(result.is_ok());
            assert!(flag.get_untracked());
        });
    }

    #[test]
    fn tracked_failure_sets_the_flag_and_propagates_the_error() {
        // Arrange
        Owner::new().with(|| {
            let flag = RwSignal::new(false);

            // Act
            let result = futures::executor::block_on(tracked(
                "probe",
                flag,
                FailureSeverity::Error,
                failing_loader,
            ));

            // Assert: readiness must be signalled even on failure — the
            // overlay counter may not stall on a resource that will never
            // load.
            assert!(result.is_err());
            assert!(flag.get_untracked());
        });
    }

    #[test]
    fn retry_policy_skips_stalled_and_unreachable_failures() {
        use crate::repository::cdn_provider::{clear_cdn_unreachable, mark_cdn_unreachable};

        // This test mutates the process-global unreachable flag. It is
        // the ONLY native test allowed to do so — a second one would
        // race under parallel `cargo test`. Keep the mark/clear bracket
        // tight if you extend it.
        // Transient failures on a live network still retry.
        let http_500 = OrigaError::NetworkError {
            url: "probe".to_string(),
            reason: "HTTP 500".to_string(),
        };
        assert!(should_retry_after_error(&http_500));

        // An idle-timeout stall never retries: the neighbour already
        // proved the network dead (ADR-053, R3-C1).
        let stalled = OrigaError::NetworkError {
            url: "probe".to_string(),
            reason: "idle timeout after 10000 ms without data".to_string(),
        };
        assert!(!should_retry_after_error(&stalled));

        // An instant refusal produced under the unreachable verdict
        // never retries either.
        let refused = OrigaError::NetworkError {
            url: "probe".to_string(),
            reason: "cdn unreachable: skipping request after probe verdict".to_string(),
        };
        assert!(!should_retry_after_error(&refused));

        // A proven-unreachable CDN makes any failure terminal for now.
        mark_cdn_unreachable("test");
        assert!(!should_retry_after_error(&http_500));
        clear_cdn_unreachable();
    }

    fn network_fail() -> OrigaError {
        OrigaError::NetworkError {
            url: "probe".to_string(),
            reason: "Failed to fetch".to_string(),
        }
    }

    #[test]
    fn full_critical_failure_demands_the_error_screen() {
        let all_failed = [
            Err(network_fail()),
            Err(network_fail()),
            Err(network_fail()),
            Err(network_fail()),
            Err(network_fail()),
        ];
        assert!(load_failure_verdict(&all_failed));
    }

    #[test]
    fn partial_critical_failure_keeps_the_app_open() {
        let partial = [
            Err(network_fail()),
            Ok(()),
            Err(network_fail()),
            Ok(()),
            Ok(()),
        ];
        assert!(!load_failure_verdict(&partial));

        let all_ok = [Ok(()), Ok(()), Ok(()), Ok(()), Ok(())];
        assert!(!load_failure_verdict(&all_ok));
    }

    #[test]
    fn recovery_plan_schedules_recovery_for_partial_critical_failure() {
        // Arrange: vocabulary, kanji and grammar stalled (the uwuwu#3080
        // incident), phrases and radicals loaded.
        let partial = [true, false, true, true, false];

        // Act
        let plan = recovery_plan(&partial);

        // Assert: deferred retries, shortest pause first.
        assert_eq!(plan, vec![5, 15, 30, 60]);
    }

    #[test]
    fn recovery_plan_is_empty_without_failures_and_on_full_failure() {
        // Nothing failed: nothing to recover.
        assert!(recovery_plan(&[false, false, false, false, false]).is_empty());
        // Everything failed: the load-error screen with its own Retry
        // is already shown, a background retry would fight it.
        assert!(recovery_plan(&[true, true, true, true, true]).is_empty());
    }

    #[test]
    fn banner_follows_the_pending_plan() {
        // Pending plan, app open: the banner is on screen.
        assert!(recovery_banner_visible(true, true, false));
        // Everything loaded (a retry succeeded): no banner.
        assert!(!recovery_banner_visible(false, true, false));
        // A retry in flight: the loading overlay is on screen.
        assert!(!recovery_banner_visible(true, false, false));
        // Full failure: the load-error screen carries its own Retry.
        assert!(!recovery_banner_visible(true, true, true));
    }
    #[test]
    fn retry_plan_resets_only_failed_readiness_flags() {
        // Domain slots tell success from failure: vocabulary and kanji
        // never installed their dictionaries (failed), phrases/grammar/
        // radicals did (loaded) — their readiness flags stay as-is.
        let domain_loaded = [false, true, false, true, true];
        let readiness = [true, true, true, true, true];

        let reset = retry_plan(&domain_loaded, &readiness);

        assert_eq!(reset, vec![0, 2], "only failed resources restart");
    }

    #[test]
    fn retry_plan_is_empty_when_everything_loaded() {
        let domain_loaded = [true, true, true, true, true];
        let readiness = [true, true, true, true, true];
        assert!(retry_plan(&domain_loaded, &readiness).is_empty());
    }
}

/// The tracked-load severity gate pinned live (uwuwu#1454 review round 2):
/// an online failure of a critical resource is an incident (`error!`), the
/// same failure offline is expected degradation (`warn!` — an offline
/// start with nothing cached fails all five loads and must not flood
/// Sentry). Host builds cannot see wasm-only modules, so this lives here.
#[cfg(all(target_arch = "wasm32", test))]
mod wasm_tests {
    use super::*;
    use crate::core::log_capture;
    use crate::core::tauri_mock::OnlineOverride;
    use wasm_bindgen_test::*;

    wasm_bindgen_test_configure!(run_in_browser);

    fn failing_loader() -> impl Fn() -> std::future::Ready<Result<(), OrigaError>> + Clone + 'static
    {
        || {
            std::future::ready(Err(OrigaError::RepositoryError {
                reason: "test: cdn dead".to_owned(),
            }))
        }
    }

    #[wasm_bindgen_test]
    async fn tracked_critical_failure_online_is_error() {
        let _online = OnlineOverride::install(true);
        let _reachable = crate::core::tauri_mock::CdnReachableGuard::install();
        let flag = RwSignal::new(false);
        log_capture::install();
        log_capture::take_events();

        let _ = tracked(
            "test-critical-res",
            flag,
            FailureSeverity::Error,
            failing_loader(),
        )
        .await;

        assert!(
            flag.get_untracked(),
            "the readiness flag flips on failure too"
        );
        let events = log_capture::take_events();
        assert!(
            events
                .iter()
                .any(|(level, m)| *level == tracing::Level::ERROR
                    && m.contains("Failed to load test-critical-res")),
            "online critical failure = incident, got {events:?}"
        );
    }

    #[wasm_bindgen_test]
    async fn tracked_critical_failure_offline_is_warn() {
        let _offline = OnlineOverride::install(false);
        let flag = RwSignal::new(false);
        log_capture::install();
        log_capture::take_events();

        let _ = tracked(
            "test-critical-res",
            flag,
            FailureSeverity::Error,
            failing_loader(),
        )
        .await;

        let events = log_capture::take_events();
        assert!(
            events
                .iter()
                .any(|(level, m)| *level == tracing::Level::WARN
                    && m.contains("Failed to load test-critical-res")
                    && m.contains("(offline)")),
            "offline critical failure = degradation, got {events:?}"
        );
        assert!(
            events
                .iter()
                .all(|(level, _)| *level != tracing::Level::ERROR),
            "an offline start must not emit critical incidents: {events:?}"
        );
    }

    #[wasm_bindgen_test]
    async fn tracked_warn_severity_stays_warn_while_online() {
        let _online = OnlineOverride::install(true);
        let flag = RwSignal::new(false);
        log_capture::install();
        log_capture::take_events();

        let _ = tracked(
            "test-minor-res",
            flag,
            FailureSeverity::Warn,
            failing_loader(),
        )
        .await;

        let events = log_capture::take_events();
        assert!(
            events
                .iter()
                .any(|(level, m)| *level == tracing::Level::WARN
                    && m.contains("Failed to load test-minor-res")),
            "warn-severity resources stay breadcrumbs online: {events:?}"
        );
    }
}
