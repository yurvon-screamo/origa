//! Build-time integrity checks for the generated `public/sitemap.xml`.
//!
//! `build.rs::generate_sitemap` renders `public/sitemap.xml.tmpl`,
//! substituting `{{LASTMOD}}` with per-URL dates (see `build.rs`). These tests
//! read the generated file (produced at compile time, before tests run) and
//! assert the sitemaps.org 0.9 contract holds:
//!   - one `<lastmod>` per `<url>` (175 URLs as of 2026-12),
//!   - each `<lastmod>` is an ISO-8601 date,
//!   - `<lastmod>` follows `<loc>` (the schema-required element order),
//!   - no unresolved `{{...}}` placeholder leaks into the output.
//!   - every content file has a sitemap URL and vice versa
//!     (content↔sitemap parity, both directions).
//!
//! The HTTP cache policy for `/sitemap.xml` (`no-cache`) is covered by
//! `cache_headers::sitemap_xml_has_no_cache`; it is not re-asserted here to
//! avoid duplication.

#![cfg(feature = "ssr")]
// Test code: `unwrap()`/`expect()` are the assertion language of tests (clippy.toml
// exempts `#[test]` bodies; integration tests and their helpers are not `#[cfg(test)]`).
#![allow(clippy::unwrap_used, clippy::expect_used)]
use std::path::PathBuf;

fn sitemap_contents() -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("public/sitemap.xml");
    std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("generated sitemap not found at {}: {e}", path.display()))
}

/// Collect every `<lastmod>VALUE</lastmod>` payload from `xml`, in document
/// order. Used by both the count and the format assertions.
fn lastmod_values(xml: &str) -> Vec<String> {
    let mut values = Vec::new();
    let mut rest = xml;
    while let Some(open) = rest.find("<lastmod>") {
        let after_open = &rest[open + "<lastmod>".len()..];
        let close = after_open
            .find("</lastmod>")
            .unwrap_or_else(|| panic!("unterminated <lastmod> in sitemap: {after_open}"));
        values.push(after_open[..close].to_string());
        rest = &after_open[close + "</lastmod>".len()..];
    }
    values
}

/// Validate `YYYY-MM-DD` without pulling in a regex dependency. sitemaps.org
/// expects the full date form (no time portion) for `<lastmod>`.
fn is_iso_date(value: &str) -> bool {
    let bytes = value.as_bytes();
    bytes.len() == 10
        && bytes[4] == b'-'
        && bytes[7] == b'-'
        && bytes[0..4].iter().all(|b| b.is_ascii_digit())
        && bytes[5..7].iter().all(|b| b.is_ascii_digit())
        && bytes[8..10].iter().all(|b| b.is_ascii_digit())
}

#[test]
fn lastmod_appears_once_per_url() {
    // Each <url> element carries exactly one <lastmod>. As of 2026-12 the
    // count is: 7 static page groups × 5 locales (35, incl. JA)
    // + 5 blog index URLs (incl. JA)
    // + 16 core articles × 5 locales (80, incl. 2026-08 cluster + articles
    //   13–16, each now with JA)
    // + JFT-Basic: 1 article × 4 locales (4, incl. JA) + 3 VI-only articles (3)
    // + docs ((1 index + 11 articles) × 4 locales = 48, incl. counters)
    // = 175 <url> entries. The count assertion catches drift in either
    // direction — a missing locale variant or a duplicate entry.
    let values = lastmod_values(&sitemap_contents());
    assert_eq!(values.len(), 175, "expected one <lastmod> per <url>");
}

/// Read the value between `open` and the next `close` in `text`.
fn between<'a>(text: &'a str, open: &str, close: &str) -> &'a str {
    let start = text
        .find(open)
        .unwrap_or_else(|| panic!("no {open:?} in {text}"))
        + open.len();
    let rest = &text[start..];
    let end = rest
        .find(close)
        .unwrap_or_else(|| panic!("no {close:?} in {rest}"));
    &rest[..end]
}

/// Every `(hreflang, href)` pair declared in one `<url>` block.
fn alternate_pairs(url_block: &str) -> Vec<(String, String)> {
    let mut pairs = Vec::new();
    let mut rest = url_block;
    let tag = "<xhtml:link rel=\"alternate\"";
    while let Some(start) = rest.find(tag) {
        let from = &rest[start..];
        let end = from
            .find("/>")
            .unwrap_or_else(|| panic!("unterminated alternate tag: {from}"));
        let element = &from[..end];
        pairs.push((
            between(element, "hreflang=\"", "\"").to_string(),
            between(element, "href=\"", "\"").to_string(),
        ));
        rest = &from[end + 2..];
    }
    pairs
}

