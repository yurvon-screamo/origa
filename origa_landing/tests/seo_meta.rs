//! Integration tests for SSR-rendered SEO metadata: Schema.org JSON-LD,
//! Open Graph tags, default <title>, and ARIA on decorative elements.
//!
//! Tests render the production router via `tower::ServiceExt::oneshot`
//! (same pattern as `not_found.rs`/`cache_headers.rs`) and parse the
//! resulting HTML with plain string assertions — the existing convention
//! for this crate. No HTML-parsing crate is pulled in to keep dev-deps
//! minimal.

#![cfg(feature = "ssr")]
// Test code: `unwrap()`/`expect()` are the assertion language of tests (clippy.toml
// exempts `#[test]` bodies; integration tests and their helpers are not `#[cfg(test)]`).
#![allow(clippy::unwrap_used, clippy::expect_used)]
use axum::body::Body;
use http::{Request, StatusCode};
use http_body_util::BodyExt;
use origa_landing::content::Locale;
use tower::ServiceExt;

mod common;

/// Canonical origin baked in at build time (see `src/components/seo.rs`).
const BASE_URL: &str = env!("ORIGA_LANDING_BASE_URL");

async fn get_body(uri: &str) -> String {
    // Delegate status handling so the 200-assertion lives in one place; the
    // 404 path used by the default-title test bypasses it via `get_body_any`.
    let (status, body) = get_body_any(uri).await;
    assert_eq!(
        status,
        StatusCode::OK,
        "expected 200 for {uri}, body was: {body}"
    );
    body
}

async fn get_body_any(uri: &str) -> (StatusCode, String) {
    let response = common::test_router()
        .oneshot(
            Request::builder()
                .uri(uri)
                .body(Body::empty())
                .expect("valid request"),
        )
        .await
        .expect("router responded");

    let status = response.status();
    let body = response
        .into_body()
        .collect()
        .await
        .expect("body")
        .to_bytes();
    let text = String::from_utf8_lossy(&body).into_owned();
    (status, text)
}

/// Extract the first `application/ld+json` script body from `html`. Returns
/// the raw JSON text (without the wrapping `<script>` tags).
fn first_jsonld_block(html: &str) -> String {
    let open = r#"<script type="application/ld+json">"#;
    let close = "</script>";
    let start = html.find(open).unwrap_or_else(|| {
        panic!(
            "no JSON-LD block in body: {}",
            html.chars().take(400).collect::<String>()
        )
    }) + open.len();
    let end = html[start..].find(close).unwrap_or_else(|| {
        panic!(
            "JSON-LD block not closed: {}",
            html[start..].chars().take(400).collect::<String>()
        )
    }) + start;
    html[start..end].to_owned()
}

/// Find the first JSON-LD block whose `@type` matches `type_name`. Pages emit
/// several schemas (SoftwareApplication + Organization on the home page;
/// HowTo + BreadcrumbList + LearningResource on /features); this locates the
/// specific one under test so the assertion targets the right entity.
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

#[tokio::test]
async fn ru_home_schema_description_is_russian_not_english() {
    let body = get_body("/ru").await;
    let json = first_jsonld_block(&body);
    let value: serde_json::Value = serde_json::from_str(&json).expect("JSON-LD must be valid JSON");

    let description = value
        .get("description")
        .and_then(|v| v.as_str())
        .expect("SoftwareApplication schema must have a description");
    assert!(
        description.contains("лексика")
            || description.contains("кандзи")
            || description.contains("японск"),
        "RU description should be Russian; got: {description}"
    );
}

#[tokio::test]
async fn software_application_schema_in_language_is_single_string() {
    // sitemaps.org / schema.org `inLanguage` should be a single BCP-47
    // string, not an array — Google's rich-results validator flags arrays.
    let body = get_body("/").await;
    let json = first_jsonld_block(&body);
    let value: serde_json::Value = serde_json::from_str(&json).expect("JSON-LD must parse");

    let in_language = value
        .get("inLanguage")
        .expect("schema must have inLanguage");
    assert!(
        in_language.is_string(),
        "inLanguage must be a string, got: {in_language}"
    );
    assert_eq!(in_language.as_str(), Some("en"));
}

#[tokio::test]
async fn software_application_schema_has_feature_list() {
    let body = get_body("/ko").await;
    let json = first_jsonld_block(&body);
    let value: serde_json::Value = serde_json::from_str(&json).expect("JSON-LD must parse");

    let feature_list = value
        .get("featureList")
        .and_then(|v| v.as_str())
        .expect("schema must have featureList");
    assert!(
        feature_list.contains("한자"),
        "KO featureList must be Korean; got: {feature_list}"
    );
}

