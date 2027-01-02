//! Deferred recovery of a partially failed startup pipeline (uwuwu#3080).
//!
//! A stalled CDN request fails its loader with an idle timeout, which the
//! instant retry policy deliberately skips (ADR-053). Until now the
//! dictionary stayed missing until an app restart. This task restarts the
//! pipeline after growing pauses, without competing with the tokenizer
//! warmup for the iOS jetsam budget and without tearing down an open
//! lesson.

#[cfg(target_arch = "wasm32")]
use crate::repository::HybridUserRepository;
use crate::routes::startup_pipeline::PipelineOutcome;
#[cfg(target_arch = "wasm32")]
use crate::store::auth_store::AuthStore;
#[cfg(target_arch = "wasm32")]
use crate::store::connectivity::ConnectivityStore;
#[cfg(target_arch = "wasm32")]
use crate::store::offline_bundle_store::OfflineBundleStore;
use futures::future::LocalBoxFuture;
#[cfg(target_arch = "wasm32")]
use leptos::prelude::*;
#[cfg(target_arch = "wasm32")]
use leptos::task::spawn_local;

/// Schedules the deferred recovery after a partially failed run of
/// `generation`. The task goes silent once that generation is replaced
/// (a manual Retry, a logout).
#[cfg(target_arch = "wasm32")]
pub fn spawn_recovery_task(
    auth_store: AuthStore,
    repository: HybridUserRepository,
    connectivity: ConnectivityStore,
    offline_store: OfflineBundleStore,
    plan: Vec<u64>,
    generation: u64,
) {
    spawn_local(async move {
        let mut hooks = RecoveryHooks {
            wait: Box::new(|seconds| {
                Box::pin(gloo_timers::future::TimeoutFuture::new(
                    (seconds * 1000) as u32,
                ))
            }),
            tokenizer_ready: Box::new(move || {
                // A FAILED warmup counts as settled: its inflate is over. The
                // store flag alone would also count a still-running warmup
                // of another caller as done only when it returns.
                crate::loaders::dictionary::tokenizer_warmup_settled()
                    || auth_store.is_dictionary_loaded.get_untracked()
            }),
            generation: Box::new(move || auth_store.load_generation.get_untracked()),
            path: Box::new(current_path),
            restart: {
                Box::new(move || {
                    let (auth_store, repository, connectivity, offline_store) = (
                        auth_store.clone(),
                        repository.clone(),
                        connectivity.clone(),
                        offline_store.clone(),
                    );
                    Box::pin(async move {
                        let run_generation =
                            crate::routes::startup_pipeline::restart_load(&auth_store);
                        let outcome = crate::routes::startup_pipeline::run_startup_pipeline(
                            &auth_store,
                            &repository,
                            &connectivity,
                            &offline_store,
                        )
                        .await;
                        (run_generation, outcome)
                    })
                })
            },
        };
        run_recovery(&plan, generation, &mut hooks).await;
    });
}

/// The route the app is on, for the lesson check.
#[cfg(target_arch = "wasm32")]
fn current_path() -> String {
    document()
        .location()
        .and_then(|location| location.pathname().ok())
        .unwrap_or_default()
}

/// Longest wait for the tokenizer warmup before the first retry, in
/// seconds: the retry of the vocabulary blob must not overlap the
/// SudachiDict inflate (WKWebView jetsam limit).
pub const RECOVERY_WARMUP_LIMIT_S: u64 = 60;
/// Poll step of the warmup wait and of the lesson-route wait, in seconds.
const RECOVERY_POLL_S: u64 = 5;

/// Whether an automatic retry would tear down the page at `path`. The
/// retry returns the loading overlay and unmounts the route; a lesson
/// holds in-memory progress, so there the retry waits.
pub fn recovery_blocked_by_route(path: &str) -> bool {
    path == "/lesson" || path.starts_with("/lesson/")
}

/// Effects of the recovery task, injected so the tests run without real
/// waiting and without a browser.
pub struct RecoveryHooks<'a> {
    /// Sleeps the given number of seconds.
    pub wait: Box<dyn FnMut(u64) -> LocalBoxFuture<'a, ()> + 'a>,
    /// Whether no tokenizer warmup attempt is in flight (ready or failed).
    pub tokenizer_ready: Box<dyn FnMut() -> bool + 'a>,
    /// The current startup generation.
    pub generation: Box<dyn FnMut() -> u64 + 'a>,
    /// The current route path.
    pub path: Box<dyn FnMut() -> String + 'a>,
    /// Restarts the pipeline (`retry_load` without the spawn); returns
    /// the generation it installed and how the run concluded.
    pub restart: Box<dyn FnMut() -> LocalBoxFuture<'a, (u64, PipelineOutcome)> + 'a>,
}

