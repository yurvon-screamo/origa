//! Shared mount helpers and domain fixtures for WASM component tests.
//!
//! Extracted from `component_wasm_tests.rs` / `component_i18n_wasm_tests.rs`
//! (commit 48dd9dc) so every `*_wasm_tests.rs` file reuses one mount API.
//!
//! Mount helpers:
//! - [`mount_to_wrapper`] — retained mount (the 48dd9dc pattern: the view
//!   stays alive for the test; the bounded reaper disposes old mounts as
//!   new tests start). For components WITHOUT global listeners only.
//! - [`mount_disposable`] — RAII mount: the view unmounts when the returned
//!   handle drops at the end of the test. Required for components that
//!   install global listeners (e.g. `<Router>` → history/popstate).
//! - [`mount_with_i18n`] — retained mount + i18n context (for `use_i18n()`).
//! - [`mount_with_router`] — disposable mount inside a real `<Router>` +
//!   i18n context. `RouterContext` is `pub(crate)` in leptos_router 0.8, so
//!   `A` / `use_navigate` need a real router; disposal removes the stale
//!   router's listeners so later tests are unaffected.
//! - [`mount_with_stores`] — retained mount + i18n + `AuthStore` +
//!   `ConnectivityStore`. Stores are created inside the mount closure
//!   (owner-scoped) and passed to the caller's closure; their `RwSignal`
//!   fields are `Copy`, so a test can capture a signal (e.g. into an
//!   `Option` local) to drive state after `tick()`.
//!
//! Router children caveat: `TypedChildren` requires `FnOnce() -> C + Send`,
//! but erased `AnyView` (an `Rc`) is not `Send`. Wrapping the caller's
//! closure into the `<Router>` view via the `view!` macro does not help —
//! the whole children closure must be `Send`. [`mount_with_router`] instead
//! mounts a plain (non-generic) view: the test renders the router-dependent
//! component through a `ChildrenFn` prop of an intermediate component whose
//! view type is concrete at that point.

// Test-only file (mounted under `cfg(test)` by its parent module): `unwrap`/`expect` are its
// assertion and fixture language.
#![allow(clippy::unwrap_used, clippy::expect_used)]
#![cfg(all(target_arch = "wasm32", test))]

use leptos::prelude::*;
use wasm_bindgen::JsCast;

use crate::i18n::Locale;
use crate::store::{AuthStore, ConnectivityStore};

// ─── Wrappers ──────────────────────────────────────────────────────────

/// Creates a `<div>` appended to `<body>` for test isolation.
pub(crate) fn create_wrapper() -> web_sys::Element {
    console_error_panic_hook::set_once();
    let document = web_sys::window().unwrap().document().unwrap();
    let wrapper = document.create_element("div").unwrap();
    let _ = document.body().unwrap().append_child(&wrapper);
    wrapper
}

// ─── Mounts ────────────────────────────────────────────────────────────

/// Provides an i18n context in the current reactive scope.
///
/// leptos_i18n 0.6 deprecated `provide_i18n_context` in favor of the
/// `<I18nContextProvider>` component, but that component's `TypedChildren`
/// requires a `Send` closure while these fixtures mount non-Send views
/// (Rc-based). `init_i18n_context` + `provide_context` follows the same
/// public, non-deprecated inner path the deprecated function used (the
/// crate runs without the `unified_contexts` feature, so providing the
/// context value directly matches the crate-private
/// `I18nContext::provide`), keeping the mount-scope provision semantics
/// the tests rely on. Not a drop-in twin: the deprecated function also
/// called `leptos_meta::provide_meta_context()` (unused by these tests)
/// and was idempotent through `I18nContext::from_context()` — this helper
/// always creates a fresh context, which is safe because every call site
/// is the top of a fresh mount scope.
pub(crate) fn provide_i18n() {
    let i18n = leptos_i18n::context::init_i18n_context::<Locale>();
    provide_context(i18n);
}