#[tokio::test]
async fn how_to_schema_has_in_language() {
    let body = get_body("/features").await;
    let json = first_jsonld_block(&body);
    let value: serde_json::Value = serde_json::from_str(&json).expect("JSON-LD must parse");

    assert_eq!(value.get("@type").and_then(|v| v.as_str()), Some("HowTo"));
    assert_eq!(
        value.get("inLanguage").and_then(|v| v.as_str()),
        Some("en"),
        "HowTo schema must carry inLanguage; got: {value}"
    );
}

#[tokio::test]
async fn vi_how_to_schema_name_is_vietnamese() {
    let body = get_body("/vi/features").await;
    let json = first_jsonld_block(&body);
    let value: serde_json::Value = serde_json::from_str(&json).expect("JSON-LD must parse");

    let name = value
        .get("name")
        .and_then(|v| v.as_str())
        .expect("HowTo schema must have a name");
    assert!(
        name.contains("tiếng Nhật"),
        "VI HowTo name must be Vietnamese; got: {name}"
    );
}

#[tokio::test]
async fn jsonld_block_parses_for_all_locales() {
    // Regression for the `</script>` XSS defence: the `<` escaping must not
    // break JSON validity. If the escape is malformed, `serde_json` rejects
    // the payload with a syntax error.
    for uri in ["/", "/ru", "/ko", "/vi", "/features", "/ru/features"] {
        let body = get_body(uri).await;
        let json = first_jsonld_block(&body);
        serde_json::from_str::<serde_json::Value>(&json)
            .unwrap_or_else(|e| panic!("JSON-LD on {uri} must parse: {e}\nblock: {json}"));
    }
}

#[tokio::test]
async fn jsonld_escapes_less_than_sign() {
    // The XSS defence replaces `<` with `\u003c`. None of our current copy
    // contains `<`, but the property must hold generically: render a page
    // and assert no raw `<` survives inside the JSON-LD body (only valid
    // JSON escapes are allowed).
    let body = get_body("/").await;
    let json = first_jsonld_block(&body);
    assert!(
        !json.contains('<'),
        "raw `<` inside JSON-LD must be escaped; got: {json}"
    );
}