/// Runs the plan: wait, retry, and stop as soon as the run no longer
/// fails partially, the plan is exhausted or a manual Retry bumped the
/// generation. `generation` is the generation of the run that produced
/// the plan; the task goes silent once it is no longer current.
pub async fn run_recovery(plan: &[u64], mut generation: u64, hooks: &mut RecoveryHooks<'_>) {
    for (attempt, scheduled_pause) in plan.iter().enumerate() {
        if attempt == 0 && !wait_for_warmup(generation, hooks).await {
            return;
        }
        // A lesson open at the end of the pause postpones the retry; the
        // plan's pause is re-polled, not spent.
        let mut pause = *scheduled_pause;
        loop {
            (hooks.wait)(pause).await;
            if (hooks.generation)() != generation {
                tracing::info!("Dictionary recovery cancelled by a manual retry");
                return;
            }
            let blocked = recovery_blocked_by_route(&(hooks.path)());
            if !blocked {
                break;
            }
            tracing::info!("Dictionary recovery deferred: a lesson is open");
            pause = RECOVERY_POLL_S;
        }

        tracing::info!(
            attempt,
            pause_s = scheduled_pause,
            "Retrying the failed dictionaries"
        );
        let (run_generation, outcome) = (hooks.restart)().await;
        generation = run_generation;
        if !matches!(outcome, PipelineOutcome::PartialFailure(_)) {
            return;
        }
    }
    tracing::warn!("Dictionary recovery plan exhausted");
}