/// Mount a view closure into `wrapper`'s reactive scope. The `UnmountHandle`
/// is retained instead of dropped (the 48dd9dc pattern — the component must
/// stay alive for the whole test) and handed to the bounded reaper
/// ([`reap_stale_mounts`]), which disposes old mounts as new tests start so
/// the page's memory tracks the working set instead of growing with the
/// suite size (uwuwu#1454 round 5; measured on the lesson block: peak
/// renderer RSS 2.45 GB without reaping vs 578 MB with it).
pub(crate) fn mount_to_wrapper<F>(wrapper: &web_sys::Element, f: F)
where
    F: FnOnce() -> AnyView + 'static,
{
    let dispose = leptos::mount::mount_to(wrapper.clone().unchecked_into(), f);
    let disposer: Box<dyn FnOnce()> = Box::new(move || drop(dispose));
    reap_stale_mounts(wrapper.clone(), disposer);
}

/// Reaping starts once this many mounts have piled up.
const MOUNT_REAP_THRESHOLD: usize = 80;

/// How many stale mounts a single new mount may dispose. Reaping dozens of
/// owners in one go is one long synchronous stall on the JS event loop,
/// and the suite has timing-sensitive tests (animation and completion
/// budgets) a stall can break; amortizing keeps each mount's cleanup
/// slice tiny. Once the threshold trips, the registry
/// drains by this slice per mount, so its steady-state length sits a
/// few entries below the threshold — the newest mounts (the live test's)
/// are always far from the reap edge, and cross-`.await`-point task
/// continuations get the whole headroom as a grace window.
const MOUNT_REAP_SLICE: usize = 4;

/// One retained mount: its wrapper element and the deferred disposer.
type RetainedMount = (web_sys::Element, Box<dyn FnOnce()>);

/// Registers a fresh mount and, past [`MOUNT_REAP_THRESHOLD`], disposes up
/// to [`MOUNT_REAP_SLICE`] oldest entries per call: `UnmountHandle::drop`
/// unmounts the view and disposes the reactive owner, which runs every
/// `on_cleanup` registered inside the mount (global listeners included),
/// and the wrapper div leaves the DOM.
fn reap_stale_mounts(wrapper: web_sys::Element, disposer: Box<dyn FnOnce()>) {
    thread_local! {
        static MOUNTS: std::cell::RefCell<Vec<RetainedMount>> =
            const { std::cell::RefCell::new(Vec::new()) };
    }
    MOUNTS.with(|mounts| {
        let mut mounts = mounts.borrow_mut();
        if mounts.len() >= MOUNT_REAP_THRESHOLD {
            let cut = MOUNT_REAP_SLICE.min(mounts.len());
            for (stale_wrapper, dispose) in mounts.drain(..cut) {
                dispose();
                stale_wrapper.remove();
            }
        }
        mounts.push((wrapper, disposer));
    });
}

/// Mount whose view unmounts automatically when the returned handle drops at
/// the end of the test (`UnmountHandle` implements `Drop`). Unlike
/// [`mount_to_wrapper`], the reactive owner is disposed too, removing global
/// listeners — use for `<Router>`-wrapping mounts.
pub(crate) fn mount_disposable<F, V>(
    wrapper: &web_sys::Element,
    f: F,
) -> leptos::mount::UnmountHandle<V::State>
where
    F: FnOnce() -> V + 'static,
    V: IntoView,
{
    leptos::mount::mount_to(wrapper.clone().unchecked_into(), f)
}

/// Mount a component that needs i18n context. The context is provided inside
/// the reactive scope before rendering the component.
pub(crate) fn mount_with_i18n<F>(wrapper: &web_sys::Element, f: F)
where
    F: FnOnce() -> AnyView + 'static,
{
    mount_to_wrapper(wrapper, move || {
        provide_i18n();
        f()
    });
}

