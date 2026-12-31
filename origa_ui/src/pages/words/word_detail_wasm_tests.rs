//! WASM tests for `pages/words/word_detail`: the disposed-read guards
//! after await (origa#2833) and the live render path.

#![allow(clippy::unwrap_used, clippy::expect_used)] // WASM test module: its helpers sit outside `#[test]` bodies, which clippy.toml exempts
#![cfg(all(target_arch = "wasm32", test))]

use leptos::prelude::*;
use leptos::task::tick;
use origa::traits::UserRepository;
use wasm_bindgen_test::*;

use crate::pages::words::WordDetail;
use crate::repository::HybridUserRepository;
use crate::test_support::{
    SessionGuard, arm_task_panic_detector, assert_no_task_panic, create_wrapper,
    install_session_for_user, log_corpus_skip, mount_with_router_and_stores,
    require_dead_trailbase, restore_pathname, test_user, vocabulary_study_card, wait_until,
};

wasm_bindgen_test_configure!(run_in_browser);

// ═══════════════════════════════════════════════════════════════════════
// WordDetail: disposed reads after await (origa#2833, Sentry /words
// cluster 17.12.2026, RUST-5 traits.rs:767)
// ═══════════════════════════════════════════════════════════════════════

/// Router host carrying the real `/words/:word` route (sample:
/// `KanjiDetailRouteHost`, `kanji_wasm_tests.rs`): a bare `<Router>`
/// would never feed `use_params_map` inside `WordDetail`.
#[component]
fn WordDetailRouteHost() -> impl IntoView {
    use leptos_router::components::{Route, Routes};
    use leptos_router::path;

    view! {
        <Routes fallback=|| view! { <div></div> }>
            <Route path=path!("words/:word") view=WordDetail />
        </Routes>
    }
}

/// Seeded page state holding both effect tasks of `WordDetail` in flight
/// until IDB / CDN answers arrive (origa#2833 slice 1):
/// - card effect: a saved user with a `食べる` vocabulary card plus an
///   installed session, so `get_current_user` takes the local IDB path
///   and stays pending across the unmount;
/// - examples effect: the examples index loaded and the detail cache
///   reset, so `load_word_examples` must fetch a chunk instead of
///   resolving from cache on the first poll.
struct WordDetailFixture {
    user: origa::domain::User,
    repo: HybridUserRepository,
    session: SessionGuard,
    original_path: String,
}

impl WordDetailFixture {
    /// Cleanup in the kanji sample order (`kanji_wasm_tests.rs`): restore
    /// the pathname, delete the seeded user, release the session last.
    async fn cleanup(self) {
        restore_pathname(&self.original_path);
        self.repo
            .delete(self.user.id())
            .await
            .expect("seeded user removed");
        drop(self.session);
    }
}

/// Arrange a `WordDetail` page for `食べる` (refs in the corpus index;
/// the Sentry episode word `百花` has none). Returns `None` on an
/// unseeded local corpus — the canonical `[skip]` exit of the suite
/// (`require_tokenizer_or_skip` shape); under CI an empty index panics.
async fn arrange_word_detail(username: &str) -> Option<WordDetailFixture> {
    // Arrange
    require_dead_trailbase().await;
    let mut user = test_user(username);
    let seeded = vocabulary_study_card("食べる");
    user.create_card(seeded.card().clone()).expect("seed card");
    let repo = HybridUserRepository::new();
    repo.save(&user).await.expect("seed user");
    let session = install_session_for_user(&user);

    let _ = crate::loaders::example_loader::load_examples().await;
    if origa::dictionary::example::get_word_example_refs("食べる").is_empty() {
        let message = "word detail examples index has no refs for 食べる".to_string();
        log_corpus_skip(&message);
        repo.delete(user.id()).await.expect("seeded user removed");
        drop(session);
        if option_env!("CI").is_some() {
            panic!("CI must have the examples corpus: {message}");
        }
        return None;
    }
    origa::dictionary::example::reset_example_data_for_test();

    let window = web_sys::window().expect("window");
    let original_path = window.location().pathname().unwrap_or_default();
    let encoded =
        percent_encoding::utf8_percent_encode("食べる", percent_encoding::NON_ALPHANUMERIC);
    window
        .history()
        .expect("history")
        .push_state_with_url(
            &wasm_bindgen::JsValue::NULL,
            "",
            Some(&format!("/words/{encoded}")),
        )
        .expect("push /words/<word>");

    Some(WordDetailFixture {
        user,
        repo,
        session,
        original_path,
    })
}

fn word_detail_present(wrapper: &web_sys::Element) -> bool {
    wrapper
        .query_selector("[data-testid=\"word-detail\"]")
        .ok()
        .flatten()
        .is_some()
}