#[tokio::test]
async fn og_locale_alternates_present_for_other_locales() {
    let body = get_body("/ru").await;
    // og:locale (current) must NOT include alternates for itself, only others.
    assert!(
        body.contains(r#"property="og:locale" content="ru_RU""#),
        "current og:locale missing; got first 600 chars: {}",
        body.chars().take(600).collect::<String>()
    );
    for alt in ["en_US", "ko_KR", "vi_VN", "ja_JP"] {
        assert!(
            body.contains(&format!(
                r#"property="og:locale:alternate" content="{alt}""#
            )),
            "og:locale:alternate {alt} missing"
        );
    }
    // The current locale must NOT appear as an alternate of itself.
    let ru_alt_count = body
        .matches(r#"property="og:locale:alternate" content="ru_RU""#)
        .count();
    assert_eq!(
        ru_alt_count, 0,
        "current locale must not be listed as its own alternate"
    );
}

#[tokio::test]
async fn en_home_has_four_alternates() {
    let body = get_body("/").await;
    let alt_count = body.matches(r#"property="og:locale:alternate""#).count();
    // EN + RU + KO + VI + JA = 5 locales; minus the current = 4 alternates.
    assert_eq!(
        alt_count, 4,
        "expected 4 og:locale:alternate tags, got {alt_count}"
    );
}

#[tokio::test]
async fn default_title_is_descriptive() {
    // The shell sets a default <title> in App(); page-level PageMeta overrides
    // it on real routes. The only route without PageMeta is the NotFound
    // branch, so the default title is what shows up on 404. A bare "Origa"
    // here would be a title-quality regression for any soft-404 a crawler
    // happens to discover.
    let (status, body) = get_body_any("/random-nonexistent").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert!(
        body.contains("<title>Origa — Japanese Learning App</title>"),
        "default title not found; got first 800 chars: {}",
        body.chars().take(800).collect::<String>()
    );
}

#[tokio::test]
async fn features_hero_decor_has_aria_hidden() {
    // Decorative screenshot compositions must not be exposed to assistive
    // tech — the visible <h1> already conveys the section's purpose. The
    // hero now renders a `Shot` (window-chromed real screenshot) whose
    // <figure> carries aria-hidden.
    //
    // The assertion is attribute-order independent: Leptos SSR does not
    // guarantee that `aria-hidden` follows `class` in the rendered tag, so
    // we locate the entire enclosing `<figure ...>` opening tag (from the
    // nearest preceding `<` to the next `>`) and check it carries the
    // attribute anywhere within.
    //
    // Two complementary checks guard against a regression where the RSX
    // `attr:aria-hidden` form leaks the `attr:` prefix into SSR HTML: the
    // prefix would satisfy a naive `contains("aria-hidden")` (false
    // positive) while browsers ignore the resulting invalid attribute.
    let body = get_body("/features").await;
    let class_idx = body
        .find("feat-hero__art")
        .expect("feat-hero__art image must be rendered");
    let tag_start = body[..class_idx]
        .rfind('<')
        .expect("opening '<' must precede feat-hero__art");
    let tag_end = body[class_idx..]
        .find('>')
        .map(|offset| class_idx + offset)
        .expect("art img opening tag must close");
    let decor_open_tag = &body[tag_start..=tag_end];
    assert!(
        !decor_open_tag.contains("attr:aria-hidden"),
        "attr: prefix must not leak into SSR HTML; got: {decor_open_tag}"
    );
    assert!(
        decor_open_tag.contains(r#"aria-hidden="true""#),
        "decorative hero art must carry aria-hidden; got: {decor_open_tag}"
    );
}

#[tokio::test]
async fn en_home_has_keywords_meta() {
    let body = get_body("/").await;
    assert!(
        body.contains(r#"<meta name="keywords" content="japanese"#),
        "EN keywords meta missing or not starting with a japanese keyword; got first 800 chars: {}",
        body.chars().take(800).collect::<String>()
    );
}

#[tokio::test]
async fn ru_keywords_are_russian() {
    let body = get_body("/ru").await;
    let kw = body
        .find(r#"<meta name="keywords" content=""#)
        .and_then(|i| {
            let start = i + r#"<meta name="keywords" content=""#.len();
            body[start..].find('"').map(|end| &body[start..start + end])
        })
        .expect("RU keywords meta must be present");
    assert!(
        kw.contains("кандзи"),
        "RU keywords must contain 'кандзи'; got: {kw}"
    );
    assert!(
        !kw.contains("japanese"),
        "RU keywords must not leak the English word 'japanese'; got: {kw}"
    );
}

#[tokio::test]
async fn vi_keywords_contain_han_tu() {
    let body = get_body("/vi").await;
    assert!(
        body.contains(
            r#"<meta name="keywords" content="học tiếng nhật, app học tiếng nhật, hán tự"#
        ),
        "VI keywords meta must contain 'hán tự'; got first 800 chars: {}",
        body.chars().take(800).collect::<String>()
    );
}

#[tokio::test]
async fn ko_keywords_are_korean() {
    let body = get_body("/ko").await;
    let has_korean =
        body.contains(r#"<meta name="keywords" content="일본어"#) || body.contains("한자");
    assert!(
        has_korean,
        "KO keywords meta must contain Korean text; got first 800 chars: {}",
        body.chars().take(800).collect::<String>()
    );
}

#[tokio::test]
async fn ja_keywords_are_japanese() {
    let body = get_body("/ja").await;
    let has_japanese =
        body.contains(r#"<meta name="keywords" content="日本語"#) || body.contains("漢字");
    assert!(
        has_japanese,
        "JA keywords meta must contain Japanese text; got first 800 chars: {}",
        body.chars().take(800).collect::<String>()
    );
}

#[tokio::test]
async fn ja_landing_renders_japanese_hero_with_lang_ja() {
    // JA locale (issue #772): the page must render as real Japanese content
    // — correct <html lang>, localized hero, and the expected canonical URL.
    let body = get_body("/ja").await;
    assert!(
        body.contains(r#"<html lang="ja">"#),
        "JA home must set <html lang=\"ja\">; got first 600 chars: {}",
        body.chars().take(600).collect::<String>()
    );
    assert!(
        body.contains("自分の言語で日本語を学べるアプリ"),
        "JA hero title missing"
    );
    assert!(
        body.contains(&format!(r#"rel="canonical" href="{BASE_URL}/ja""#)),
        "JA home canonical must be /ja"
    );
    assert!(
        body.contains(r#"property="og:locale" content="ja_JP""#),
        "JA home must carry og:locale ja_JP"
    );
    // The static-page hreflang cluster advertises every locale including JA.
    assert!(
        body.contains(&format!(r#"hreflang="ja" href="{BASE_URL}/ja""#)),
        "JA home must list itself under hreflang=ja"
    );
    assert!(
        body.contains(&format!(r#"hreflang="vi" href="{BASE_URL}/vi""#)),
        "JA home must still list the VI alternate"
    );
}

#[tokio::test]
async fn features_has_breadcrumb_schema() {
    let body = get_body("/features").await;
    let block = find_jsonld_block_by_type(&body, "BreadcrumbList");
    let value: serde_json::Value =
        serde_json::from_str(&block).expect("BreadcrumbList block must parse");
    let items = value
        .get("itemListElement")
        .and_then(|v| v.as_array())
        .expect("BreadcrumbList must have itemListElement array");
    assert_eq!(items.len(), 2, "breadcrumb must have home + current");
    let home_name = items[0]
        .get("name")
        .and_then(|v| v.as_str())
        .expect("home item must have a name");
    assert_eq!(home_name, "Home");
}

#[tokio::test]
async fn features_has_learning_resource_schema() {
    let body = get_body("/features").await;
    let block = find_jsonld_block_by_type(&body, "LearningResource");
    assert!(
        block.contains("\"isAccessibleForFree\":true"),
        "LearningResource must declare isAccessibleForFree:true; got: {block}"
    );
    let value: serde_json::Value =
        serde_json::from_str(&block).expect("LearningResource block must parse");
    let levels = value
        .get("educationalLevel")
        .and_then(|v| v.as_array())
        .expect("LearningResource must list educationalLevel");
    assert!(
        levels.iter().any(|l| l.as_str() == Some("JLPT N5")),
        "educationalLevel must cover JLPT N5–N1; got: {levels:?}"
    );
}

#[tokio::test]
async fn ru_features_learning_resource_teaches_is_russian() {
    // `teaches` is free-text per ADR-018, so it must follow the page locale:
    // the RU LearningResource teaches «Кандзи», not the English "Kanji".
    let body = get_body("/ru/features").await;
    let block = find_jsonld_block_by_type(&body, "LearningResource");
    let value: serde_json::Value =
        serde_json::from_str(&block).expect("LearningResource block must parse");
    let teaches = value
        .get("teaches")
        .and_then(|v| v.as_array())
        .expect("LearningResource must list teaches");
    let joined = teaches
        .iter()
        .filter_map(|v| v.as_str())
        .collect::<Vec<_>>()
        .join(", ");
    assert!(
        joined.contains("Кандзи"),
        "RU teaches must be localised ('Кандзи'); got: {joined}"
    );
    assert!(
        !joined.contains("Kanji"),
        "RU teaches must not leak the English 'Kanji'; got: {joined}"
    );
}

#[tokio::test]
async fn home_org_has_sameas() {
    // The Organization block (second JSON-LD on the home page) must link to
    // the GitHub repo via sameAs so knowledge panels can connect the entity.
    let body = get_body("/").await;
    let block = find_jsonld_block_by_type(&body, "Organization");
    assert!(
        block.contains("\"sameAs\""),
        "Organization schema must carry sameAs; got: {block}"
    );
    assert!(
        block.contains("github.com/yurvon-screamo/origa"),
        "Organization sameAs must point at the GitHub repo; got: {block}"
    );
}

#[tokio::test]
async fn home_has_no_breadcrumb() {
    // The home page IS the breadcrumb root; emitting a BreadcrumbList there
    // (position 1 → position 1) is a schema error. Guard against an accidental
    // wiring of breadcrumb_schema on HomePage.
    let body = get_body("/").await;
    assert!(
        !body.contains("BreadcrumbList"),
        "home page must not emit a BreadcrumbList schema; got: {}",
        body.chars().take(500).collect::<String>()
    );
}

#[tokio::test]
async fn features_has_faq_schema() {
    let body = get_body("/features").await;
    let block = find_jsonld_block_by_type(&body, "FAQPage");
    let value: serde_json::Value = serde_json::from_str(&block).expect("FAQPage block must parse");
    let entities = value
        .get("mainEntity")
        .and_then(|v| v.as_array())
        .expect("FAQPage must have a mainEntity array");
    assert!(
        !entities.is_empty(),
        "FAQPage mainEntity must be non-empty; got: {entities:?}"
    );
    // Google requires every Question to carry an acceptedAnswer.
    for entity in entities {
        assert!(
            entity.get("acceptedAnswer").is_some(),
            "every FAQ Question must have an acceptedAnswer; got: {entity}"
        );
    }
}

#[tokio::test]
async fn features_has_visible_faq_block() {
    // Google's FAQPage policy requires the Q&A to be visible on the page, not
    // only in JSON-LD. Assert the first question renders inside the visible
    // <section class="feat-faq"> (i.e. after the section marker, not just
    // inside the <script> block).
    let body = get_body("/features").await;
    let section_idx = body
        .find(r#"<section class="feat-faq">"#)
        .expect("features page must render a visible .feat-faq section");
    let after_section = &body[section_idx..];
    assert!(
        after_section.contains("How do I start learning Japanese with Origa?"),
        "FAQ Q1 must appear in the visible .feat-faq section, not only in JSON-LD"
    );
}

#[tokio::test]
async fn footer_has_legal_links_on_every_locale() {
    // The Layout wraps every route, so the footer's Legal column must render
    // /privacy and /terms links on every locale variant of the home page.
    // Required for Google Play policy compliance (Privacy Policy reachable
    // from the app's landing site on every supported language).
    for (locale_prefix, path_prefix) in [
        ("", ""),
        ("/ru", "/ru"),
        ("/ko", "/ko"),
        ("/vi", "/vi"),
        ("/ja", "/ja"),
    ] {
        let uri = if locale_prefix.is_empty() {
            "/".to_string()
        } else {
            locale_prefix.to_string()
        };
        let body = get_body(&uri).await;
        let expected_privacy = format!(r#"href="{path_prefix}/privacy""#);
        let expected_terms = format!(r#"href="{path_prefix}/terms""#);
        assert!(
            body.contains(&expected_privacy),
            "footer must link to {expected_privacy} on {uri}"
        );
        assert!(
            body.contains(&expected_terms),
            "footer must link to {expected_terms} on {uri}"
        );
    }
}

#[tokio::test]
async fn footer_links_to_product_hunt_without_the_badge_artwork() {
    // The Product Hunt entry is a plain text link in the Resources column.
    // The official badge artwork froze its upvote counter inside the SVG and
    // read as a foreign sticker in the paper layout, so both halves are
    // asserted: the link must render on every locale, and the badge must not
    // creep back into the footer.
    for uri in ["/", "/ru", "/ko", "/vi", "/ja"] {
        let body = get_body(uri).await;
        assert!(
            body.contains(
                r#"href="https://www.producthunt.com/products/origa-app-to-learn-japanese""#
            ),
            "footer must link to the Product Hunt product page on {uri}"
        );
        assert!(
            !body.contains("landing-footer__ph"),
            "the Product Hunt badge block must not render on {uri}"
        );
        assert!(
            !body.contains("badges/product-hunt.svg"),
            "the Product Hunt badge artwork must not be referenced on {uri}"
        );
    }
}

#[tokio::test]
async fn ko_vi_landing_have_no_wip_banner() {
    // Korean and Vietnamese support has shipped (KO/VI content release,
    // 2026-09-08). The old site-level "language support is under
    // development" banner claimed the opposite — keep it gone.
    for uri in ["/ko", "/vi"] {
        let body = get_body(uri).await;
        assert!(
            !body.contains("landing-wip-banner"),
            "WIP banner markup must not render on {uri}"
        );
        assert!(
            !body.contains("개발 중"),
            "Korean 'under development' wording must not appear on {uri}"
        );
        assert!(
            !body.contains("đang được phát triển"),
            "Vietnamese 'under development' wording must not appear on {uri}"
        );
    }
}

#[tokio::test]
async fn home_schema_description_covers_jlpt_levels_all_locales() {
    // Grammar and kanji coverage across all JLPT levels (N5–N1) is a core
    // differentiator, so the home description must state it in every
    // locale. Guards against locale drift: KO/VI copy carried the levels
    // while EN/RU did not. The dash is U+2013, matching the content files.
    for uri in ["/", "/ru", "/ko", "/vi", "/ja"] {
        let body = get_body(uri).await;
        let json = first_jsonld_block(&body);
        let value: serde_json::Value = serde_json::from_str(&json).expect("JSON-LD must parse");
        let description = value
            .get("description")
            .and_then(|v| v.as_str())
            .expect("SoftwareApplication schema must have a description");
        assert!(
            description.contains("N5–N1"),
            "home description on {uri} must state JLPT coverage N5–N1; got: {description}"
        );
    }
}

#[tokio::test]
async fn privacy_page_renders_breadcrumb_and_h1() {
    let body = get_body("/privacy").await;
    let json = find_jsonld_block_by_type(&body, "BreadcrumbList");
    assert!(
        json.contains("/privacy"),
        "BreadcrumbList for /privacy must reference the page URL: {json}"
    );
    assert!(
        body.contains("legal-doc__title") && body.contains("Privacy Policy"),
        "/privacy must render an h1 with the page title"
    );
}

#[tokio::test]
async fn terms_page_renders_breadcrumb_and_h1() {
    let body = get_body("/terms").await;
    let json = find_jsonld_block_by_type(&body, "BreadcrumbList");
    assert!(
        json.contains("/terms"),
        "BreadcrumbList for /terms must reference the page URL: {json}"
    );
    assert!(
        body.contains("legal-doc__title") && body.contains("Terms of Service"),
        "/terms must render an h1 with the page title"
    );
}

/// Pull a scalar frontmatter field (`key: value` line) from the raw
/// markdown source of a blog article. Used by the OG article-time tests so
/// they assert against the live frontmatter values instead of hardcoded
/// dates — `lastmod` of a maintained post changes with every content
/// drill-down, and a hardcoded expectation would break on the next edit.
fn frontmatter_field(src: &str, key: &str) -> String {
    let line = src
        .lines()
        .find(|l| l.starts_with(&format!("{key}:")))
        .unwrap_or_else(|| panic!("frontmatter key `{key}` not found"));
    line.split_once(':')
        .unwrap_or_else(|| panic!("malformed frontmatter line: {line}"))
        .1
        .trim()
        .to_string()
}

const OCR_POST_SRC: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/content/blog/en/japanese-ocr-app.md"
));

#[tokio::test]
async fn blog_post_has_og_article_published_and_modified_times() {
    // `japanese-ocr-app` carries a `published` date and a later `lastmod`
    // (bumped by content drill-downs) — the divergence makes both OG times
    // observable independently (a same-date post could pass with swapped
    // values). Expected values come straight from the article frontmatter.
    let published = frontmatter_field(OCR_POST_SRC, "published");
    let lastmod = frontmatter_field(OCR_POST_SRC, "lastmod");
    let body = get_body("/blog/japanese-ocr-app").await;
    assert!(
        body.contains(&format!(
            r#"property="article:published_time" content="{published}""#
        )),
        "article:published_time must mirror the `published` frontmatter date ({published}); got first 800 chars: {}",
        body.chars().take(800).collect::<String>()
    );
    assert!(
        body.contains(&format!(
            r#"property="article:modified_time" content="{lastmod}""#
        )),
        "article:modified_time must mirror the `lastmod` frontmatter date ({lastmod})"
    );
}

#[tokio::test]
async fn blog_article_jsonld_dates_match_og_times() {
    // The OG `article:*` metas and the Article JSON-LD must not drift apart:
    // both are sourced from the same frontmatter, so their date values must
    // be identical in the rendered page.
    let published = frontmatter_field(OCR_POST_SRC, "published");
    let lastmod = frontmatter_field(OCR_POST_SRC, "lastmod");
    let body = get_body("/blog/japanese-ocr-app").await;
    let json = find_jsonld_block_by_type(&body, "Article");
    assert!(
        json.contains(&format!(r#""datePublished":"{published}""#)),
        "Article JSON-LD datePublished must match the frontmatter `published` ({published}): {json}"
    );
    assert!(
        json.contains(&format!(r#""dateModified":"{lastmod}""#)),
        "Article JSON-LD dateModified must match the frontmatter `lastmod` ({lastmod}): {json}"
    );
}

#[tokio::test]
async fn ko_vi_footer_labels_are_localized() {
    // KO/VI footer Legal column used to render English fallback
    // ("Legal / Privacy Policy / Terms of Service") while RU was translated.
    let ko_body = get_body("/ko").await;
    assert!(
        ko_body.contains("법률"),
        "KO footer must render localized legal heading"
    );
    assert!(
        ko_body.contains("개인정보처리방침"),
        "KO footer must render localized privacy link"
    );
    assert!(
        ko_body.contains("이용약관"),
        "KO footer must render localized terms link"
    );
    let vi_body = get_body("/vi").await;
    assert!(
        vi_body.contains("Pháp lý"),
        "VI footer must render localized legal heading"
    );
    assert!(
        vi_body.contains("Chính sách quyền riêng tư"),
        "VI footer must render localized privacy link"
    );
    assert!(
        vi_body.contains("Điều khoản sử dụng"),
        "VI footer must render localized terms link"
    );
}

#[tokio::test]
async fn download_has_no_msi_no_play_no_ms_links() {
    // /download must link only existing channels. Windows formats
    // must not advertise .msi (no such asset); Play/MS Store links stay out
    // until Play ships and an MS channel decision lands.
    for uri in [
        "/download",
        "/ru/download",
        "/ko/download",
        "/vi/download",
        "/ja/download",
    ] {
        let body = get_body(uri).await;
        assert!(
            !body.contains(".msi"),
            "/download must not mention .msi on {uri}"
        );
        assert!(
            !body.to_lowercase().contains("play.google.com"),
            "/download must not link Play on {uri}"
        );
        assert!(
            !body.to_lowercase().contains("microsoft.com/store")
                && !body.to_lowercase().contains("apps.microsoft.com"),
            "/download must not link MS Store on {uri}"
        );
        assert!(
            body.contains(".exe"),
            "/download must still offer the Windows .exe on {uri}"
        );
    }
}

#[tokio::test]
async fn ko_vi_home_og_image_url_is_locale_specific() {
    // Static pages: PageMeta og:image URL must be locale-specific too
    // (pixels interim, same as blog).
    let ko_body = get_body("/ko").await;
    assert!(
        ko_body.contains(&format!(
            r#"property="og:image" content="{BASE_URL}/images/ko.hero.png""#
        )),
        "KO home og:image must be ko.hero.png"
    );
    let vi_body = get_body("/vi").await;
    assert!(
        vi_body.contains(&format!(
            r#"property="og:image" content="{BASE_URL}/images/vi.hero.png""#
        )),
        "VI home og:image must be vi.hero.png"
    );
}

#[tokio::test]
async fn screenshot_prefix_uses_en_fallback_for_ko_vi() {
    // App captures exist only as en.* and ru.* under public/images/app.
    // KO/VI/JA pages must reference the EN captures, never ko.* or vi.*
    // (which 404). OG hero images are the only locale-specific family.
    for uri in ["/ko", "/vi", "/ko/features", "/vi/features"] {
        let body = get_body(uri).await;
        assert!(
            !body.contains("ko.car."),
            "{uri} must not reference missing ko.car captures"
        );
        assert!(
            !body.contains("vi.car."),
            "{uri} must not reference missing vi.car captures"
        );
        assert!(
            !body.contains("/images/app/ko."),
            "{uri} must not reference missing ko app captures"
        );
        assert!(
            !body.contains("/images/app/vi."),
            "{uri} must not reference missing vi app captures"
        );
    }
    let ko_home = get_body("/ko").await;
    assert!(
        ko_home.contains("/images/app/en.car."),
        "/ko home must use EN carousel captures"
    );
}

#[tokio::test]
async fn docs_article_emits_og_locale_alternates() {
    // Docs pages carry the same OG locale contract as blog articles.
    let (status, body) = common::get("/ko/docs/fsrs").await;
    assert_eq!(status, StatusCode::OK, "expected 200 for /ko/docs/fsrs");
    assert!(
        body.contains(r#"property="og:locale" content="ko_KR""#),
        "KO docs must declare og:locale=ko_KR"
    );
    for alt in ["en_US", "ru_RU", "vi_VN"] {
        assert!(
            body.contains(&format!(
                r#"property="og:locale:alternate" content="{alt}""#
            )),
            "KO docs must declare og:locale:alternate {alt}"
        );
    }
    assert!(
        !body.contains(r#"property="og:locale:alternate" content="ko_KR""#),
        "KO docs must not list itself as its own alternate"
    );
}

#[tokio::test]
async fn fallback_renders_use_canonical_og_image() {
    // Fallback renders serve the canonical locale's article, so og:image
    // must follow the canonical locale, not the requested one: VI has no
    // jft-basic-ssw article and JA has no docs, both fall back to EN.
    // Precondition: both URIs are fallbacks today (noindex). Once a
    // VI/JA translation lands they turn native and this test must move
    // with them.
    for uri in ["/vi/blog/jft-basic-ssw-japanese-test", "/ja/docs/fsrs"] {
        let body = get_body(uri).await;
        assert!(
            body.contains(r#"name="robots" content="noindex"#),
            "{uri} must be a noindex fallback for this test to apply"
        );
        assert!(
            body.contains(&format!(
                r#"property="og:image" content="{BASE_URL}/images/en.hero.png""#
            )),
            "{uri} fallback og:image must be en.hero.png"
        );
    }
}

#[tokio::test]
async fn fallback_renders_use_canonical_twitter_image() {
    // Same canonical-image contract for twitter:image. The /ja/docs/fsrs
    // case cannot discriminate today (JA maps to en either way); it guards
    // the shape while the /vi/blog case below guards the behavior. Docs
    // has no VI-fallback slug, so no discriminating docs case exists.
    for uri in ["/vi/blog/jft-basic-ssw-japanese-test", "/ja/docs/fsrs"] {
        let body = get_body(uri).await;
        assert!(
            body.contains(r#"name="robots" content="noindex"#),
            "{uri} must be a noindex fallback for this test to apply"
        );
        assert!(
            body.contains(&format!(
                r#"name="twitter:image" content="{BASE_URL}/images/en.hero.png""#
            )),
            "{uri} fallback twitter:image must be en.hero.png"
        );
        assert!(
            !body.contains("vi.hero.png") && !body.contains("ja.hero.png"),
            "{uri} fallback must not leak requested-locale hero pixels"
        );
    }
}

/// uwuwu#3330: the home description is the canonical line in every locale —
/// corpus numbers (~99K words in four languages, 675 grammar rules, 200K+
/// phrases) and the grammar level range N5–N1. The numbers are in the
/// locale's own notation; one shared figure across locales is a drift.
#[tokio::test]
async fn home_schema_description_carries_the_canon_numbers_all_locales() {
    let cases: &[(&str, &[&str])] = &[
        (
            "/",
            &["~99K words", "675 grammar rules", "200K+ phrases", "N5–N1"],
        ),
        (
            "/ru",
            &["~99 тыс. слов", "675 правил", "200 000+ фраз", "N5–N1"],
        ),
        ("/ko", &["약 9만 9천", "675개 문법 규칙", "20만+", "N5–N1"]),
        ("/vi", &["~99 nghìn", "675 quy tắc", "200K+", "N5–N1"]),
        ("/ja", &["約9万9千語", "675の文法規則", "20万以上", "N5–N1"]),
    ];
    for (uri, markers) in cases {
        let body = get_body(uri).await;
        let value: serde_json::Value =
            serde_json::from_str(&first_jsonld_block(&body)).expect("JSON-LD must parse");
        let description = value
            .get("description")
            .and_then(|v| v.as_str())
            .expect("SoftwareApplication schema must have a description");
        for marker in *markers {
            assert!(
                description.contains(marker),
                "home description on {uri} must carry {marker:?}; got: {description}"
            );
        }
        // og:description feeds the link preview: same line as the schema.
        assert!(
            body.contains(&format!(
                "property=\"og:description\" content=\"{description}\""
            )),
            "{uri} og:description must equal the schema description"
        );
    }
}

/// uwuwu#3330 (origa#3239): the app's interface and dictionary languages are
/// listed on SoftwareApplication; `inLanguage` stays the single page locale.
#[tokio::test]
async fn software_application_schema_lists_the_app_languages() {
    for uri in ["/", "/ru", "/ko", "/vi", "/ja"] {
        let body = get_body(uri).await;
        let value: serde_json::Value =
            serde_json::from_str(&first_jsonld_block(&body)).expect("JSON-LD must parse");
        let languages = value
            .get("availableLanguage")
            .and_then(|v| v.as_array())
            .unwrap_or_else(|| panic!("availableLanguage must be an array on {uri}"));
        let codes: Vec<&str> = languages.iter().filter_map(|v| v.as_str()).collect();
        assert_eq!(
            codes,
            ["en", "ru", "ko", "vi"],
            "availableLanguage on {uri}"
        );
        assert_eq!(
            value.get("operatingSystem").and_then(|v| v.as_str()),
            Some("iOS, iPadOS, Windows, Linux, macOS, Android, Web"),
            "operatingSystem on {uri} must keep the 7 platforms"
        );
    }
}

/// uwuwu#3330, owner's word 2026-12-29: the product is the face of every
/// surface — learn Japanese from what you read, watch and listen to; OCR
/// and speech recognition make FSRS cards. Dictionaries and the corpus
/// numbers are proof in the second place, never the opening.
#[tokio::test]
async fn home_surfaces_lead_with_the_product_not_dictionaries() {
    let cases: &[(&str, &str, &str)] = &[
        ("/", "Learn Japanese from what you read", "dictionar"),
        ("/ru", "Учите японский из того", "словар"),
        ("/ko", "읽고, 보고, 듣는 것으로", "사전"),
        ("/vi", "Học tiếng Nhật từ những gì", "từ điển"),
        ("/ja", "読んだ・見た・聞いたものから", "辞書"),
    ];
    let locale_of = |uri: &str| match uri {
        "/ru" => Locale::Ru,
        "/ko" => Locale::Ko,
        "/vi" => Locale::Vi,
        "/ja" => Locale::Ja,
        _ => Locale::En,
    };
    for (uri, lead, dictionary) in cases {
        let body = get_body(uri).await;
        let value: serde_json::Value =
            serde_json::from_str(&first_jsonld_block(&body)).expect("JSON-LD must parse");
        let description = value
            .get("description")
            .and_then(|v| v.as_str())
            .expect("SoftwareApplication schema must have a description");
        assert!(
            description.starts_with(lead),
            "home description on {uri} must lead with the product, {lead:?}; got: {description}"
        );
        let head = description
            .chars()
            .take(60)
            .collect::<String>()
            .to_lowercase();
        assert!(
            !head.contains(dictionary),
            "home description on {uri} opens with dictionaries: {description}"
        );
        let feature_list = value
            .get("featureList")
            .and_then(|v| v.as_str())
            .expect("SoftwareApplication schema must have a featureList");
        assert!(
            !feature_list.to_lowercase().starts_with(dictionary),
            "featureList on {uri} must not open with dictionaries: {feature_list}"
        );
    }
    // Titles of the home and download pages: the product, no dictionary
    // list, no unscoped offline (the old download titles promised it).
    let offline = |uri: &str| match uri {
        "/ru" => "офлайн",
        "/ko" => "오프라인",
        "/ja" => "オフライン",
        _ => "offline",
    };
    for (uri, lead, dictionary) in cases {
        let c = locale_of(uri).content();
        let title = c.home_meta_title.to_lowercase();
        assert!(
            title.contains(&lead.to_lowercase()) && !title.contains(dictionary),
            "home title on {uri} must lead with the product: {}",
            c.home_meta_title
        );
        let download_title = c.download_meta_title.to_lowercase();
        assert!(
            !download_title.contains(offline(uri)) && !download_title.contains(dictionary),
            "download title on {uri} must not promise offline or open with dictionaries: {}",
            c.download_meta_title
        );
        let body = get_body(uri).await;
        assert!(
            body.contains(&format!("<title>{}</title>", c.home_meta_title)),
            "rendered <title> on {uri} must be the gated home title"
        );
        assert!(
            body.contains(&format!(
                "name=\"description\" content=\"{}\"",
                c.home_meta_description
            )),
            "rendered meta description on {uri} must be the gated description"
        );
        assert!(
            body.contains(c.home_hero_subtitle),
            "rendered home on {uri} must show the hero subtitle the gate reads"
        );
    }
    for (uri, _, dictionary) in cases {
        let c = locale_of(uri).content();
        let hero_head = c
            .home_hero_subtitle
            .chars()
            .take(60)
            .collect::<String>()
            .to_lowercase();
        assert!(
            !hero_head.contains(dictionary),
            "hero subtitle on {uri} opens with dictionaries: {}",
            c.home_hero_subtitle
        );
        assert!(
            c.home_hero_subtitle.contains("FSRS") && c.home_meta_description.contains("FSRS"),
            "{uri} must name FSRS cards next to the product lead"
        );
    }
}