/// Captures a fresh toasts signal and the i18n context created inside a
/// mount, for driving toast/sync helpers directly (uwuwu#2542). The
/// wrapper element is returned so the mount stays retained for the test.
pub(crate) fn capture_toasts_and_i18n() -> (
    web_sys::Element,
    RwSignal<Vec<crate::ui_components::ToastData>>,
    leptos_i18n::I18nContext<Locale>,
) {
    let wrapper = create_wrapper();
    let (set_state, get_state) = shared_cell::<(
        RwSignal<Vec<crate::ui_components::ToastData>>,
        leptos_i18n::I18nContext<Locale>,
    )>();
    mount_with_i18n(&wrapper, move || {
        let toasts: RwSignal<Vec<crate::ui_components::ToastData>> = RwSignal::new(Vec::new());
        let i18n = crate::i18n::use_i18n();
        set_state.set(Some((toasts, i18n)));
        view! { <div></div> }.into_any()
    });
    let (toasts, i18n) = get_state.get().expect("captured toasts and i18n");
    (wrapper, toasts, i18n)
}

/// Pushes the sync-in-progress sentinel toast (id `usize::MAX`, the id both
/// sync callers use) so a helper under test must remove it.
pub(crate) fn push_sync_sentinel(toasts: RwSignal<Vec<crate::ui_components::ToastData>>) {
    toasts.update(|list| {
        list.push(crate::ui_components::ToastData {
            id: usize::MAX,
            toast_type: crate::ui_components::ToastType::Info,
            title: "syncing".to_string(),
            message: "syncing".to_string(),
            duration_ms: None,
            closable: false,
        });
    });
}

// ─── Async wait helpers ────────────────────────────────────────────────

/// Polls `f` until it returns `true` or `attempts` run out (one attempt per
/// `interval_ms`). Replaces fixed `TimeoutFuture` sleeps in animation tests
/// — polls succeed as soon as the state settles instead of waiting out a
/// worst-case delay, removing the CI-runner flakiness risk.
pub(crate) async fn wait_until<F>(f: F, attempts: usize, interval_ms: u32) -> bool
where
    F: Fn() -> bool,
{
    for _ in 0..attempts {
        if f() {
            return true;
        }
        gloo_timers::future::TimeoutFuture::new(interval_ms).await;
    }
    f()
}

/// The locale a fresh i18n context settles to: `set_locale` and the
/// cookie/navigator sync race for a few ticks after mount, so a pin
/// must read the settled value instead of assuming one (uwuwu#3140
/// test-review round). Returns the locale once three consecutive polls
/// agree.
pub(crate) async fn settle_locale(
    i18n: &crate::i18n::I18nContext<crate::i18n::Locale>,
) -> crate::i18n::Locale {
    let seen = std::cell::RefCell::new((None::<crate::i18n::Locale>, 0u32));
    let _ = wait_until(
        || {
            let now = i18n.get_locale_untracked();
            let mut state = seen.borrow_mut();
            if state.0 == Some(now) {
                state.1 += 1;
            } else {
                *state = (Some(now), 0);
            }
            state.1 >= 2
        },
        100,
        20,
    )
    .await;
    i18n.get_locale_untracked()
}

/// Restores the document pathname after a navigation test: pushes the
/// original URL back via the History API so later Router mounts observe the
/// same deterministic starting route (see `mount_with_router` docs).
pub(crate) fn restore_pathname(original: &str) {
    let window = web_sys::window().unwrap();
    let history = window.history().unwrap();
    let state = wasm_bindgen::JsValue::NULL;
    let _ = history.push_state_with_url(&state, "", Some(original));
}

// ─── Task panic detector ───────────────────────────────────────────────

