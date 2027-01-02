//! Browser tests of the pre-cache queue over a mock runner: order of
//! starts and the permit limit are pinned by the runner's start log, not
//! by the network.
#![cfg(all(target_arch = "wasm32", test))]
#![allow(clippy::unwrap_used, clippy::expect_used)] // test module

use std::cell::RefCell;
use std::rc::Rc;
use std::task::Poll;

use super::*;
use leptos::prelude::*;
use wasm_bindgen_test::*;

wasm_bindgen_test_configure!(run_in_browser);

thread_local! {
    /// Wakers of the unfinished mock starts (a test runs alone in its case).
    static WAKES: RefCell<Vec<Waker>> = const { RefCell::new(Vec::new()) };
}

/// Records every start and lets the test finish starts one by one.
#[derive(Default)]
struct MockState {
    started: RefCell<Vec<String>>,
    done: RefCell<Vec<bool>>,
}

#[derive(Clone, Default)]
struct MockRunner(Rc<MockState>);

impl PrecacheRunner for MockRunner {
    fn run(&self, path: String) -> LocalBoxFuture<'static, Result<(), OrigaError>> {
        let state = self.0.clone();
        state.started.borrow_mut().push(path);
        let index = state.done.borrow().len();
        state.done.borrow_mut().push(false);
        Box::pin(std::future::poll_fn(move |cx| {
            if *state.done.borrow().get(index).unwrap_or(&false) {
                return Poll::Ready(Ok(()));
            }
            WAKES.with(|wakes| wakes.borrow_mut().push(cx.waker().clone()));
            Poll::Pending
        }))
    }
}

impl MockRunner {
    fn started(&self) -> Vec<String> {
        self.0.started.borrow().clone()
    }

    /// Finishes the start number `index` and lets the queue run.
    fn finish(&self, index: usize) {
        self.0.done.borrow_mut()[index] = true;
        let wakes: Vec<Waker> = WAKES.with(|wakes| std::mem::take(&mut *wakes.borrow_mut()));
        for waker in wakes {
            waker.wake();
        }
    }
}

/// The global Leptos executor initializes by mounting; without it
/// `spawn_local` inside the queue is illegal (`kanji_art_heal_wasm_tests`).
fn init_leptos_executor() {
    let wrapper = crate::test_support::create_wrapper();
    crate::test_support::mount_to_wrapper(&wrapper, move || {
        leptos::view! { <div data-testid="precache-queue-test-mount"></div> }.into_any()
    });
}

async fn settle() {
    for _ in 0..8 {
        gloo_timers::future::TimeoutFuture::new(5).await;
    }
}

fn setup(permits: usize) -> (MockRunner, CardPrecacheQueue<MockRunner>) {
    init_leptos_executor();
    let runner = MockRunner::default();
    let queue = CardPrecacheQueue::new(runner.clone());
    queue.set_background_permits(permits);
    (runner, queue)
}

#[wasm_bindgen_test]
async fn limit_holds_the_third_start_until_one_finishes() {
    let (runner, queue) = setup(2);
    let stats =
        queue.enqueue_with_progress((0..5).map(|i| format!("p{i}")).collect(), Tier::Audio, None);
    settle().await;
    assert_eq!(runner.started(), ["p0", "p1"], "permits = 2 → two starts");

    runner.finish(0);
    settle().await;
    assert_eq!(runner.started(), ["p0", "p1", "p2"]);

    runner.finish(1);
    runner.finish(2);
    settle().await;
    runner.finish(3);
    runner.finish(4);
    settle().await;
    assert_eq!(runner.started().len(), 5);
    assert_eq!(stats.result(), (5, 5));
    stats.finished().await;
}

/// Anti-starvation at the default 2 permits: while audio holds one
/// slot, the freed slot goes to the waiting SVG tier, not to the next
/// audio file — a strict tier order would start the first SVG only
/// after the whole audio tier (thousands of files) drained.
#[wasm_bindgen_test]
async fn svg_tier_gets_the_reserved_permit_while_audio_waits() {
    let (runner, queue) = setup(2);
    queue.enqueue_with_progress(
        vec![
            "phrases/audio/a.opus".into(),
            "phrases/audio/b.opus".into(),
            "phrases/audio/c.opus".into(),
        ],
        Tier::Audio,
        None,
    );
    queue.enqueue_with_progress(
        vec!["kanji_frames/a.svg".into(), "kanji_frames/b.svg".into()],
        Tier::Svg,
        None,
    );
    settle().await;
    assert_eq!(
        runner.started(),
        ["phrases/audio/a.opus", "phrases/audio/b.opus"],
        "both permits start with audio"
    );

    runner.finish(0);
    settle().await;
    assert_eq!(
        runner.started(),
        [
            "phrases/audio/a.opus",
            "phrases/audio/b.opus",
            "kanji_frames/a.svg"
        ],
        "the freed slot goes to the reserved SVG permit, not to c.opus"
    );

    runner.finish(1);
    settle().await;
    assert_eq!(
        runner.started()[3],
        "phrases/audio/c.opus",
        "the other slot returns to audio while SVG is in flight"
    );

    runner.finish(2);
    settle().await;
    assert_eq!(runner.started()[4], "kanji_frames/b.svg");
}

