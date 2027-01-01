use leptos::prelude::*;
use leptos_meta::*;
use leptos_router::{components::*, path};

use crate::components::{Layout, NotFound};
use crate::content::Locale;
use crate::pages::*;

pub fn shell(_options: LeptosOptions) -> impl IntoView {
    view! {
        <!DOCTYPE html>
        <html>
            <head>
                <meta charset="utf-8" />
                <meta name="viewport" content="width=device-width, initial-scale=1.0" />
                <meta name="theme-color" content="#3d4535" />
                <meta name="msapplication-TileColor" content="#3d4535" />
                <meta name="msapplication-config" content="/browserconfig.xml" />
                <link rel="icon" href="/favicon.ico" sizes="16x16 32x32 48x48" />
                <link rel="icon" type="image/png" href="/favicon.png" />
                <link rel="apple-touch-icon" href="/apple-touch-icon.png" />
                // Fonts are self-hosted same-origin from /fonts/landing/
                // (@font-face rules in style/input.css); preload only the
                // two faces above the fold — the serif headline face and the
                // body face. The crossorigin attribute is REQUIRED for
                // as=font preloads even same-origin — without it browsers
                // fetch twice (the preload is discarded because the font
                // fetch is CORS-mode).
                // `as` is a Rust keyword: the plain `as=` attribute parses to
                // a checked method call and fails, and the `attr:` prefix is
                // rendered verbatim by leptos_macro's raw-element path — so
                // the attribute goes through the tachys custom-attribute
                // spread, which lands as a clean as="font" in the HTML.
                <link
                    rel="preload"
                    type="font/woff2"
                    crossorigin="anonymous"
                    href="/fonts/landing/cormorant-garamond-v21-cyrillic_latin-300.woff2"
                    {::leptos::tachys::html::attribute::custom::custom_attribute("as", "font")}
                />
                <link
                    rel="preload"
                    type="font/woff2"
                    crossorigin="anonymous"
                    href="/fonts/landing/noto-sans-latin-8f156ea6.woff2"
                    {::leptos::tachys::html::attribute::custom::custom_attribute("as", "font")}
                />
                <meta name="yandex-verification" content="95bbd9366a113be4" />
                <meta name="google-site-verification" content="8HXC9phyHedz5AeimJ12tIo7HtXXHrnm2ewE4Qm3zEw" />
                <meta name="msvalidate.01" content="36F67711155024DF2B7F9B5EBF72E9D0" />
                <MetaTags />
                // Click queue for declarative Umami events (uwuwu#2594
                // D-class): inline, before the deferred tracker tag, so
                // clicks landing before the tracker executes are queued
                // and flushed on arrival instead of lost to the
                // navigation. Logic lives in `umami_queue.js`
                // (include_str!); pinned by end2end's
                // `landing-umami-queue.test.ts`.
                <script inner_html=include_str!("umami_queue.js") />
                // Umami analytics (ADR-054; uwuwu#3138). Static tag: the
                // landing is never executed inside CI, so no build-time mute
                // gate is needed. This tag reports to the landing website
                // «Origa» — the app reports to its own website «Origa App».
                // `data-performance`/`data-errors` enable Core Web Vitals
                // and browser JS error collection (disclosed on /privacy).
                // `data-domains` restricts tracking to the production hosts,
                // `origa.jp` and its soft fallback `origa.uwuwu.net` (local
                // dev is not tracked); `data-do-not-track` respects the browser DNT
                // setting. Since uwuwu#3451 the tag lives on
                // umami.origa.jp and reports to the «Origa JP» website;
                // the «Origa» website keeps the history of the old domain.
                <script
                    defer
                    src="https://umami.origa.jp/script.js"
                    data-website-id="8d01049f-f967-4b45-a757-8412e3f12dfc"
                    data-host-url="https://umami.origa.jp"
                    data-domains="origa.jp,origa.uwuwu.net"
                    data-performance="true"
                    data-errors="true"
                    data-do-not-track="true"
                ></script>
            </head>
            <body class="min-h-screen paper-texture">
                <App />
            </body>
        </html>
    }
}