thread_local! {
    /// Set by a chained panic hook: proves a panic escaped into a
    /// spawned task even when the test runner itself does not fail
    /// the test on it (dev profile uses unwinding).
    static TASK_PANIC_SEEN: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static HOOK_ARMED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Arms the chained panic hook once per page: any panic escaping into a
/// spawned (`spawn_local`) task flips the seen flag, including panics
/// the runner does not attribute to the test that spawned the task —
/// the failure mode of disposed-read regressions, whose test futures
/// complete normally while their detached continuations panic.
///
/// Arming tolerates a foreign panic unwinding on the single wasm
/// thread: std refuses `set_hook` while any panic is in flight, and
/// the suite order is a codegen-unit artifact that reshuffles on any
/// source change (uwuwu#1454 fix round) — a predecessor test's late
/// disposal panic can be mid-unwind exactly when this test arms.
/// Retry across ticks; if the thread never quiets (a real earlier
/// panic leaves the thread's panic counter non-zero for the rest of
/// the page — std refuses hook modification forever after), degrade
/// to an unarmed run instead of amplifying the foreign cascade into
/// this test's failure (uwuwu#1454 round 6 review: the cascade
/// itself has no owner; this test only refuses to add to it).
/// Returns whether the detector is armed after this call. Tests whose
/// pin IS the detector must assert the return value: a degraded
/// unarmed run is a silent green (a detached-task panic does not fail
/// the owning test, so nothing else catches the regression).
pub(crate) async fn arm_task_panic_detector() -> bool {
    // console_error_panic_hook::set_once REPLACES the panic hook
    // without chaining the previous one: arming before the first
    // create_wrapper would lose our chained hook to that replacement
    // (first-test-in-page ordering). Install it first, then chain.
    console_error_panic_hook::set_once();
    TASK_PANIC_SEEN.with(|flag| flag.set(false));
    if HOOK_ARMED.with(std::cell::Cell::get) {
        return true;
    }
    let install = || {
        let previous = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            TASK_PANIC_SEEN.with(|flag| flag.set(true));
            previous(info);
        }));
    };
    for _ in 0..50 {
        let attempt = std::panic::catch_unwind(std::panic::AssertUnwindSafe(install));
        if attempt.is_ok() {
            HOOK_ARMED.set(true);
            return true;
        }
        // A foreign panic is mid-unwind; let it drain, then retry.
        gloo_timers::future::TimeoutFuture::new(10).await;
    }
    // Unarmed run: late task panics go undetected by THIS test — and a
    // panic inside a detached spawn_local task does NOT fail the test
    // that spawned it, so an unarmed detector-based pin is a silent
    // green. The detector must not become a second failure on top of
    // a foreign cascade, but the degradation must be loud for pins
    // that rely on it: return false (callers assert it) and leave a
    // trace on the browser console (captured by the test runner; the
    // `tracing` subscribers of the test binary buffer without
    // printing, so the console API is the reachable channel here).
    web_sys::console::warn_1(&wasm_bindgen::JsValue::from_str(
        "task-panic detector unarmed: a foreign panic kept the thread's panic counter non-zero; late-panic detection is off for this run",
    ));
    false
}

/// Fails if any panic escaped into a spawned task since
/// [`arm_task_panic_detector`] ran. Assert AFTER record-level cleanup:
/// on wasm32 a failed assert is a trap without unwinding, so cleanup
/// placed behind it never runs (the suite shares one page/store).
pub(crate) fn assert_no_task_panic(context: &str) {
    assert!(
        !TASK_PANIC_SEEN.with(std::cell::Cell::get),
        "a panic escaped into a spawned task ({context})"
    );
}

// ─── Signal capture ────────────────────────────────────────────────────

/// Shared slot type for capturing a `Copy` value (e.g. a signal) out of a
/// mount closure.
pub(crate) type SharedCell<T> = std::rc::Rc<std::cell::Cell<Option<T>>>;

/// Creates a sender/receiver pair for [`SharedCell`]. The mount closure sets
/// the value via the first handle; the test reads it after mount:
///
/// ```ignore
/// let (set, get) = shared_cell::<RwSignal<u32>>();
/// mount_to_wrapper(&wrapper, move || {
///     let value = RwSignal::new(10u32);
///     set.set(Some(value));
///     view! { <ProgressBar value=value /> }.into_any()
/// });
/// let value = get.get().expect("captured");
/// ```
///
/// This is required because signals must be created inside the mount's
/// reactive scope (an `Owner`), while the test body runs outside it.
pub(crate) fn shared_cell<T>() -> (SharedCell<T>, SharedCell<T>) {
    let cell: SharedCell<T> = std::rc::Rc::new(std::cell::Cell::new(None));
    (cell.clone(), cell)
}