/// Locale codes and URL prefixes for the sitemap gate: the href builder,
/// the path parser and the blog content↔sitemap parity read this list. Docs
/// keep their own four-locale list (JA docs still fall back to EN), and
/// partial coverage classes are pinned separately in `expected_coverage`.
const SITEMAP_LOCALES: &[(&str, &str)] = &[
    ("en", ""),
    ("ru", "/ru"),
    ("ko", "/ko"),
    ("vi", "/vi"),
    ("ja", "/ja"),
];

fn locale_prefix(code: &str) -> &'static str {
    SITEMAP_LOCALES
        .iter()
        .find(|(candidate, _)| *candidate == code)
        .map(|(_, prefix)| *prefix)
        .unwrap_or_else(|| panic!("unknown hreflang code {code}"))
}

/// Strip the locale prefix from a `<loc>`, leaving the shared page path.
fn page_path(loc: &str) -> &str {
    let path = loc
        .strip_prefix("https://origa.jp")
        .unwrap_or_else(|| panic!("unexpected sitemap origin: {loc}"));
    let first = path.trim_start_matches('/').split('/').next().unwrap_or("");
    let prefix = SITEMAP_LOCALES
        .iter()
        .find(|(code, _)| *code == first)
        .map(|(_, prefix)| *prefix);
    match prefix {
        Some("") | None => path,
        Some(prefix) => {
            let rest = path.strip_prefix(prefix).unwrap();
            if rest.is_empty() { "/" } else { rest }
        },
    }
}

/// Expected locale coverage of a page, derived from its own `<loc>` path —
/// never from the alternates being checked. The partial clusters are pinned
/// by slug: they have no VI (JFT) or only VI (the VI-native trio).
fn expected_coverage(page: &str) -> (&'static [&'static str], &'static str) {
    const FULL: &[&str] = &["en", "ru", "ko", "vi", "ja"];
    const DOCS: &[&str] = &["en", "ru", "ko", "vi"];
    const JFT: &[&str] = &["en", "ru", "ko", "ja"];
    const VI_ONLY: &[&str] = &["vi"];
    const VI_ONLY_SLUGS: &[&str] = &[
        "jft-basic-preparation",
        "jft-basic-test-vietnam",
        "jft-basic-vs-jlpt-n4",
    ];

    if page == "/docs" || page.starts_with("/docs/") {
        return (DOCS, "en");
    }
    if let Some(slug) = page.strip_prefix("/blog/") {
        if VI_ONLY_SLUGS.contains(&slug) {
            return (VI_ONLY, "vi");
        }
        if slug == "jft-basic-ssw-japanese-test" {
            return (JFT, "en");
        }
    }
    (FULL, "en")
}

fn alternate_href(code: &str, page: &str) -> String {
    if page == "/" {
        if code == "en" {
            "https://origa.jp/".to_string()
        } else {
            format!("https://origa.jp{}", locale_prefix(code))
        }
    } else {
        format!("https://origa.jp{}{page}", locale_prefix(code))
    }
}

#[test]
fn every_url_block_has_full_hreflang_alternate_set() {
    // Every URL carries the exact hreflang set for its locale coverage, and
    // every alternate points at the matching URL of the same page. The
    // expected set comes from the page path (and the pinned partial
    // clusters), not from the alternates under test: dropping a JA alternate
    // from an EN block must not silently demote that block to four locales.
    let xml = sitemap_contents();
    for block in xml.split("<url>").skip(1) {
        let url_block = block.split("</url>").next().unwrap_or(block);
        let page = page_path(between(url_block, "<loc>", "</loc>"));
        let (codes, x_default) = expected_coverage(page);
        let mut expected: Vec<(String, String)> = codes
            .iter()
            .map(|code| ((*code).to_string(), alternate_href(code, page)))
            .collect();
        expected.push(("x-default".to_string(), alternate_href(x_default, page)));
        let actual = alternate_pairs(url_block);
        let expected_set: std::collections::HashSet<_> = expected.iter().collect();
        let actual_set: std::collections::HashSet<_> = actual.iter().collect();
        assert_eq!(
            actual_set, expected_set,
            "wrong hreflang codes or addresses in:\n{url_block}"
        );
        assert_eq!(
            actual.len(),
            expected.len(),
            "duplicate hreflang alternates in:\n{url_block}"
        );
    }
}

#[test]
fn no_unresolved_template_placeholders() {
    let xml = sitemap_contents();
    assert!(
        !xml.contains("{{"),
        "unresolved template placeholder in sitemap: {}",
        &xml[..xml.len().min(400)]
    );
}

#[test]
fn every_lastmod_is_an_iso_date() {
    let values = lastmod_values(&sitemap_contents());
    assert!(
        !values.is_empty(),
        "precondition: sitemap has <lastmod> entries"
    );
    for value in &values {
        assert!(
            is_iso_date(value),
            "<lastmod> must be YYYY-MM-DD, got {value:?}"
        );
    }
}