#[component]
pub fn App() -> impl IntoView {
    provide_meta_context();

    // Leaked once per process: the stylesheet URL is process-constant by
    // design (see the cache contract comment below).
    let css_href: &'static str = Box::leak(
        format!("/landing.processed.css?v={}", env!("LANDING_CSS_VERSION")).into_boxed_str(),
    );

    view! {
        // The `?v=` suffix is the immutable-cache contract for the stylesheet
        // (served with `max-age=31536000, immutable` in src/server.rs):
        // browsers keep it for a year and never revalidate. The tag is the
        // FNV hash of the built stylesheet itself (build.rs →
        // `LANDING_CSS_VERSION`), so every CSS change yields a new URL —
        // returning visitors can never keep stale CSS.
        <Stylesheet id="leptos" href=css_href />
        <Title text="Origa — Japanese Learning App" />
        <Router>
            <Routes fallback=NotFound>
                <ParentRoute path=path!("") view=move || view! { <Layout locale=Locale::En /> }>
                    <Route path=path!("") view=HomePage />
                    <Route path=path!("features") view=FeaturesPage />
                    <Route path=path!("compare") view=ComparePage />
                    <Route path=path!("content") view=IntegrationsPage />
                    <Route path=path!("download") view=DownloadPage />
                    <Route path=path!("privacy") view=PrivacyPage />
                    <Route path=path!("terms") view=TermsPage />
                    <Route path=path!("blog") view=BlogIndexPage />
                    <Route path=path!("assistant") view=AssistantPage />
                    <Route path=path!("blog/:slug") view=BlogPostPage />
                    <Route path=path!("docs") view=DocsIndexPage />
                    <Route path=path!("docs/:slug") view=DocsArticlePage />
                </ParentRoute>
                <ParentRoute path=path!("ru") view=move || view! { <Layout locale=Locale::Ru /> }>
                    <Route path=path!("") view=HomePage />
                    <Route path=path!("features") view=FeaturesPage />
                    <Route path=path!("compare") view=ComparePage />
                    <Route path=path!("content") view=IntegrationsPage />
                    <Route path=path!("download") view=DownloadPage />
                    <Route path=path!("privacy") view=PrivacyPage />
                    <Route path=path!("terms") view=TermsPage />
                    <Route path=path!("blog") view=BlogIndexPage />
                    <Route path=path!("assistant") view=AssistantPage />
                    <Route path=path!("blog/:slug") view=BlogPostPage />
                    <Route path=path!("docs") view=DocsIndexPage />
                    <Route path=path!("docs/:slug") view=DocsArticlePage />
                </ParentRoute>
                <ParentRoute path=path!("ko") view=move || view! { <Layout locale=Locale::Ko /> }>
                    <Route path=path!("") view=HomePage />
                    <Route path=path!("features") view=FeaturesPage />
                    <Route path=path!("compare") view=ComparePage />
                    <Route path=path!("content") view=IntegrationsPage />
                    <Route path=path!("download") view=DownloadPage />
                    <Route path=path!("privacy") view=PrivacyPage />
                    <Route path=path!("terms") view=TermsPage />
                    <Route path=path!("blog") view=BlogIndexPage />
                    <Route path=path!("assistant") view=AssistantPage />
                    <Route path=path!("blog/:slug") view=BlogPostPage />
                    <Route path=path!("docs") view=DocsIndexPage />
                    <Route path=path!("docs/:slug") view=DocsArticlePage />
                </ParentRoute>
                <ParentRoute path=path!("vi") view=move || view! { <Layout locale=Locale::Vi /> }>
                    <Route path=path!("") view=HomePage />
                    <Route path=path!("features") view=FeaturesPage />
                    <Route path=path!("compare") view=ComparePage />
                    <Route path=path!("content") view=IntegrationsPage />
                    <Route path=path!("download") view=DownloadPage />
                    <Route path=path!("privacy") view=PrivacyPage />
                    <Route path=path!("terms") view=TermsPage />
                    <Route path=path!("blog") view=BlogIndexPage />
                    <Route path=path!("assistant") view=AssistantPage />
                    <Route path=path!("blog/:slug") view=BlogPostPage />
                    <Route path=path!("docs") view=DocsIndexPage />
                    <Route path=path!("docs/:slug") view=DocsArticlePage />
                </ParentRoute>
                <ParentRoute path=path!("ja") view=move || view! { <Layout locale=Locale::Ja /> }>
                    <Route path=path!("") view=HomePage />
                    <Route path=path!("features") view=FeaturesPage />
                    <Route path=path!("compare") view=ComparePage />
                    <Route path=path!("content") view=IntegrationsPage />
                    <Route path=path!("download") view=DownloadPage />
                    <Route path=path!("privacy") view=PrivacyPage />
                    <Route path=path!("terms") view=TermsPage />
                    <Route path=path!("blog") view=BlogIndexPage />
                    <Route path=path!("assistant") view=AssistantPage />
                    <Route path=path!("blog/:slug") view=BlogPostPage />
                    <Route path=path!("docs") view=DocsIndexPage />
                    <Route path=path!("docs/:slug") view=DocsArticlePage />
                </ParentRoute>
            </Routes>
        </Router>
    }
}