/// retained mount with i18n, `AuthStore` and `ConnectivityStore` provided.
///
/// Stores are constructed inside the reactive scope (owner-scoped context)
/// and handed to `f`, which may set initial signal values before rendering.
/// To drive state after mount, capture a store signal — they are `Copy`.
pub(crate) fn mount_with_stores<F>(wrapper: &web_sys::Element, f: F)
where
    F: FnOnce(&AuthStore, &ConnectivityStore) -> AnyView + 'static,
{
    mount_to_wrapper(wrapper, move || {
        provide_i18n();
        let auth = AuthStore::new();
        let connectivity = ConnectivityStore::new();
        provide_context(auth.clone());
        provide_context(connectivity.clone());
        f(&auth, &connectivity)
    });
}

// ─── Router mounts ─────────────────────────────────────────────────────

/// Intermediate view that provides i18n context and renders a real
/// `<Router>` around the component-under-test. Being a plain `#[component]`
/// with a `ChildrenFn` prop, the router's children type is inferred here
/// where the view is concrete — sidestepping the `Send` bound issue of
/// erased closures (see module docs).
#[component]
fn TestRouterHost(children: ChildrenFn) -> impl IntoView {
    provide_i18n();
    view! {
        <leptos_router::components::Router>
            {children()}
        </leptos_router::components::Router>
    }
}

/// Disposable mount inside a real `<Router>` with i18n context.
///
/// `RouterContext` is `pub(crate)` in leptos_router 0.8 — the only way to
/// satisfy `A` / `use_navigate` is a real router. The component closure
/// runs inside the router's children slot via [`TestRouterHost`], so hooks
/// like `use_navigate()` find the context during their setup phase. Keep the
/// returned handle alive until the assertions are done (`let _mount = …`);
/// on drop the router's history/popstate listeners are removed, so routers
/// of earlier tests cannot observe later navigation. Each test runs on the
/// same document pathname (the wasm-bindgen test runner serves one page),
/// giving every router the same deterministic starting route.
pub(crate) fn mount_with_router<F>(
    wrapper: &web_sys::Element,
    f: F,
) -> leptos::mount::UnmountHandle<leptos::tachys::view::any_view::AnyViewState>
where
    F: Fn() -> AnyView + 'static,
{
    mount_disposable(wrapper, move || {
        let children = StoredValue::new_local(f);
        view! {
            <TestRouterHost>
                {move || children.with_value(|g| g())}
            </TestRouterHost>
        }
        .into_any()
    })
}

/// Disposable mount combining a real `<Router>`, i18n context and the app
/// stores (`AuthStore`, `ConnectivityStore`) — for components that mix
/// routing hooks with store context (e.g. `Sidebar`, `BottomTabBar`).
/// The user signal of the fresh `AuthStore` is set to `Some(user)` before
/// the component renders, so authenticated state is the default here.
/// The `HybridUserRepository` is also provided (mirroring `app.rs`) so
/// components reading the repository context work out of the box.
pub(crate) fn mount_with_router_and_stores<F>(
    wrapper: &web_sys::Element,
    user: Option<origa::domain::User>,
    f: F,
) -> leptos::mount::UnmountHandle<leptos::tachys::view::any_view::AnyViewState>
where
    F: Fn() -> AnyView + 'static,
{
    mount_with_router(wrapper, move || {
        let auth = AuthStore::new();
        auth.user.set(user.clone());
        provide_context(auth.repository().clone());
        provide_context(auth);
        provide_context(ConnectivityStore::new());
        f()
    })
}

/// Injects the real application stylesheet once per browser document.
/// Wasm tests run in bare HTML without the built CSS, so computed styles
/// would otherwise be empty; the guard attribute keeps a full suite from
/// installing the same sheet several times.
pub(crate) fn inject_app_stylesheet() {
    let doc = document();
    let Some(head) = doc.head() else { return };
    if head
        .query_selector("style[data-app-css]")
        .expect("querySelector on <head>")
        .is_some()
    {
        return;
    }
    let style = doc.create_element("style").expect("<style> creates");
    style
        .set_attribute("data-app-css", "")
        .expect("attribute set");
    style.set_text_content(Some(include_str!("../input.css")));
    head.append_child(&style).expect("<style> appends");
}