/// The Sentry episode replayed on the real page: both effect tasks are
/// in flight (IDB read, chunk fetch) when `WordDetail` unmounts. Their
/// resumes must not read the disposed generation values. A panic in a
/// detached `spawn_local` task does NOT fail the test that spawned it
/// (the trap only aborts that executor tick), so the regression pin is
/// the chained task-panic detector (origa#2833 AC1): without the guards
/// each resume panics at `traits.rs:767` and the detector goes red.
#[wasm_bindgen_test]
async fn word_detail_unmounted_with_tasks_in_flight_does_not_read_disposed_generations() {
    let detector_armed = arm_task_panic_detector().await;

    // Arrange
    let Some(fixture) = arrange_word_detail("word-detail-unmount").await else {
        return;
    };
    let wrapper = create_wrapper();
    let mount = mount_with_router_and_stores(&wrapper, Some(fixture.user.clone()), || {
        view! { <WordDetailRouteHost /> }.into_any()
    });

    // Act: the pre-drop gate is DOM + microtasks only. The route view
    // (and with it the component body) is built inside the router task;
    // the `Effect::new` tasks are queued in that same build tick and
    // first polled on the next executor tick, so one extra `tick()`
    // after the DOM appears separates their first poll — tasks created
    // and pending on I/O — from the drop. No macrotask passes before
    // the drop, so neither the IDB answer nor the chunk fetch can
    // resume on any machine.
    let mut gate_iterations = 0u32;
    while gate_iterations < 200 && !word_detail_present(&wrapper) {
        tick().await;
        gate_iterations += 1;
    }
    assert!(
        word_detail_present(&wrapper),
        "word detail must appear in the DOM before the drop (gate iterations: {gate_iterations})"
    );
    tick().await;
    drop(mount);

    // Post-drop window on macrotasks: the in-flight IDB and fetch tasks
    // resume inside it. No positive completion signal exists after the
    // fix (silent exit), so the window is a fixed budget — accepted
    // assumption recorded in the task plan.
    let _ = wait_until(|| false, 50, 100).await;
    let dom_gone = !word_detail_present(&wrapper);

    // Cleanup BEFORE the asserts: on wasm32 a failed assert is a trap
    // without unwinding, so cleanup behind it would never run and the
    // session/user would leak into the rest of the group.
    fixture.cleanup().await;

    // Assert: the detector actually armed (an unarmed run would be a
    // silent green — a detached-task panic does not fail this test),
    // no panic escaped into either detached effect task, and the
    // unmount removed the page from the DOM.
    assert!(
        detector_armed,
        "task-panic detector must arm for this pin (foreign panic kept the thread's panic counter non-zero)"
    );
    assert_no_task_panic("WordDetail effect continuations after unmount (origa#2833)");
    assert!(
        dom_gone,
        "the unmount must remove the word detail from the DOM"
    );
}

/// AC2 live path (origa#2833): without the unmount the same arrange
/// reaches the post-await writes — the seeded card renders the action
/// bar and the fetched examples render their section.
#[wasm_bindgen_test]
async fn word_detail_mounted_renders_action_bar_and_examples_after_resolve() {
    // Arrange
    let Some(fixture) = arrange_word_detail("word-detail-live").await else {
        return;
    };
    let wrapper = create_wrapper();
    let mount = mount_with_router_and_stores(&wrapper, Some(fixture.user.clone()), || {
        view! { <WordDetailRouteHost /> }.into_any()
    });

    // Act: wait out the IDB / fetch round-trips on macrotasks — this
    // gate waits for completion, it does not race it.
    // CardActionBar renders no element with the bare test id: it derives
    // per-button ids from it. The favorite button is the observable proof
    // that study_card resolved — it renders only inside the action bar.
    let actions_ready = wait_until(
        || {
            wrapper
                .query_selector("[data-testid=\"word-detail-actions-favorite-btn\"]")
                .ok()
                .flatten()
                .is_some()
        },
        50,
        100,
    )
    .await;
    let examples_ready = wait_until(
        || {
            wrapper
                .query_selector("[data-testid=\"word-detail-examples\"]")
                .ok()
                .flatten()
                .is_some()
        },
        50,
        100,
    )
    .await;

    // Cleanup BEFORE the asserts (same trap-without-unwinding reason
    // as in the unmount test above).
    drop(mount);
    fixture.cleanup().await;

    assert!(
        actions_ready,
        "the seeded 食べる card must render the action bar after get_current_user resolves"
    );
    assert!(
        examples_ready,
        "the fetched examples must render their section after load_word_examples resolves"
    );
}
