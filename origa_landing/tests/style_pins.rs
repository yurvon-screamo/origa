//! Style pins for the landing card borders (task origa#404).
//!
//! The landing instance of the "279" card-in-a-card family: card classes
//! carried an offset `::after` pseudo-element with its own border, which
//! reads as a second frame. The canon is one border level per card —
//! cf. PR #937 for the product-side pins of the same family. This file pins
//! the fixed state: the offset frame pseudo-elements stay gone and each
//! card keeps exactly its own 1px border.

#![cfg(feature = "ssr")]
// Test code: `unwrap()`/`expect()` are the assertion language of tests (clippy.toml
// exempts `#[test]` bodies; integration tests and their helpers are not `#[cfg(test)]`).
#![allow(clippy::unwrap_used, clippy::expect_used)]
const CSS: &str = include_str!("../style/landing.css");

/// Card classes that must not carry the offset-frame `::after` again.
const NO_OFFSET_FRAME_SELECTORS: [&str; 4] = [
    "download-secondary__card",
    "home-feature-card",
    "feat-step",
    "intg-card",
];

/// Base selectors whose own border is the only frame level.
const ONE_BORDER_SELECTORS: [&str; 4] = [
    ".download-secondary__card {",
    ".home-feature-card {",
    ".feat-step {",
    ".intg-card {",
];

#[test]
fn card_classes_keep_no_offset_frame_pseudo_elements() {
    for selector in NO_OFFSET_FRAME_SELECTORS {
        let pin = format!("{selector}::after");
        assert!(
            !CSS.contains(&pin),
            "{selector}::after is back — the offset frame reads as a \
             second border on the card (canon: one border level per card)"
        );
    }
}

#[test]
fn card_classes_keep_their_own_single_border() {
    for selector in ONE_BORDER_SELECTORS {
        let block = rule_block(selector)
            .unwrap_or_else(|| panic!("{selector} rule is missing from style/landing.css"));
        assert!(
            block.contains("border: 1px solid var(--border-dark);"),
            "{selector} must keep exactly its own 1px border"
        );
    }
}

#[test]
fn listening_band_is_a_frameless_wrapper() {
    let block = rule_block(".feat-listening__band {")
        .expect(".feat-listening__band rule is missing from style/landing.css");
    assert!(
        !block.contains("border:"),
        ".feat-listening__band must not frame its framed capability tiles \
         (card-in-a-card); it stays a padding wrapper"
    );
}

/// Returns the body of the first top-level rule for an exact selector
/// (the stylesheet has no nested braces outside `@media`, and none of the
/// pinned selectors live inside a media query).
fn rule_block(selector: &str) -> Option<&str> {
    let start = CSS.find(selector)?;
    let open = CSS[start..].find('{')? + start;
    let close = CSS[open..].find('}')? + open;
    Some(&CSS[open + 1..close])
}

/// uwuwu#3439: in JA and KO the heading stack starts with the gothic CJK
/// face, so Latin letters and digits take Noto Sans (the same family and
/// metrics) instead of Cormorant Garamond, whose metrics set «5» of
/// «ひとつの言語に5つのアプリ» under the baseline of its neighbours.
#[test]
fn cjk_locales_lead_the_heading_stack_with_the_gothic_face() {
    let input = include_str!("../style/input.css");
    let ja = input
        .find("html[lang=\"ja\"]")
        .and_then(|start| {
            input[start..]
                .find('}')
                .map(|end| &input[start..start + end])
        })
        .expect("ja heading stack override");
    assert!(
        ja.contains("--font-serif: var(--font-serif-cjk-ja)"),
        "ja headings must switch the stack, got: {ja}"
    );
    let ko = input
        .find("html[lang=\"ko\"]")
        .and_then(|start| {
            input[start..]
                .find('}')
                .map(|end| &input[start..start + end])
        })
        .expect("ko heading stack override");
    assert!(ko.contains("--font-serif: var(--font-serif-cjk-ko)"));
    for (name, face) in [("cjk-ja", "Noto Sans JP"), ("cjk-ko", "Noto Sans KR")] {
        let line = input
            .lines()
            .find(|l| l.contains(&format!("--font-serif-{name}:")))
            .expect("cjk heading stack");
        assert!(
            line.trim_start()
                .starts_with(&format!("--font-serif-{name}: \"{face}\", \"Noto Sans\",")),
            "{name} must lead with {face} and take Latin from Noto Sans, got: {line}"
        );
    }
    let artifact = include_str!("../style/landing.processed.css");
    for rule in [
        "html[lang=ja]{--font-serif:var(--font-serif-cjk-ja)}",
        "html[lang=ko]{--font-serif:var(--font-serif-cjk-ko)}",
    ] {
        assert!(artifact.contains(rule), "committed artifact lacks `{rule}`");
    }
}