// ─── Domain fixtures ───────────────────────────────────────────────────

use origa::domain::{Card, Question, StudyCard, VocabularyCard};

/// A study card wrapping a vocabulary card, without dictionary access
/// (POS bypassed via [`VocabularyCard::new_with_pos`]).
pub(crate) fn vocabulary_study_card(word: &str) -> StudyCard {
    let vocab = VocabularyCard::new_with_pos(Question::new(word.to_string()).unwrap(), None, None);
    StudyCard::new(Card::Vocabulary(vocab))
}

// NOTE: no kanji study-card fixture — `KanjiCard::new` requires the kradfile
// radicals dictionary (CDN-loaded), so kanji fixtures are unavailable in
// component tests. Layout-level tests use [`vocabulary_study_card`]
// instead (grouping and list rendering only consume `card_id` + level
// index, not the card type).

/// A domain user with the given username (email local part).
pub(crate) fn test_user(name: &str) -> origa::domain::User {
    origa::domain::User::new(
        format!("{name}@example.com"),
        origa::domain::NativeLanguage::Russian,
        None,
    )
}

// ─── Session fixture ───────────────────────────────────────────────────

use crate::repository::session::{clear_session, set_session};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;

/// Clears the installed test session when dropped: the session cache is
/// global to the browser page, and a leftover session would silently
/// redirect the next test's `get_current_user` to this test's record.
pub(crate) struct SessionGuard;

impl Drop for SessionGuard {
    fn drop(&mut self) {
        clear_session();
    }
}

/// Installs a TrailBase session whose canonical id is `user.id()` (the same
/// projection production uses: `uuid_to_ulid` of the session's `trailbase_id`).
/// After this call, session-scoped repository reads resolve to `user`'s record
/// and ignore leftover users of other tests. The session is undone when the
/// returned guard drops — hold it for the lifetime of the test.
pub(crate) fn install_session_for_user(user: &origa::domain::User) -> SessionGuard {
    let session = crate::repository::session::TrailBaseSession {
        auth_token: "test-token".to_string(),
        refresh_token: String::new(),
        email: user.email().to_string(),
        trailbase_id: URL_SAFE_NO_PAD.encode(user.id().to_bytes()),
        record_id: None,
        // Far future: the test session must never trip session-refresh paths.
        expires_at: u64::MAX,
    };
    set_session(&session).expect("test session set");
    SessionGuard
}

// ─── Remote hermeticity ───────────────────────────────────────────────

/// Pins the environment for wasm tests that call a repository method with
/// remote side effects (`save_sync`, `delete`). A live backend at the baked
/// address silently switches the use-case branch under test and writes into
/// somebody else's database; a production address writes to production.
/// Fail loudly instead — the invariant is intentional, not a flaky guard.
pub(crate) async fn require_dead_trailbase() {
    let baked = env!("TRAILBASE_URL");
    assert!(
        baked.starts_with("http://localhost:") || baked.starts_with("http://127.0.0.1:"),
        "wasm tests must bake a loopback TrailBase, got {baked}; set TRAILBASE_URL before building"
    );
    // TrailBase answers its healthcheck with permissive CORS headers, so
    // a resolved fetch means the port is live; a refused connection is the
    // only expected rejection. The probe reads, never writes.
    let probe = gloo_net::http::Request::get(&format!("{baked}/api/healthcheck"))
        .send()
        .await;
    assert!(
        probe.is_err(),
        "wasm test requires no TrailBase listener at {baked}; a live backend \
         switches the remote-write branch and hides the completion mutant"
    );
}

// ─── Corpus gates ──────────────────────────────────────────────────────

/// Emits the suite-wide skip marker. libtest swallows the stderr of green
/// tests, so the marker goes to the browser console (visible under
/// `--nocapture` and on failing runs).
pub(crate) fn log_corpus_skip(label: &str) {
    web_sys::console::warn_1(&format!("[skip] {label}").into());
}

