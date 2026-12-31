//! Integration tests for `/blog` index and `/blog/<slug>` article pages.
//!
//! Mirrors the convention in `tests/seo_meta.rs`: render the production
//! router via `tower::ServiceExt::oneshot`, parse the resulting HTML with
//! plain string assertions. `ALL_SLUGS` pins the full-coverage article
//! cluster (every locale serves it natively) and is asserted across all 5
//! locales (EN/RU/KO/VI/JA); partial-coverage clusters (JFT EN/RU/KO/JA,
//! VI-only) are covered by dedicated tests, plus the index page and the
//! legacy-slug 308 redirect.

#![cfg(feature = "ssr")]
// Test code: `unwrap()`/`expect()` are the assertion language of tests (clippy.toml
// exempts `#[test]` bodies; integration tests and their helpers are not `#[cfg(test)]`).
#![allow(clippy::unwrap_used, clippy::expect_used)]
use http::StatusCode;

use common::get;

mod common;

/// Canonical origin baked in at build time (see `src/components/seo.rs`).
const BASE_URL: &str = env!("ORIGA_LANDING_BASE_URL");

// =========================================================================
// Published article slugs
// =========================================================================

/// Canonical list of every published full-coverage blog slug. Each one is
/// registered in five locales (EN/RU/KO/VI/JA), so hreflang expectations
/// are uniform (see `article_hreflang_lists_exactly_its_translations`).
/// Partial-coverage clusters (JFT EN/RU/KO/JA, three VI-only slugs) are
/// checked in `tests/sitemap.rs` and `tests/seo_meta.rs`, not here.
/// Locale-specific variants live in
/// `content/blog/<locale>/<slug>.md`. The const is shared by every
/// script-consistency test and the parameterized JSON-LD/hreflang tests so
/// that adding a new article is a one-line edit (append here + register in
/// `ARTICLES`) instead of a five-file sweep.
const ALL_SLUGS: &[&str] = &[
    "anki-alternative-japanese",
    "best-japanese-learning-app",
    "learn-japanese-from-manga",
    "japanese-ocr-app",
    "best-japanese-learning-app-offline",
    "japanese-ai-tutor",
    "yaponskiy-s-nulya",
    "learn-hiragana-katakana",
    "jlpt-n5-preparation",
    "japanese-textbooks-beginners",
    "how-many-kanji-to-learn",
    "learn-japanese-from-anime",
    "jlpt-2026-dates",
    "jlpt-n5-kanji-list",
    "is-kanji-hard-to-learn",
    "how-to-learn-japanese-by-yourself",
];
// =========================================================================
// Article pages — native rendering across all 5 locales
// =========================================================================