/// Waits until no tokenizer warmup attempt is in flight, at most
/// `RECOVERY_WARMUP_LIMIT_S`. Returns `false` when a manual Retry
/// replaced the generation meanwhile.
async fn wait_for_warmup(generation: u64, hooks: &mut RecoveryHooks<'_>) -> bool {
    let mut waited_s = 0;
    while !(hooks.tokenizer_ready)() && waited_s < RECOVERY_WARMUP_LIMIT_S {
        (hooks.wait)(RECOVERY_POLL_S).await;
        waited_s += RECOVERY_POLL_S;
        if (hooks.generation)() != generation {
            return false;
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use futures::future::FutureExt as _;
    use std::cell::Cell;
    use std::sync::Mutex;

    /// Records every call and answers from fixed values; `wait` and
    /// `restart` resolve at once.
    struct Recorder {
        waits: Mutex<Vec<u64>>,
        restarts: Cell<usize>,
        warmup_polls: Cell<u64>,
        generation: Cell<u64>,
        path: Cell<&'static str>,
        /// Outcomes of successive restarts.
        outcomes: Vec<PipelineOutcome>,
    }

    impl Recorder {
        fn new(outcomes: Vec<PipelineOutcome>) -> Self {
            Self {
                waits: Mutex::new(Vec::new()),
                restarts: Cell::new(0),
                warmup_polls: Cell::new(0),
                generation: Cell::new(0),
                path: Cell::new("/words"),
                outcomes,
            }
        }

        fn hooks(&self) -> RecoveryHooks<'_> {
            RecoveryHooks {
                wait: Box::new(|seconds| {
                    self.waits.lock().expect("waits").push(seconds);
                    std::future::ready(()).boxed_local()
                }),
                tokenizer_ready: Box::new(|| {
                    self.warmup_polls.set(self.warmup_polls.get() + 1);
                    // Ready after three polls: 15 s of the 60 s limit.
                    self.warmup_polls.get() > 3
                }),
                generation: Box::new(|| self.generation.get()),
                path: Box::new(|| self.path.get().to_string()),
                restart: Box::new(|| {
                    let n = self.restarts.get();
                    self.restarts.set(n + 1);
                    let generation = n as u64 + 1;
                    self.generation.set(generation);
                    let outcome = self.outcomes[n].clone();
                    std::future::ready((generation, outcome)).boxed_local()
                }),
            }
        }
    }

    fn block_on(plan: &[u64], recorder: &Recorder) {
        futures::executor::block_on(run_recovery(plan, 0, &mut recorder.hooks()));
    }

    #[test]
    fn recovery_retries_until_the_run_succeeds() {
        // Arrange: the first retry still fails partially, the second
        // loads everything.
        let recorder = Recorder::new(vec![
            PipelineOutcome::PartialFailure(vec![5, 15, 30, 60]),
            PipelineOutcome::Complete,
        ]);

        // Act
        block_on(&[5, 15, 30, 60], &recorder);

        // Assert: warmup polls (3 × 5 s), then the pauses of the two
        // attempts; the remaining plan is never used.
        assert_eq!(
            recorder.waits.lock().expect("waits").clone(),
            vec![5, 5, 5, 5, 15]
        );
        assert_eq!(recorder.restarts.get(), 2);
    }

    #[test]
    fn recovery_stops_after_exhausting_the_plan() {
        let recorder = Recorder::new(vec![
            PipelineOutcome::PartialFailure(vec![5]),
            PipelineOutcome::PartialFailure(vec![5]),
            PipelineOutcome::Complete,
        ]);

        block_on(&[5, 15], &recorder);

        // Assert: one restart per pause of THIS plan, nothing after it.
        assert_eq!(recorder.restarts.get(), 2);
        assert_eq!(
            recorder.waits.lock().expect("waits").clone().last(),
            Some(&15)
        );
    }

    #[test]
    fn recovery_stops_when_the_retry_fails_completely() {
        // Arrange: the retry loses the cached dictionaries too.
        let recorder = Recorder::new(vec![PipelineOutcome::FullFailure]);

        block_on(&[5, 15, 30, 60], &recorder);

        // Assert: the load-error screen with its Retry takes over.
        assert_eq!(recorder.restarts.get(), 1);
    }

    #[test]
    fn manual_retry_cancels_the_pending_timer() {
        // Arrange: the user presses Retry while the first pause runs.
        let recorder = Recorder::new(vec![]);
        let mut hooks = recorder.hooks();
        let cancel_on_wait = Box::new(|seconds| {
            recorder.generation.set(9);
            recorder.waits.lock().expect("waits").push(seconds);
            std::future::ready(()).boxed_local()
        });
        hooks.wait = cancel_on_wait;

        futures::executor::block_on(run_recovery(&[5, 15, 30, 60], 0, &mut hooks));

        // Assert: the fired timer starts no retry.
        assert_eq!(recorder.restarts.get(), 0);
        assert_eq!(recorder.waits.lock().expect("waits").clone(), vec![5]);
    }

    #[test]
    fn open_lesson_postpones_the_retry_without_spending_the_plan() {
        // Arrange: the lesson is open during the first two polls.
        let recorder = Recorder::new(vec![PipelineOutcome::Complete]);
        // The lesson is open on the first two checks, left on the third.
        let checks = Cell::new(0);
        let mut hooks = recorder.hooks();
        hooks.path = Box::new(|| {
            let n = checks.get();
            checks.set(n + 1);
            if n < 2 {
                "/lesson".to_string()
            } else {
                "/words".to_string()
            }
        });
        futures::executor::block_on(run_recovery(&[5], 0, &mut hooks));

        // Assert: three warmup polls, the 5 s pause, two lesson re-polls of
        // 5 s, then one retry. Six waits of 5 s; the next plan pause (15)
        // was not consumed.
        let waits = recorder.waits.lock().expect("waits").clone();
        assert_eq!(waits.len(), 6, "{waits:?}");
        assert_eq!(recorder.restarts.get(), 1);
    }

    #[test]
    fn warmup_wait_is_capped() {
        // Arrange: the tokenizer never becomes ready.
        let recorder = Recorder::new(vec![PipelineOutcome::Complete]);
        let mut hooks = recorder.hooks();
        hooks.tokenizer_ready = Box::new(|| false);

        futures::executor::block_on(run_recovery(&[5], 0, &mut hooks));

        // Assert: 60 s of warmup polling, then the pause and the retry.
        let waits = recorder.waits.lock().expect("waits").clone();
        assert_eq!(waits.len(), 13, "12 polls + 1 pause: {waits:?}");
        assert_eq!(recorder.restarts.get(), 1);
    }

    #[test]
    fn lesson_route_blocks_the_automatic_retry() {
        assert!(recovery_blocked_by_route("/lesson"));
        assert!(recovery_blocked_by_route("/lesson/"));
        assert!(!recovery_blocked_by_route("/words"));
        assert!(!recovery_blocked_by_route("/words/ペン"));
        assert!(!recovery_blocked_by_route("/"));
    }
}
