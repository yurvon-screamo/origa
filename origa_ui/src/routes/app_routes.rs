//! The route table and the shell chrome (sidebar, tab bar, bottom
//! padding) around the protected pages.

use leptos::prelude::*;
use leptos::task::spawn_local;
use leptos_router::components::*;
use leptos_router::hooks::use_location;
use leptos_router::path;
use origa::traits::UserRepository;

use crate::pages::{
    AccessConnections, AccessConsent, Counters, CountersDetail, Examples, Grammar, GrammarDetail,
    Home, Kanji, KanjiDetail, Lesson, Login, Onboarding, Phrases, Profile, Sets, WordDetail, Words,
};
use crate::store::auth_store::AuthStore;
use crate::store::connectivity::ConnectivityStore;
use crate::store::offline_bundle_store::OfflineBundleStore;
use crate::ui_components::{
    BottomTabBar, RecoveryBanner, Sidebar, bottom_nav_visible_for, is_nav_hidden_path,
};
use origa::domain::User;

use super::protected_route::ProtectedRoute;
use super::startup_pipeline::retry_load;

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

    let auth_store = expect_context::<AuthStore>();
    let repository = auth_store.repository().clone();
    let connectivity = expect_context::<ConnectivityStore>();
    let offline_bundle = expect_context::<OfflineBundleStore>();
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
            <RecoveryBanner on_retry=Callback::new(move |_| {
                retry_load(
                    auth_store.clone(),
                    repository.clone(),
                    connectivity.clone(),
                    offline_bundle.clone(),
                )
            }) />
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
                <Route path=path!("consent") view=AccessConsent />
                <Route path=path!("connections") view=AccessConnections />
            </Routes>
            <BottomTabBar test_id="bottom-tab" />
        </main>
    }
}