#[test]
fn lastmod_follows_loc_in_every_url() {
    // sitemaps.org 0.9 allows child elements of <url> in any order, but the
    // Google/Bing/Yandex crawlers we target all parse <loc> first; placing
    // <lastmod> immediately after <loc> (before hreflang alternates) is the
    // documented convention. This guards against a template edit that swaps
    // the order.
    let xml = sitemap_contents();
    for block in xml.split("<url>").skip(1) {
        let url_block = block.split("</url>").next().unwrap_or(block);
        let loc = url_block.find("<loc>");
        let lastmod = url_block.find("<lastmod>");
        match (loc, lastmod) {
            (Some(loc_idx), Some(lastmod_idx)) => {
                assert!(
                    loc_idx < lastmod_idx,
                    "<loc> must precede <lastmod> in: {url_block}"
                );
            },
            _ => panic!("<url> block missing <loc>/<lastmod>: {url_block}"),
        }
    }
}

/// Find the `<lastmod>` payload of the `<url>` block whose `<loc>` equals
/// `url`. Panics when absent — callers pin real URLs from the template.
fn lastmod_for_url(xml: &str, url: &str) -> String {
    let needle = format!("<loc>{url}</loc>");
    for block in xml.split("<url>").skip(1) {
        let url_block = block.split("</url>").next().unwrap_or(block);
        if url_block.contains(&needle) {
            let start = url_block
                .find("<lastmod>")
                .unwrap_or_else(|| panic!("no <lastmod> in block for {url}"))
                + "<lastmod>".len();
            let end = url_block[start..]
                .find("</lastmod>")
                .unwrap_or_else(|| panic!("unterminated <lastmod> for {url}"));
            return url_block[start..start + end].to_string();
        }
    }
    panic!("URL {url} not found in sitemap");
}

/// Read `lastmod` from a content file's frontmatter. Frontmatter dates are
/// the source of truth for the sitemap (see `build.rs::apply_per_url_lastmod`),
/// so the test compares rendered values against the files instead of literals
/// (a content edit must not require a test update).
fn frontmatter_lastmod(content_path: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("content")
        .join(content_path);
    let md = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("content file not found at {}: {e}", path.display()));
    let frontmatter = md
        .strip_prefix("---\n")
        .and_then(|rest| rest.split("\n---").next())
        .unwrap_or_else(|| panic!("{} must start with a frontmatter block", path.display()));
    frontmatter
        .lines()
        .find_map(|line| line.strip_prefix("lastmod: "))
        .map(|value| value.trim().to_string())
        .unwrap_or_else(|| panic!("`lastmod` missing in {}", path.display()))
}

#[test]
fn article_urls_carry_frontmatter_lastmod() {
    // The core freshness contract: article URLs must expose their own
    // frontmatter dates, not the build date. Each expectation is read from
    // the content file itself (frontmatter is the source of truth — see
    // `build.rs::apply_per_url_lastmod`), so a `lastmod` bump cannot pass
    // silently — the sitemap must follow the file — yet never needs a test
    // edit.
    let xml = sitemap_contents();
    let cases = [
        (
            "blog/ru/yaponskiy-s-nulya.md",
            "https://origa.jp/ru/blog/yaponskiy-s-nulya",
        ),
        (
            "blog/en/anki-alternative-japanese.md",
            "https://origa.jp/blog/anki-alternative-japanese",
        ),
        ("docs/ru/fsrs.md", "https://origa.jp/ru/docs/fsrs"),
        ("docs/ko/fsrs.md", "https://origa.jp/ko/docs/fsrs"),
        (
            "blog/en/how-many-kanji-to-learn.md",
            "https://origa.jp/blog/how-many-kanji-to-learn",
        ),
        (
            "blog/vi/jft-basic-test-vietnam.md",
            "https://origa.jp/vi/blog/jft-basic-test-vietnam",
        ),
        (
            "blog/ja/anki-alternative-japanese.md",
            "https://origa.jp/ja/blog/anki-alternative-japanese",
        ),
    ];
    for (content_path, url) in cases {
        assert_eq!(
            lastmod_for_url(&xml, url),
            frontmatter_lastmod(content_path),
            "{url} must use its frontmatter lastmod ({content_path})"
        );
    }
}

#[test]
fn lastmod_values_are_not_uniform_across_urls() {
    // Regression guard for the original defect: every deploy used to stamp
    // ALL urls with the same fresh date, which teaches crawlers to distrust
    // lastmod entirely. With frontmatter-driven dates the set must contain
    // more than one distinct value.
    let values = lastmod_values(&sitemap_contents());
    let unique: std::collections::HashSet<&String> = values.iter().collect();
    assert!(
        unique.len() > 1,
        "sitemap lastmod values must vary across URLs; got all-identical {unique:?}"
    );
}