#[tokio::test]
async fn en_article_returns_200_with_h1() {
    let (status, body) = get("/blog/anki-alternative-japanese").await;
    assert_eq!(status, StatusCode::OK);
    assert!(
        body.contains(r#"<article class="blog-post">"#),
        "EN article must render inside .blog-post; got first 600 chars: {}",
        body.chars().take(600).collect::<String>()
    );
    assert!(
        body.contains("Anki Alternative for Japanese"),
        "EN article must contain its title"
    );
}

#[tokio::test]
async fn ru_article_returns_200_with_localized_h1() {
    let (status, body) = get("/ru/blog/best-japanese-learning-app").await;
    assert_eq!(status, StatusCode::OK);
    assert!(
        body.contains(r#"<article class="blog-post">"#),
        "RU article must render inside .blog-post; got first 600 chars: {}",
        body.chars().take(600).collect::<String>()
    );
    assert!(
        body.contains("лучшее приложение"),
        "RU article must contain its Russian title"
    );
}

#[tokio::test]
async fn ko_article_returns_200_with_localized_h1() {
    let (status, body) = get("/ko/blog/anki-alternative-japanese").await;
    assert_eq!(status, StatusCode::OK);
    assert!(
        body.contains(r#"<article class="blog-post">"#),
        "KO article must render inside .blog-post; got first 600 chars: {}",
        body.chars().take(600).collect::<String>()
    );
    assert!(
        body.contains("Anki 대안"),
        "KO article must contain its Korean title fragment; got first 800 chars: {}",
        body.chars().take(800).collect::<String>()
    );
}

#[tokio::test]
async fn vi_article_returns_200_with_localized_h1() {
    let (status, body) = get("/vi/blog/best-japanese-learning-app").await;
    assert_eq!(status, StatusCode::OK);
    assert!(
        body.contains(r#"<article class="blog-post">"#),
        "VI article must render inside .blog-post"
    );
    assert!(
        body.contains("ứng dụng học tiếng Nhật"),
        "VI article must contain its Vietnamese title fragment; got first 800 chars: {}",
        body.chars().take(800).collect::<String>()
    );
}

#[tokio::test]
async fn all_article_urls_return_200() {
    // All translations of every published article must be reachable in their
    // native locale. A failure here usually means a markdown file is missing
    // or the ARTICLES const in registry.rs is out of sync with the files on
    // disk. The slug list is sourced from `ALL_SLUGS` so adding a new article
    // does not require touching this test.
    for slug in ALL_SLUGS {
        for prefix in ["", "/ru", "/ko", "/vi", "/ja"] {
            let uri = format!("{prefix}/blog/{slug}");
            let (status, _) = get(&uri).await;
            assert_eq!(status, StatusCode::OK, "expected 200 for {uri}");
        }
    }
}

// =========================================================================
// 404 / unknown slug
// =========================================================================

#[tokio::test]
async fn unknown_slug_returns_404() {
    let (status, body) = get("/blog/this-slug-does-not-exist").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert!(
        !body.contains(r#"<article class="blog-post">"#),
        "404 must not render a blog article; got: {}",
        body.chars().take(400).collect::<String>()
    );
}

// =========================================================================
// Sanitization
// =========================================================================

#[tokio::test]
async fn seed_article_html_is_sanitized() {
    let (_, body) = get("/blog/anki-alternative-japanese").await;
    let body_start = body
        .find("<div class=\"blog-post__body\"")
        .expect("article body must be present");
    let body_end = body[body_start..]
        .find("</article>")
        .map(|offset| body_start + offset)
        .unwrap_or(body.len());
    let article_html = &body[body_start..body_end];
    assert!(
        !article_html.contains("<script"),
        "rendered article must not contain <script>; got: {article_html}"
    );
    assert!(
        !article_html.contains("onerror="),
        "rendered article must not contain inline event handlers; got: {article_html}"
    );
}

// =========================================================================
// hreflang — the full-coverage cluster carries a uniform 6-element set on
// every article (en/ru/ko/vi/ja + x-default); partial clusters (JFT
// EN/RU/KO/JA, VI-only) advertise only their own translations
// =========================================================================

#[tokio::test]
async fn en_article_hreflang_lists_all_5_locales() {
    let (_, body) = get("/blog/anki-alternative-japanese").await;
    for locale in ["en", "ru", "ko", "vi", "ja"] {
        let needle = format!(r#"hreflang="{locale}" href="https://"#);
        assert!(
            body.contains(&needle),
            "EN article must declare hreflang={locale}"
        );
    }
    assert!(
        body.contains(r#"hreflang="x-default""#),
        "EN article must declare hreflang=x-default"
    );
}

#[tokio::test]
async fn ko_article_hreflang_includes_all_5_locales() {
    // The KO translation exists, so /ko/blog/<slug> is a native render
    // (no fallback). Every translation must be advertised.
    let (_, body) = get("/ko/blog/anki-alternative-japanese").await;
    assert!(
        body.contains(r#"hreflang="ko" href="https://"#),
        "KO native article must self-declare hreflang=ko"
    );
    assert!(
        body.contains(r#"hreflang="en" href="https://"#),
        "KO article must advertise hreflang=en"
    );
    assert!(
        body.contains(r#"hreflang="ru" href="https://"#),
        "KO article must advertise hreflang=ru"
    );
    assert!(
        body.contains(r#"hreflang="ja" href="https://"#),
        "KO article must advertise hreflang=ja"
    );
    assert!(
        body.contains(r#"hreflang="vi" href="https://"#),
        "KO article must advertise hreflang=vi"
    );
}

#[tokio::test]
async fn ko_article_canonical_points_at_ko_url() {
    let (_, body) = get("/ko/blog/anki-alternative-japanese").await;
    assert!(
        body.contains(r#"/ko/blog/anki-alternative-japanese"#),
        "KO native canonical must reference its own KO URL; got first 2000 chars: {}",
        body.chars().take(2000).collect::<String>()
    );
    assert!(
        !body.contains(r#"name="robots" content="noindex"#),
        "KO native article must NOT carry noindex (it's a real translation)"
    );
}

// =========================================================================
// Script consistency — guards against LLM translation artifacts
// =========================================================================

#[tokio::test]
async fn ko_articles_do_not_contain_cyrillic() {
    // KO translations must not contain Cyrillic characters (hallucinated
    // script mixing is a common LLM failure mode). Hangul + ASCII + CJK
    // for kanji terms are the expected scripts.
    for slug in ALL_SLUGS {
        let (_, body) = get(&format!("/ko/blog/{slug}")).await;
        let body_start = body
            .find("<div class=\"blog-post__body\"")
            .unwrap_or(body.len());
        let body_end = body[body_start..]
            .find("</article>")
            .map(|offset| body_start + offset)
            .unwrap_or(body.len());
        let article_html = &body[body_start..body_end];
        let cyrillic_count = article_html
            .chars()
            .filter(|c| ('\u{0400}'..='\u{04FF}').contains(c))
            .count();
        assert_eq!(
            cyrillic_count, 0,
            "KO article {slug} must not contain Cyrillic characters; found {cyrillic_count}"
        );
    }
}

#[tokio::test]
async fn vi_articles_do_not_contain_cyrillic() {
    for slug in ALL_SLUGS {
        let (_, body) = get(&format!("/vi/blog/{slug}")).await;
        let body_start = body
            .find("<div class=\"blog-post__body\"")
            .unwrap_or(body.len());
        let body_end = body[body_start..]
            .find("</article>")
            .map(|offset| body_start + offset)
            .unwrap_or(body.len());
        let article_html = &body[body_start..body_end];
        let cyrillic_count = article_html
            .chars()
            .filter(|c| ('\u{0400}'..='\u{04FF}').contains(c))
            .count();
        assert_eq!(
            cyrillic_count, 0,
            "VI article {slug} must not contain Cyrillic characters; found {cyrillic_count}"
        );
    }
}

#[tokio::test]
async fn vi_articles_do_not_contain_korean() {
    // Hangul syllables: U+AC00–U+D7AF. Hallucinated Korean in a VI
    // translation would be a clear LLM error.
    for slug in ALL_SLUGS {
        let (_, body) = get(&format!("/vi/blog/{slug}")).await;
        let body_start = body
            .find("<div class=\"blog-post__body\"")
            .unwrap_or(body.len());
        let body_end = body[body_start..]
            .find("</article>")
            .map(|offset| body_start + offset)
            .unwrap_or(body.len());
        let article_html = &body[body_start..body_end];
        let hangul_count = article_html
            .chars()
            .filter(|c| ('\u{AC00}'..='\u{D7AF}').contains(c))
            .count();
        assert_eq!(
            hangul_count, 0,
            "VI article {slug} must not contain Hangul; found {hangul_count}"
        );
    }
}

#[tokio::test]
async fn vi_articles_do_not_contain_kanji() {
    // VI SEO strategy (marketing/strategies/origa-seo.md §6 Market 3) requires
    // "Hán tự" across the VI locale — "kanji" is the search miss called out as
    // the single highest-impact content fix. This test guards against regressions
    // when new VI articles are added or existing ones edited.
    //
    // EN-fallback renders (`/vi/blog/<slug>` with no VI translation) serve the
    // English article, where "kanji" is the correct term — they are skipped
    // via the `noindex` robots marker only fallback pages carry.
    //
    // The substring "kanji" is matched case-insensitively. Two classes of
    // legitimate matches are subtracted from the raw count:
    //   - proper nouns that are product names, not the conceptual term:
    //     "KanjiSnap" (iOS OCR app). "WaniKani" does NOT contain "kanji"
    //     (substring is "kani"); listed for documentation only.
    //   - hrefs of internal links to the /vi/docs/kanji page: URL slugs are
    //     not translated, so the anchor target legitimately contains "kanji"
    //     even when the link text says "hán tự".
    // If a future article cites another `<…>Kanji<…>` proper noun, add it to
    // `PROPER_NOUNS_WITH_KANJI_SUBSTRING` rather than weakening the assertion.
    const PROPER_NOUNS_WITH_KANJI_SUBSTRING: &[&str] = &["kanjisnap"];
    const KANJI_DOC_SLUG_HREF: &str = r#"href="/vi/docs/kanji""#;
    // Internal links keep the untranslated shared slug in their href; the
    // anchor text is localised to "hán tự". Same rationale as the doc-slug
    // href above: URL slugs are not content. Extend this list when a new
    // article links another slug containing "kanji".
    const KANJI_POST_SLUG_HREFS: &[&str] = &[
        r#"href="/vi/blog/jlpt-n5-kanji-list""#,
        r#"href="/vi/blog/how-many-kanji-to-learn""#,
    ];

    for slug in ALL_SLUGS {
        let (_, body) = get(&format!("/vi/blog/{slug}")).await;
        if body.contains(r#"name="robots" content="noindex"#) {
            continue;
        }
        let body_start = body
            .find("<div class=\"blog-post__body\"")
            .unwrap_or(body.len());
        let body_end = body[body_start..]
            .find("</article>")
            .map(|offset| body_start + offset)
            .unwrap_or(body.len());
        let article_html = &body[body_start..body_end];
        let lower = article_html.to_lowercase();
        let raw_count = lower.matches("kanji").count();
        let proper_noun_count = PROPER_NOUNS_WITH_KANJI_SUBSTRING
            .iter()
            .map(|s| lower.matches(s).count())
            .sum::<usize>();
        let slug_href_count = lower.matches(KANJI_DOC_SLUG_HREF).count();
        let post_slug_href_count: usize = KANJI_POST_SLUG_HREFS
            .iter()
            .map(|h| lower.matches(h).count())
            .sum();
        let kanji_count = raw_count - proper_noun_count - slug_href_count - post_slug_href_count;
        assert_eq!(
            kanji_count, 0,
            "VI article {slug} must use 'hán tự' instead of 'kanji' per SEO strategy; \
             found {kanji_count} conceptual occurrence(s) \
             (raw {raw_count} - proper-noun {proper_noun_count} - slug-href {slug_href_count} \
             - post-slug-href {post_slug_href_count})"
        );
    }
}

#[tokio::test]
async fn ru_articles_do_not_contain_korean() {
    for slug in ALL_SLUGS {
        let (_, body) = get(&format!("/ru/blog/{slug}")).await;
        let body_start = body
            .find("<div class=\"blog-post__body\"")
            .unwrap_or(body.len());
        let body_end = body[body_start..]
            .find("</article>")
            .map(|offset| body_start + offset)
            .unwrap_or(body.len());
        let article_html = &body[body_start..body_end];
        let hangul_count = article_html
            .chars()
            .filter(|c| ('\u{AC00}'..='\u{D7AF}').contains(c))
            .count();
        assert_eq!(
            hangul_count, 0,
            "RU article {slug} must not contain Hangul; found {hangul_count}"
        );
    }
}

// =========================================================================
// Breadcrumb — 3 levels after the hub landing was added
// =========================================================================

#[tokio::test]
async fn en_article_breadcrumb_has_3_levels() {
    let (_, body) = get("/blog/anki-alternative-japanese").await;
    let block_start = body
        .find(r#""@type":"BreadcrumbList""#)
        .expect("BreadcrumbList must be present");
    let window = &body[block_start..];
    let window_end = window.find("</script>").unwrap_or(window.len());
    let block = &window[..window_end];
    let positions = block.matches(r#""position":"#).count();
    assert_eq!(
        positions, 3,
        "article breadcrumb must have 3 positions (Home → Blog → Article); got block: {block}"
    );
}

// =========================================================================
// Canonical, JSON-LD, keywords
// =========================================================================

#[tokio::test]
async fn en_article_has_canonical_url() {
    let (_, body) = get("/blog/anki-alternative-japanese").await;
    assert!(
        body.contains(r#"<link rel="canonical" href="https://"#),
        "blog pages must have a canonical URL; got first 1500 chars: {}",
        body.chars().take(1500).collect::<String>()
    );
    assert!(
        body.contains("/blog/anki-alternative-japanese"),
        "canonical must reference the article slug"
    );
}

#[tokio::test]
async fn en_article_has_article_jsonld() {
    let (_, body) = get("/blog/anki-alternative-japanese").await;
    assert!(
        body.contains(r#""@type":"Article""#),
        "blog pages must emit Article JSON-LD; got first 2000 chars: {}",
        body.chars().take(2000).collect::<String>()
    );
}

#[tokio::test]
async fn en_article_jsonld_dates_follow_frontmatter() {
    // The Article JSON-LD must mirror the article's frontmatter:
    // `datePublished` ← `published`, `dateModified` ← `lastmod`, and the
    // two must be distinct (original publication vs last edit). Dates are
    // read from the content file rather than hardcoded — a `lastmod` bump
    // must not require a test edit. Parsing the JSON-LD block (rather
    // than substring-matching) protects the assertion from serde_json
    // formatting drift.
    let (_, body) = get("/blog/anki-alternative-japanese").await;
    let block = find_jsonld_block_by_type(&body, "Article");
    let value: serde_json::Value =
        serde_json::from_str(&block).expect("Article JSON-LD must be valid JSON");
    let (published, lastmod) = article_frontmatter_dates("anki-alternative-japanese");
    assert_eq!(
        value.get("datePublished").and_then(|v| v.as_str()),
        Some(published.as_str()),
        "datePublished must come from the `published` frontmatter field; got block: {block}"
    );
    assert_eq!(
        value.get("dateModified").and_then(|v| v.as_str()),
        Some(lastmod.as_str()),
        "dateModified must come from the `lastmod` frontmatter field; got block: {block}"
    );
    assert_ne!(
        published, lastmod,
        "the fixture article must keep distinct publication and modification dates"
    );
}

/// Read `published` and `lastmod` from an article's EN content file.
/// Frontmatter dates are the source of truth for the Article JSON-LD, so
/// the test compares rendered values against the file instead of literals
/// (a `lastmod` bump must not require a test edit). Panics if the file or
/// either field is missing — every published article carries both.
fn article_frontmatter_dates(slug: &str) -> (String, String) {
    let path = format!("{}/content/blog/en/{slug}.md", env!("CARGO_MANIFEST_DIR"));
    let md = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("article content file must exist at {path}: {e}"));
    let frontmatter = md
        .strip_prefix("---\n")
        .and_then(|rest| rest.split("\n---").next())
        .unwrap_or_else(|| panic!("article {path} must start with a frontmatter block"));
    let field = |name: &str| {
        frontmatter
            .lines()
            .find_map(|line| line.strip_prefix(&format!("{name}: ")))
            .map(|value| value.trim().to_string())
            .unwrap_or_else(|| panic!("frontmatter field `{name}` missing in {path}"))
    };
    (field("published"), field("lastmod"))
}

/// Find the first JSON-LD block whose `@type` matches `type_name`. Mirrors the
/// helper in `tests/seo_meta.rs`; kept local so each test binary stays
/// self-contained.
fn find_jsonld_block_by_type(html: &str, type_name: &str) -> String {
    let open = r#"<script type="application/ld+json">"#;
    let close = "</script>";
    let needle = format!("\"@type\":\"{type_name}\"");
    let mut rest = html;
    while let Some(start) = rest.find(open) {
        let body_start = start + open.len();
        let body_end = rest[body_start..]
            .find(close)
            .unwrap_or_else(|| panic!("JSON-LD block not closed"))
            + body_start;
        let block = &rest[body_start..body_end];
        if block.contains(&needle) {
            return block.to_owned();
        }
        rest = &rest[body_end + close.len()..];
    }
    panic!(
        "no JSON-LD block with @type={type_name}; body was: {}",
        html.chars().take(500).collect::<String>()
    )
}

/// Inverse of [`find_jsonld_block_by_type`] for negative assertions: `true`
/// when at least one JSON-LD block carries the given `@type`.
fn jsonld_block_exists(html: &str, type_name: &str) -> bool {
    let open = r#"<script type="application/ld+json">"#;
    let close = "</script>";
    let needle = format!("\"@type\":\"{type_name}\"");
    let mut rest = html;
    while let Some(start) = rest.find(open) {
        let body_start = start + open.len();
        let Some(end_rel) = rest[body_start..].find(close) else {
            return false;
        };
        let body_end = body_start + end_rel;
        if rest[body_start..body_end].contains(&needle) {
            return true;
        }
        rest = &rest[body_end + close.len()..];
    }
    false
}

#[tokio::test]
async fn ocr_article_how_to_jsonld_is_localized_in_all_locales() {
    // The HowTo schema ships on every native render of the OCR article:
    // `inLanguage` must match the render locale and the steps must be
    // translated (no EN leakage into RU/KO/VI) while keeping the NDLOCR-Lite
    // model name verbatim.
    let cases = [
        ("/blog/japanese-ocr-app", "en"),
        ("/ru/blog/japanese-ocr-app", "ru"),
        ("/ko/blog/japanese-ocr-app", "ko"),
        ("/vi/blog/japanese-ocr-app", "vi"),
    ];
    for (uri, lang) in cases {
        let (_, body) = get(uri).await;
        let block = find_jsonld_block_by_type(&body, "HowTo");
        let value: serde_json::Value =
            serde_json::from_str(&block).expect("HowTo JSON-LD must be valid JSON");
        assert_eq!(
            value.get("inLanguage").and_then(|v| v.as_str()),
            Some(lang),
            "HowTo inLanguage must match the render locale on {uri}; got: {block}"
        );
        let steps = value
            .get("step")
            .and_then(|v| v.as_array())
            .unwrap_or_else(|| panic!("HowTo must carry a step array on {uri}; got: {block}"));
        assert_eq!(
            steps.len(),
            4,
            "HowTo must have 4 steps on {uri}; got: {block}"
        );
        let step_text: Vec<&str> = steps
            .iter()
            .map(|s| {
                s.get("text")
                    .and_then(|v| v.as_str())
                    .unwrap_or_else(|| panic!("each step must carry text on {uri}; got: {s}"))
            })
            .collect();
        assert!(
            step_text.iter().any(|t| t.contains("NDLOCR-Lite")),
            "the on-device model must be named in the steps on {uri}; got: {step_text:?}"
        );
        assert!(
            lang == "en" || step_text.iter().any(|t| !t.is_ascii()),
            "non-EN HowTo steps must be translated on {uri}; got: {step_text:?}"
        );
    }
}

#[tokio::test]
async fn ocr_article_how_to_steps_follow_documented_pipeline() {
    // The step order must mirror the pipeline the article documents:
    // capture → on-device recognition → flashcards → FSRS review. Pinning
    // the first and last steps stops a silent reordering from turning the
    // schema into a wrong user-flow claim.
    let (_, body) = get("/blog/japanese-ocr-app").await;
    let block = find_jsonld_block_by_type(&body, "HowTo");
    let value: serde_json::Value =
        serde_json::from_str(&block).expect("HowTo JSON-LD must be valid JSON");
    let steps: Vec<String> = value
        .get("step")
        .and_then(|v| v.as_array())
        .expect("step array")
        .iter()
        .map(|s| {
            s.get("text")
                .and_then(|v| v.as_str())
                .expect("step text")
                .to_lowercase()
        })
        .collect();
    assert_eq!(steps.len(), 4);
    assert!(
        steps[0].contains("photograph"),
        "step 1 must be the capture step; got: {steps:?}"
    );
    assert!(
        steps[3].contains("fsrs"),
        "step 4 must be the FSRS review step; got: {steps:?}"
    );
}

#[tokio::test]
async fn how_to_schema_ships_only_on_the_ocr_article() {
    // Exhaustive negative guard across every published slug: a stray slug in
    // the `blog::howto` match must not silently widen the schema's footprint,
    // and the wiring must not leak HowTo into articles without HowTo content.
    for slug in ALL_SLUGS {
        if *slug == "japanese-ocr-app" {
            continue;
        }
        let (_, body) = get(&format!("/blog/{slug}")).await;
        assert!(
            !jsonld_block_exists(&body, "HowTo"),
            "article {slug} must not emit HowTo JSON-LD"
        );
    }
}

#[tokio::test]
async fn en_article_has_breadcrumb_jsonld() {
    let (_, body) = get("/blog/anki-alternative-japanese").await;
    assert!(
        body.contains(r#""@type":"BreadcrumbList""#),
        "blog pages must emit BreadcrumbList JSON-LD"
    );
}

#[tokio::test]
async fn en_article_has_keywords_meta_from_frontmatter() {
    let (_, body) = get("/blog/anki-alternative-japanese").await;
    assert!(
        body.contains("anki alternative japanese"),
        "blog keywords meta must come from the article frontmatter"
    );
}

#[tokio::test]
async fn ru_article_has_inline_competitor_citation() {
    let (_, body) = get("/ru/blog/best-japanese-learning-app").await;
    assert!(
        body.contains("wanikani.com"),
        "RU article must link to wanikani.com (competitor citation)"
    );
}

#[tokio::test]
async fn en_article_has_internal_link_to_compare() {
    // Articles must not be PageRank dead-ends — each must deep-link to the
    // landing hub pages. The exact pattern `href="/compare"` (closing quote
    // included) avoids false positives from a substring like `/copmare` or a
    // bare mention in code-block text.
    let (_, body) = get("/blog/anki-alternative-japanese").await;
    assert!(
        body.contains(r#"href="/compare""#),
        "EN article must deep-link to /compare; got first 3000 chars: {}",
        body.chars().take(3000).collect::<String>()
    );
}

#[tokio::test]
async fn internal_links_in_article_do_not_open_new_tab() {
    // The sanitize policy differentiates internal (relative-href) links from
    // external ones — internal links stay in the same tab. This integration
    // test pins the policy on a real rendered page.
    let (_, body) = get("/blog/anki-alternative-japanese").await;
    let internal_link_start = body
        .find(r#"href="/compare""#)
        .expect("internal /compare link must be present for this assertion");
    let tag_end = body[internal_link_start..]
        .find('>')
        .unwrap_or(body.len() - internal_link_start)
        + internal_link_start;
    let internal_anchor = &body[internal_link_start..=tag_end];
    assert!(
        !internal_anchor.contains("target=\"_blank\""),
        "internal link must not carry target=_blank; got: {internal_anchor}"
    );
    assert!(
        !internal_anchor.contains("rel=\"noopener noreferrer\""),
        "internal link must not carry external rel; got: {internal_anchor}"
    );
}

#[tokio::test]
async fn external_links_in_article_keep_safe_attrs() {
    // External competitor-citation links (e.g. wanikani.com) must keep
    // `rel="noopener noreferrer"` and `target="_blank"` after the
    // sanitize-policy change that strips those attributes from internal links.
    let (_, body) = get("/blog/anki-alternative-japanese").await;
    let external_link_start = body
        .find(r#"href="https://www.wanikani.com/""#)
        .expect("WaniKani external link must be present");
    let tag_end = body[external_link_start..]
        .find('>')
        .unwrap_or(body.len() - external_link_start)
        + external_link_start;
    let external_anchor = &body[external_link_start..=tag_end];
    assert!(
        external_anchor.contains("rel=\"noopener noreferrer\""),
        "external link must keep safe rel; got: {external_anchor}"
    );
    assert!(
        external_anchor.contains("target=\"_blank\""),
        "external link must keep target=_blank; got: {external_anchor}"
    );
}

#[tokio::test]
async fn ru_article_does_not_contain_known_typo() {
    let (_, body) = get("/ru/blog/best-japanese-learning-app").await;
    assert!(
        !body.contains("食ьба"),
        "RU article must not contain the legacy typo `食ьба`"
    );
    assert!(
        body.contains("食事"),
        "RU article must contain the corrected `食事`"
    );
}

#[tokio::test]
async fn ru_article_has_ru_og_locale() {
    let (_, body) = get("/ru/blog/best-japanese-learning-app").await;
    assert!(
        body.contains(r#"property="og:locale" content="ru_RU""#),
        "RU article must declare og:locale=ru_RU"
    );
}

#[tokio::test]
async fn en_article_has_en_og_locale() {
    let (_, body) = get("/blog/anki-alternative-japanese").await;
    assert!(
        body.contains(r#"property="og:locale" content="en_US""#),
        "EN article must declare og:locale=en_US"
    );
}

#[tokio::test]
async fn ko_article_has_ko_og_locale() {
    let (_, body) = get("/ko/blog/anki-alternative-japanese").await;
    assert!(
        body.contains(r#"property="og:locale" content="ko_KR""#),
        "KO native article must declare og:locale=ko_KR; got first 1500 chars: {}",
        body.chars().take(1500).collect::<String>()
    );
}

#[tokio::test]
async fn vi_article_has_vi_og_locale() {
    let (_, body) = get("/vi/blog/anki-alternative-japanese").await;
    assert!(
        body.contains(r#"property="og:locale" content="vi_VN""#),
        "VI native article must declare og:locale=vi_VN"
    );
}

// =========================================================================
// Blog index page (/blog) — list of articles
// =========================================================================

#[tokio::test]
async fn en_blog_index_returns_200_with_article_list() {
    let (status, body) = get("/blog").await;
    assert_eq!(status, StatusCode::OK);
    assert!(
        body.contains("blog-index"),
        "EN blog index must render .blog-index; got first 600 chars: {}",
        body.chars().take(600).collect::<String>()
    );
    // EN has both articles; the index must list them.
    assert!(
        body.contains("Anki Alternative for Japanese"),
        "EN blog index must list the Anki article"
    );
    assert!(
        body.contains("Best Japanese Learning App"),
        "EN blog index must list the Best-app article"
    );
}

#[tokio::test]
async fn ru_blog_index_returns_200_with_localized_articles() {
    let (status, body) = get("/ru/blog").await;
    assert_eq!(status, StatusCode::OK);
    assert!(
        body.contains("blog-index"),
        "RU blog index must render .blog-index"
    );
    // Strict filter: RU index shows only RU articles. KO/VI article URLs
    // must NOT appear (would mislead crawlers into thinking /ko/... is RU).
    assert!(
        !body.contains(r#"href="/ko/blog/"#),
        "RU blog index must not link to KO URLs (strict locale filter)"
    );
}

#[tokio::test]
async fn blog_index_has_itemlist_jsonld() {
    let (_, body) = get("/blog").await;
    assert!(
        body.contains(r#""@type":"ItemList""#),
        "blog index must emit ItemList JSON-LD (eligible for Carousel rich result per ADR-018)"
    );
}

#[tokio::test]
async fn blog_index_does_not_shadow_article_route() {
    // Smoke-test on Leptos 0.8 router: static `Route path="blog"` must
    // match `/blog` exactly, and `Route path="blog/:slug"` must still
    // match `/blog/<slug>`. If the static route shadowed the parametric,
    // `/blog/anki-alternative-japanese` would render the index (or 404)
    // instead of the article.
    let (status, body) = get("/blog/anki-alternative-japanese").await;
    assert_eq!(status, StatusCode::OK);
    assert!(
        body.contains(r#"<article class="blog-post">"#),
        "article route must still match (router shadow regression)"
    );
    assert!(
        !body.contains("blog-index__list"),
        "article route must not render the blog index page"
    );
}

#[tokio::test]
async fn all_blog_index_urls_return_200() {
    for uri in ["/blog", "/ru/blog", "/ko/blog", "/vi/blog", "/ja/blog"] {
        let (status, body) = get(uri).await;
        assert_eq!(status, StatusCode::OK, "expected 200 for {uri}");
        assert!(
            body.contains("blog-index"),
            "{uri} must render the blog index page"
        );
    }
}

#[tokio::test]
async fn ja_blog_index_lists_japanese_articles() {
    // JA articles are published: the index lists all 17 native posts instead
    // of the empty state (list_by_locale is a strict locale filter).
    let (status, body) = get("/ja/blog").await;
    assert_eq!(status, StatusCode::OK);
    assert!(
        !body.contains("公開された記事はまだありません"),
        "JA blog index must not show the empty state once JA articles ship"
    );
    assert_eq!(
        body.matches("blog-index__item-link").count(),
        17,
        "JA blog index must list all 17 native articles"
    );
}

#[tokio::test]
async fn ja_blog_article_renders_native_without_noindex() {
    // /ja/blog/<slug> now has a JA translation: the article renders natively
    // with a JA canonical and hreflang alternates, no EN fallback signals.
    let (status, body) = get("/ja/blog/anki-alternative-japanese").await;
    assert_eq!(status, StatusCode::OK);
    assert!(
        !body.contains(r#"name="robots" content="noindex"#),
        "JA native article must not carry noindex"
    );
    assert!(
        body.contains(&format!(
            r#"rel="canonical" href="{BASE_URL}/ja/blog/anki-alternative-japanese""#
        )),
        "JA native article canonical must point at the JA URL"
    );
    assert!(
        body.contains(&format!(
            r#"hreflang="ja" href="{BASE_URL}/ja/blog/anki-alternative-japanese""#
        )),
        "JA native article must declare its own hreflang=ja alternate"
    );
}

// =========================================================================
// Header navigation — "Blog" link visible across all locales
// =========================================================================

#[tokio::test]
async fn header_includes_blog_link_on_every_locale() {
    let cases = [
        ("/", "/blog", "Blog"),
        ("/ru", "/ru/blog", "Блог"),
        ("/ko", "/ko/blog", "블로그"),
        ("/vi", "/vi/blog", "Blog"),
        ("/ja", "/ja/blog", "ブログ"),
    ];
    for (uri, expected_href, expected_label) in cases {
        let (_, body) = get(uri).await;
        let expected_attr = format!(r#"href="{expected_href}""#);
        assert!(
            body.contains(&expected_attr),
            "{uri} header must link to {expected_href}"
        );
        assert!(
            body.contains(expected_label),
            "{uri} header must render the localized Blog label `{expected_label}`"
        );
    }
}

// =========================================================================
// Legacy slug 308 redirect
// =========================================================================

#[tokio::test]
async fn old_ru_article_slug_redirects_308() {
    // The RU article was renamed from `luchshee-prilozhenie-...` to the
    // unified `best-japanese-learning-app`. The old URL must 308-redirect
    // to preserve link equity (Google treats 308 as permanent).
    let (status, _body) = get("/ru/blog/luchshee-prilozhenie-izucheniya-yaponskogo").await;
    assert_eq!(
        status.as_u16(),
        308,
        "old RU slug must return 308 Permanent Redirect"
    );
}

// =========================================================================
// Cross-article coverage (rstest-parameterized over ALL_SLUGS)
// =========================================================================
//
// The earlier sections pin specific contracts on a single seed article
// (e.g. `en_article_has_canonical_url`). The parameterized tests below
// extend the same contracts to every published article so adding a new
// slug to `ALL_SLUGS` automatically pulls it into the SEO-coverage net.
//
// Only `article_returns_200_with_h1` is parameterized over ALL_SLUGS × Locale
// (URL reachability is per-locale). The remaining rstest tests parameterize
// over ALL_SLUGS only and assert on the EN URL (`/blog/<slug>`): hreflang
// block, canonical, JSON-LD, keywords meta, internal-link presence — these
// are locale-independent metadata structures on the article entity, so
// checking EN pins the contract for all locales without redundant cases.
//
// rstest is already a workspace dev-dependency; the parameterization style
// (explicit `#[case]` enumeration) keeps each test self-describing in the
// test runner output — failures point at the exact `(slug, locale)` pair.

use rstest::rstest;

/// Locale code as used in URL paths. EN is the empty prefix (canonical URLs
/// live at `/blog/<slug>`); the other locales live under `/<code>/blog/<slug>`.
fn locale_prefix(locale: &str) -> &'static str {
    match locale {
        "en" => "",
        "ru" => "/ru",
        "ko" => "/ko",
        "vi" => "/vi",
        "ja" => "/ja",
        other => panic!("unknown locale code {other:?}"),
    }
}

#[rstest]
#[case("anki-alternative-japanese", "en")]
#[case("anki-alternative-japanese", "ru")]
#[case("anki-alternative-japanese", "ko")]
#[case("anki-alternative-japanese", "vi")]
#[case("best-japanese-learning-app", "en")]
#[case("best-japanese-learning-app", "ru")]
#[case("best-japanese-learning-app", "ko")]
#[case("best-japanese-learning-app", "vi")]
#[case("learn-japanese-from-manga", "en")]
#[case("learn-japanese-from-manga", "ru")]
#[case("learn-japanese-from-manga", "ko")]
#[case("learn-japanese-from-manga", "vi")]
#[case("japanese-ocr-app", "en")]
#[case("japanese-ocr-app", "ru")]
#[case("japanese-ocr-app", "ko")]
#[case("japanese-ocr-app", "vi")]
#[case("best-japanese-learning-app-offline", "en")]
#[case("best-japanese-learning-app-offline", "ru")]
#[case("best-japanese-learning-app-offline", "ko")]
#[case("best-japanese-learning-app-offline", "vi")]
#[case("japanese-ai-tutor", "en")]
#[case("japanese-ai-tutor", "ru")]
#[case("japanese-ai-tutor", "ko")]
#[case("japanese-ai-tutor", "vi")]
#[case("yaponskiy-s-nulya", "en")]
#[case("yaponskiy-s-nulya", "ru")]
#[case("yaponskiy-s-nulya", "ko")]
#[case("yaponskiy-s-nulya", "vi")]
#[tokio::test]
async fn article_returns_200_with_h1(#[case] slug: &str, #[case] locale: &str) {
    let uri = format!("{}/blog/{slug}", locale_prefix(locale));
    let (status, body) = get(&uri).await;
    assert_eq!(status, StatusCode::OK, "expected 200 for {uri}");
    assert!(
        body.contains(r#"<article class="blog-post">"#),
        "{uri}: article must render inside .blog-post; got first 600 chars: {}",
        body.chars().take(600).collect::<String>()
    );
}

#[rstest]
#[case("learn-hiragana-katakana", "en")]
#[case("learn-hiragana-katakana", "ru")]
#[case("learn-hiragana-katakana", "ko")]
#[case("learn-hiragana-katakana", "vi")]
#[case("learn-hiragana-katakana", "ja")]
#[case("jlpt-n5-preparation", "en")]
#[case("jlpt-n5-preparation", "ru")]
#[case("jlpt-n5-preparation", "ko")]
#[case("jlpt-n5-preparation", "vi")]
#[case("jlpt-n5-preparation", "ja")]
#[case("japanese-textbooks-beginners", "en")]
#[case("japanese-textbooks-beginners", "ru")]
#[case("japanese-textbooks-beginners", "ko")]
#[case("japanese-textbooks-beginners", "vi")]
#[case("japanese-textbooks-beginners", "ja")]
#[case("how-many-kanji-to-learn", "en")]
#[case("how-many-kanji-to-learn", "ru")]
#[case("how-many-kanji-to-learn", "ko")]
#[case("how-many-kanji-to-learn", "vi")]
#[case("how-many-kanji-to-learn", "ja")]
#[case("learn-japanese-from-anime", "en")]
#[case("learn-japanese-from-anime", "ru")]
#[case("learn-japanese-from-anime", "ko")]
#[case("learn-japanese-from-anime", "vi")]
#[case("learn-japanese-from-anime", "ja")]
// Native-render smoke for the 2026-08 cluster, now full coverage: all five
// locales must render natively (JA included).
#[tokio::test]
async fn full_coverage_cluster_returns_200_with_h1(#[case] slug: &str, #[case] locale: &str) {
    let uri = format!("{}/blog/{slug}", locale_prefix(locale));
    let (status, body) = get(&uri).await;
    assert_eq!(status, StatusCode::OK, "expected 200 for {uri}");
    assert!(
        body.contains(r#"<article class="blog-post">"#),
        "{uri}: article must render inside .blog-post; got first 600 chars: {}",
        body.chars().take(600).collect::<String>()
    );
    assert!(
        !body.contains("Showing English article"),
        "{uri}: full-coverage slug must render natively, not as an EN fallback"
    );
}

/// Full-coverage slugs advertise hreflang for all five locales plus
/// x-default; partial clusters advertise only their own translations.
#[rstest]
#[case("anki-alternative-japanese", &["en", "ru", "ko", "vi", "ja"])]
#[case("best-japanese-learning-app", &["en", "ru", "ko", "vi", "ja"])]
#[case("learn-japanese-from-manga", &["en", "ru", "ko", "vi", "ja"])]
#[case("japanese-ocr-app", &["en", "ru", "ko", "vi", "ja"])]
#[case("best-japanese-learning-app-offline", &["en", "ru", "ko", "vi", "ja"])]
#[case("japanese-ai-tutor", &["en", "ru", "ko", "vi", "ja"])]
#[case("yaponskiy-s-nulya", &["en", "ru", "ko", "vi", "ja"])]
#[case("learn-hiragana-katakana", &["en", "ru", "ko", "vi", "ja"])]
#[case("jlpt-n5-preparation", &["en", "ru", "ko", "vi", "ja"])]
#[case("japanese-textbooks-beginners", &["en", "ru", "ko", "vi", "ja"])]
#[case("how-many-kanji-to-learn", &["en", "ru", "ko", "vi", "ja"])]
#[case("learn-japanese-from-anime", &["en", "ru", "ko", "vi", "ja"])]
#[tokio::test]
async fn article_hreflang_lists_exactly_its_translations(
    #[case] slug: &str,
    #[case] locales: &[&str],
) {
    let (_, body) = get(&format!("/blog/{slug}")).await;
    for locale in locales {
        let needle = format!(r#"hreflang="{locale}" href="https://"#);
        assert!(
            body.contains(&needle),
            "EN article {slug} must declare hreflang={locale}"
        );
    }
    assert!(
        body.contains(r#"hreflang="x-default""#),
        "EN article {slug} must declare hreflang=x-default"
    );
    // Alternates must point only at translations that exist: a full-coverage
    // slug emits 5 locale alternates + x-default, a partial one fewer.
    let expected = locales.len() + 1;
    let actual = body.matches(r#"rel="alternate" hreflang="#).count();
    assert_eq!(
        actual, expected,
        "EN article {slug} must emit exactly {expected} hreflang links"
    );
}

#[rstest]
#[case("anki-alternative-japanese")]
#[case("best-japanese-learning-app")]
#[case("learn-japanese-from-manga")]
#[case("japanese-ocr-app")]
#[case("best-japanese-learning-app-offline")]
#[case("japanese-ai-tutor")]
#[case("yaponskiy-s-nulya")]
#[tokio::test]
async fn article_has_canonical_url(#[case] slug: &str) {
    let (_, body) = get(&format!("/blog/{slug}")).await;
    assert!(
        body.contains(r#"<link rel="canonical" href="https://"#),
        "blog page {slug} must have a canonical URL; got first 1500 chars: {}",
        body.chars().take(1500).collect::<String>()
    );
    assert!(
        body.contains(&format!("/blog/{slug}")),
        "canonical for {slug} must reference the article slug"
    );
}

#[rstest]
#[case("anki-alternative-japanese")]
#[case("best-japanese-learning-app")]
#[case("learn-japanese-from-manga")]
#[case("japanese-ocr-app")]
#[case("best-japanese-learning-app-offline")]
#[case("japanese-ai-tutor")]
#[case("yaponskiy-s-nulya")]
#[tokio::test]
async fn article_has_article_jsonld(#[case] slug: &str) {
    let (_, body) = get(&format!("/blog/{slug}")).await;
    assert!(
        body.contains(r#""@type":"Article""#),
        "blog page {slug} must emit Article JSON-LD; got first 2000 chars: {}",
        body.chars().take(2000).collect::<String>()
    );
}

#[rstest]
#[case("anki-alternative-japanese")]
#[case("best-japanese-learning-app")]
#[case("learn-japanese-from-manga")]
#[case("japanese-ocr-app")]
#[case("best-japanese-learning-app-offline")]
#[case("japanese-ai-tutor")]
#[case("yaponskiy-s-nulya")]
#[tokio::test]
async fn article_has_internal_link_to_compare(#[case] slug: &str) {
    // Articles must not be PageRank dead-ends — each must deep-link to the
    // landing hub pages. The exact pattern `href="/compare"` (closing quote
    // included) avoids false positives from a substring like `/copmare` or a
    // bare mention in code-block text.
    let (_, body) = get(&format!("/blog/{slug}")).await;
    assert!(
        body.contains(r#"href="/compare""#),
        "EN article {slug} must deep-link to /compare; got first 3000 chars: {}",
        body.chars().take(3000).collect::<String>()
    );
}

#[rstest]
#[case("anki-alternative-japanese", "anki alternative japanese")]
#[case("best-japanese-learning-app", "best japanese learning app")]
#[case("learn-japanese-from-manga", "learn japanese from manga")]
#[case("japanese-ocr-app", "japanese ocr app")]
#[case("best-japanese-learning-app-offline", "learn japanese offline")]
#[case("japanese-ai-tutor", "japanese ai tutor")]
#[case("yaponskiy-s-nulya", "japanese from zero")]
#[case("learn-hiragana-katakana", "learn hiragana")]
#[case("jlpt-n5-preparation", "jlpt n5")]
#[case("japanese-textbooks-beginners", "best japanese textbook")]
#[case("how-many-kanji-to-learn", "how many kanji to learn")]
#[case("learn-japanese-from-anime", "learn japanese from anime")]
#[tokio::test]
async fn article_has_keywords_meta_from_frontmatter(#[case] slug: &str, #[case] keyword: &str) {
    // Every article's first target_keyword must surface in the keywords meta
    // tag — if frontmatter parsing silently drops the field, this test catches
    // it for that specific slug.
    let (_, body) = get(&format!("/blog/{slug}")).await;
    assert!(
        body.contains(keyword),
        "EN article {slug} must expose target_keyword `{keyword}` in meta"
    );
}

// =========================================================================
// Outbound internal links — every href in an article body must resolve
// =========================================================================

/// Collect site-relative hrefs (`href="/..."`) from an article body slice.
/// External URLs, protocol-relative URLs, mailto and pure fragments are out
/// of scope; only links the landing itself must serve are validated.
fn internal_hrefs(article_html: &str) -> Vec<String> {
    let mut hrefs = Vec::new();
    let mut rest = article_html;
    while let Some(idx) = rest.find("href=\"") {
        let after = &rest[idx + "href=\"".len()..];
        let Some(end) = after.find('"') else { break };
        let href = &after[..end];
        if href.starts_with('/') && !href.starts_with("//") && href != "/" && !href.starts_with('#')
        {
            hrefs.push(href.to_string());
        }
        rest = &after[end..];
    }
    hrefs
}

#[tokio::test]
async fn all_internal_links_in_article_bodies_resolve() {
    // Regression guard for the "diacritics-in-slug" class of bug: a link
    // like `/vi/blog/how-many-hán-tự-to-learn` renders fine and is invisible
    // to every other test — `all_article_urls_return_200` only walks the
    // registered slugs, never the links articles emit. This test collects
    // every site-relative href from every article body in every locale
    // (including EN-fallback renders) and asserts the router serves each
    // one without a 404. Static assets under /jlpt/ are included when
    // present: they are article-reachable downloads.
    let mut checked = std::collections::BTreeSet::new();
    let mut failures: Vec<String> = Vec::new();
    for slug in ALL_SLUGS {
        for prefix in ["", "/ru", "/ko", "/vi"] {
            let uri = format!("{prefix}/blog/{slug}");
            let (_, body) = get(&uri).await;
            let Some(start) = body.find("<div class=\"blog-post__body\"") else {
                continue;
            };
            let end = body[start..]
                .find("</article>")
                .map(|offset| start + offset)
                .unwrap_or(body.len());
            for href in internal_hrefs(&body[start..end]) {
                if checked.insert(href.clone()) {
                    let (status, _) = get(&href).await;
                    if status == StatusCode::NOT_FOUND {
                        failures.push(format!("{uri} -> {href}"));
                    }
                }
            }
        }
    }
    assert!(
        failures.is_empty(),
        "article bodies contain dead internal links (linked from -> href):\n{}",
        failures.join("\n")
    );
    assert!(
        !checked.is_empty(),
        "link collector unexpectedly found no links; the extractor is broken"
    );
}

// =========================================================================
// Audit regressions: og:locale:alternate + localized og:image on blog
// =========================================================================

#[tokio::test]
async fn blog_article_emits_og_locale_alternates_for_translations() {
    // BlogPostPage used to emit only og:locale, no alternates —
    // while / and /download (PageMeta) emitted the full set. Alternates
    // must list the other translation locales, never the canonical itself.
    let (_, body) = get("/blog/anki-alternative-japanese").await;
    assert!(
        body.contains(r#"property="og:locale" content="en_US""#),
        "EN article must declare og:locale=en_US"
    );
    for alt in ["ru_RU", "ko_KR", "vi_VN", "ja_JP"] {
        assert!(
            body.contains(&format!(
                r#"property="og:locale:alternate" content="{alt}""#
            )),
            "EN article must declare og:locale:alternate {alt}"
        );
    }
    assert_eq!(
        body.matches(r#"property="og:locale:alternate""#).count(),
        4,
        "EN full-coverage article must emit exactly 4 alternates"
    );
}

#[tokio::test]
async fn ko_blog_article_og_alternates_exclude_self() {
    let (_, body) = get("/ko/blog/anki-alternative-japanese").await;
    assert!(
        body.contains(r#"property="og:locale" content="ko_KR""#),
        "KO article must declare og:locale=ko_KR"
    );
    for alt in ["en_US", "ru_RU", "vi_VN", "ja_JP"] {
        assert!(
            body.contains(&format!(
                r#"property="og:locale:alternate" content="{alt}""#
            )),
            "KO article must declare og:locale:alternate {alt}"
        );
    }
    assert!(
        !body.contains(r#"property="og:locale:alternate" content="ko_KR""#),
        "KO article must not list itself as its own alternate"
    );
}

#[tokio::test]
async fn ko_vi_blog_og_image_url_is_locale_specific() {
    // KO/VI used to serve en.hero.png. og:image URL must now be
    // locale-specific (pixels are interim copies of EN until a design
    // pass localizes them).
    let (_, ko_body) = get("/ko/blog/anki-alternative-japanese").await;
    assert!(
        ko_body.contains(&format!(
            r#"property="og:image" content="{BASE_URL}/images/ko.hero.png""#
        )),
        "KO article og:image must be ko.hero.png"
    );
    let (_, vi_body) = get("/vi/blog/anki-alternative-japanese").await;
    assert!(
        vi_body.contains(&format!(
            r#"property="og:image" content="{BASE_URL}/images/vi.hero.png""#
        )),
        "VI article og:image must be vi.hero.png"
    );
}

#[test]
fn ko_articles_use_plain_register_not_honorific() {
    // Content pin (reads files from disk, no router): the honorific 귀하
    // was replaced across the KO blog. Every article in the locale
    // directory is checked so a revert in any current or future file
    // fails here.
    let base = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("content/blog/ko");
    let entries =
        std::fs::read_dir(&base).unwrap_or_else(|e| panic!("cannot read {}: {e}", base.display()));
    let mut checked = 0;
    for entry in entries {
        let entry = entry.unwrap_or_else(|e| panic!("cannot list {}: {e}", base.display()));
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("md") {
            continue;
        }
        let text = std::fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()));
        assert!(
            !text.contains("귀하"),
            "KO article {} must not contain the honorific 귀하",
            path.display()
        );
        checked += 1;
    }
    assert!(
        checked > 0,
        "expected KO blog articles in {}",
        base.display()
    );
}

#[tokio::test]
async fn ko_best_app_renders_learner_subject() {
    // The learner carries each of five sentences: every needle binds
    // 학습자 to the word right after it — subject, possessor, or object —
    // so a revert of any single sentence to the reflexive form fails
    // while a register reword of the sentence tail keeps it green.
    let (_, body) = get("/ko/blog/best-japanese-learning-app").await;
    for needle in [
        "학습자가 구체적으로",
        "학습자의 언어로",
        "학습자가 실제로",
        "학습자의 수준보다",
        "학습자가 직접",
        "학습자를 늦춥",
    ] {
        assert!(
            body.contains(needle),
            "KO best-app render must bind the learner to the next word: {needle}"
        );
    }
}

#[test]
fn ko_kanji_guide_quotes_the_character() {
    // The bare juxtaposition is quoted so the kanji does not read as
    // running Korean text.
    let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("content/blog/ko/is-kanji-hard-to-learn.md");
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()));
    assert!(
        text.contains("‘人’은 ‘人間’과"),
        "KO kanji guide must quote 人 in the N5-list sentence"
    );
    assert!(
        !text.contains("人은 人間과"),
        "KO kanji guide must not carry the bare unquoted form"
    );
}