/// Clears the Umami test globals so a queue pin starts from a clean
/// pending queue (the tracker itself is never installed by these pins).
pub(crate) fn reset_umami_globals(window: &web_sys::Window) {
    // A flusher left running by a previous test keeps its interval and
    // would drain the next test's queue.
    js_sys::Function::new_no_args("clearInterval(window.__umami_flush_timer);")
        .call0(window.as_ref())
        .expect("clear the flusher timer");
    for global in [
        "umami",
        "__umami_test_calls",
        "__umami_pending",
        "__umami_enqueue",
        "__umami_flush_timer",
        "__umami_flush_tries",
        "__umami_identify",
        "__umami_identified",
    ] {
        let _ = js_sys::Reflect::delete_property(window, &wasm_bindgen::JsValue::from_str(global));
    }
}

/// Names of the events currently sitting in `window.__umami_pending`, in
/// queue order — the synchronous read a queue pin asserts on right after
/// the tracked action, before any flusher tick can drain the queue.
pub(crate) fn pending_umami_event_names(window: &web_sys::Window) -> Vec<String> {
    let Ok(pending) =
        js_sys::Reflect::get(window, &wasm_bindgen::JsValue::from_str("__umami_pending"))
    else {
        return Vec::new();
    };
    let Ok(pending) = pending.dyn_into::<js_sys::Array>() else {
        return Vec::new();
    };
    let mut names = Vec::new();
    for index in 0..pending.length() {
        let entry = pending.get(index);
        if let Ok(name) = js_sys::Reflect::get(&entry, &wasm_bindgen::JsValue::from_str("name")) {
            if let Some(name) = name.as_string() {
                names.push(name);
            }
        }
    }
    names
}

/// Properties of the first queued entry named `event_name`, as sorted
/// (key, value) pairs — the assertion surface for event-property pins
/// (uwuwu#3140), which must read the production queue entry, not a
/// re-derived prop list.
pub(crate) fn pending_umami_event_props(
    window: &web_sys::Window,
    event_name: &str,
) -> Vec<(String, String)> {
    let Ok(pending) =
        js_sys::Reflect::get(window, &wasm_bindgen::JsValue::from_str("__umami_pending"))
    else {
        return Vec::new();
    };
    let Ok(pending) = pending.dyn_into::<js_sys::Array>() else {
        return Vec::new();
    };
    for index in 0..pending.length() {
        let entry = pending.get(index);
        let Ok(name) = js_sys::Reflect::get(&entry, &wasm_bindgen::JsValue::from_str("name"))
        else {
            continue;
        };
        if name.as_string().as_deref() != Some(event_name) {
            continue;
        }
        let Ok(data) = js_sys::Reflect::get(&entry, &wasm_bindgen::JsValue::from_str("data"))
        else {
            return Vec::new();
        };
        let Ok(data) = data.dyn_into::<js_sys::Object>() else {
            return Vec::new();
        };
        let mut props: Vec<(String, String)> = js_sys::Object::keys(&data)
            .iter()
            .filter_map(|key| {
                let key = key.as_string()?;
                let value =
                    js_sys::Reflect::get(&data, &wasm_bindgen::JsValue::from_str(&key)).ok()?;
                Some((key, value.as_string()?))
            })
            .collect();
        props.sort();
        return props;
    }
    Vec::new()
}

/// Warms the tokenizer and reports whether the test can observe it.
/// The dictionary corpus is seeded in CI: a failed load there must fail
/// the test instead of turning it into a green no-op. On an unseeded local
/// machine the skip stays legal (repo canon: skip instead of panic).
pub(crate) async fn require_tokenizer_or_skip(label: &str) -> bool {
    if crate::loaders::dictionary::ensure_tokenizer_loaded()
        .await
        .is_ok()
    {
        return true;
    }
    let message = format!("{label}: tokenizer dictionary unavailable");
    log_corpus_skip(&message);
    if option_env!("CI").is_some() {
        panic!("CI must have the tokenizer corpus: {message}");
    }
    false
}