#[wasm_bindgen_test]
async fn audio_tier_runs_before_the_svg_tier() {
    let (runner, queue) = setup(1);
    queue.enqueue_with_progress(
        vec!["kanji_frames/a.svg".into(), "kanji_frames/b.svg".into()],
        Tier::Svg,
        None,
    );
    queue.enqueue_with_progress(
        vec!["phrases/audio/a.opus".into(), "phrases/audio/b.opus".into()],
        Tier::Audio,
        None,
    );
    for index in 0..4 {
        settle().await;
        runner.finish(index);
    }
    settle().await;
    // A start already in flight is never preempted; everything else
    // follows the tiers.
    assert_eq!(
        runner.started(),
        [
            "kanji_frames/a.svg",
            "phrases/audio/a.opus",
            "phrases/audio/b.opus",
            "kanji_frames/b.svg",
        ]
    );
}

#[wasm_bindgen_test]
async fn prioritize_moves_a_waiting_path_to_the_head_without_duplicates() {
    let (runner, queue) = setup(1);
    queue.enqueue_with_progress(
        ["a", "b", "c", "d"].iter().map(|s| s.to_string()).collect(),
        Tier::Audio,
        None,
    );
    settle().await;
    assert_eq!(runner.started(), ["a"]);

    queue.prioritize(vec!["c".into(), "c".into()]);
    runner.finish(0);
    settle().await;
    assert_eq!(runner.started(), ["a", "c"], "the lesson path runs next");
    runner.finish(1);
    settle().await;
    assert_eq!(runner.started(), ["a", "c", "b"]);
}

#[wasm_bindgen_test]
async fn prioritize_before_enqueue_runs_the_path_once_and_first() {
    let (runner, queue) = setup(1);
    queue.prioritize(vec!["x".into(), "y".into()]);
    settle().await;
    assert_eq!(
        runner.started(),
        ["x"],
        "an empty queue starts the lesson path"
    );

    let stats = queue.enqueue_with_progress(vec!["y".into(), "z".into()], Tier::Audio, None);
    runner.finish(0);
    settle().await;
    assert_eq!(runner.started(), ["x", "y"]);
    runner.finish(1);
    settle().await;
    assert_eq!(runner.started(), ["x", "y", "z"]);
    runner.finish(2);
    settle().await;
    assert_eq!(runner.started(), ["x", "y", "z"], "y ran once");
    assert_eq!(stats.result(), (1, 1));
}

/// Review round 1 (Common): the lesson raises the limit back to the
/// default from `on_cleanup` — a direct call, because an effect scheduled
/// from cleanup is dropped with its owner. Pinned with a real owner:
/// cleanup runs the callback, a second request starts while the first is
/// still in flight.
#[wasm_bindgen_test]
async fn owner_cleanup_raises_the_limit_back_to_two() {
    use leptos::prelude::Owner;
    let (runner, queue) = setup(PERMITS_IN_LESSON);
    queue.enqueue_with_progress(vec!["a".into(), "b".into(), "c".into()], Tier::Audio, None);
    settle().await;
    assert_eq!(runner.started(), ["a"], "one permit in the lesson");

    // `Owner::with`/`on_cleanup` take `Send` closures; the queue is
    // `Rc`-based (single-threaded wasm), so the cleanup reaches it through
    // a test thread-local instead of a capture.
    thread_local! {
        static QUEUE_FOR_CLEANUP: RefCell<Option<CardPrecacheQueue<MockRunner>>> =
            const { RefCell::new(None) };
    }
    QUEUE_FOR_CLEANUP.with(|slot| *slot.borrow_mut() = Some(queue.clone()));
    let owner = Owner::new();
    owner.with(|| {
        on_cleanup(|| {
            QUEUE_FOR_CLEANUP.with(|slot| {
                if let Some(queue) = &*slot.borrow() {
                    queue.set_background_permits(PERMITS_DEFAULT);
                }
            })
        })
    });
    owner.cleanup();
    settle().await;
    assert_eq!(
        runner.started(),
        ["a", "b"],
        "cleanup restored two permits: the second request starts"
    );
}

#[wasm_bindgen_test]
async fn lowering_the_limit_to_one_waits_for_the_running_pair() {
    let (runner, queue) = setup(2);
    queue.enqueue_with_progress(vec!["a".into(), "b".into(), "c".into()], Tier::Audio, None);
    settle().await;
    assert_eq!(runner.started(), ["a", "b"]);

    queue.set_background_permits(PERMITS_IN_LESSON);
    runner.finish(0);
    settle().await;
    assert_eq!(
        runner.started(),
        ["a", "b"],
        "one left in flight under 1 permit"
    );

    runner.finish(1);
    settle().await;
    assert_eq!(runner.started(), ["a", "b", "c"]);
}