/// Locale directory → sitemap path prefix. Blog covers every locale the
/// sitemap knows (derived from the single list); docs ship in four (the JA
/// docs files on disk still fall back to EN and stay out — issue #772).
const BLOG_CONTENT_LOCALES: &[(&str, &str)] = SITEMAP_LOCALES;
const DOCS_CONTENT_LOCALES: &[(&str, &str)] =
    &[("en", ""), ("ru", "/ru"), ("ko", "/ko"), ("vi", "/vi")];

/// Index URLs have no content file behind them.
const INDEX_URLS: &[&str] = &[
    "/blog", "/ru/blog", "/ko/blog", "/vi/blog", "/ja/blog", "/docs", "/ru/docs", "/ko/docs",
    "/vi/docs",
];

#[test]
fn sitemap_covers_every_content_file() {
    // Content↔sitemap parity, forward direction: every content file under
    // content/blog/{en,ru,ko,vi,ja} and content/docs/{en,ru,ko,vi} must have a
    // matching <loc> in the sitemap. JA docs are deliberately excluded (see
    // the locale lists). Catches the class, not an instance:
    // adding a content file without a sitemap URL fails here instead of
    // shipping a crawl gap (today slug == filename, so this is equivalent
    // to registry parity).
    let xml = sitemap_contents();
    let manifest_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let base = manifest_dir.join("content");
    for dir in ["blog", "docs"] {
        let locales = if dir == "blog" {
            BLOG_CONTENT_LOCALES
        } else {
            DOCS_CONTENT_LOCALES
        };
        for (code, prefix) in locales {
            let dir_path = base.join(dir).join(code);
            let entries = std::fs::read_dir(&dir_path)
                .unwrap_or_else(|e| panic!("cannot read {}: {e}", dir_path.display()));
            for entry in entries.flatten() {
                let path = entry.path();
                if path.extension().and_then(|e| e.to_str()) != Some("md") {
                    continue;
                }
                let stem = path
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .expect("md file must have a stem");
                let loc = if stem == "index" && dir == "docs" {
                    format!("https://origa.jp{prefix}/{dir}")
                } else {
                    format!("https://origa.jp{prefix}/{dir}/{stem}")
                };
                assert!(
                    xml.contains(&format!("<loc>{loc}</loc>")),
                    "sitemap must contain <loc>{loc}</loc> for {}",
                    path.display()
                );
            }
        }
    }
    // Reverse direction lives in its own test below so each direction
    // fails under its own name.
}

#[test]
fn every_sitemap_article_url_has_content_file() {
    // Every blog/docs <loc> in the sitemap must resolve to a content file.
    // Catches a URL left in the template after its article was removed.
    // Unknown shapes fail openly instead of being skipped: a new URL family
    // must extend the mapping below, not slip through a `continue`.
    let xml = sitemap_contents();
    let base = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("content");
    for block in xml.split("<url>").skip(1) {
        let url_block = block.split("</url>").next().unwrap_or(block);
        let loc_start = url_block
            .find("<loc>")
            .unwrap_or_else(|| panic!("sitemap <url> block without <loc>: {url_block}"));
        let after = &url_block[loc_start + "<loc>".len()..];
        let loc_end = after
            .find("</loc>")
            .unwrap_or_else(|| panic!("sitemap <loc> without closing tag: {url_block}"));
        let url = &after[..loc_end];
        let path = url
            .strip_prefix("https://origa.jp")
            .unwrap_or_else(|| panic!("sitemap <loc> outside the landing origin: {url}"));
        if INDEX_URLS.contains(&path) {
            continue;
        }
        // Static pages and locale roots have no content file.
        if !path.contains("/blog/") && !path.contains("/docs/") {
            continue;
        }
        let (locale_dir, rest) = if let Some(rest) = path.strip_prefix("/ru/") {
            ("ru", rest)
        } else if let Some(rest) = path.strip_prefix("/ko/") {
            ("ko", rest)
        } else if let Some(rest) = path.strip_prefix("/vi/") {
            ("vi", rest)
        } else if let Some(rest) = path.strip_prefix("/ja/") {
            ("ja", rest)
        } else if let Some(rest) = path.strip_prefix("/") {
            ("en", rest)
        } else {
            panic!("unrecognized sitemap URL shape: {url}");
        };
        let rel = if let Some(slug) = rest.strip_prefix("blog/") {
            format!("blog/{locale_dir}/{slug}.md")
        } else if let Some(slug) = rest.strip_prefix("docs/") {
            format!("docs/{locale_dir}/{slug}.md")
        } else {
            panic!("unrecognized sitemap URL shape: {url}");
        };
        let file = base.join(&rel);
        assert!(
            file.is_file(),
            "sitemap <loc>{url}</loc> has no content file (expected {rel})"
        );
    }
}
