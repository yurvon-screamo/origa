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

/// uwuwu#3439, uwuwu#3454: in JA and KO the headings start with the gothic
/// CJK face, so Latin letters and digits take Noto Sans (the same family
/// and metrics) instead of Cormorant Garamond, whose metrics set «5» of
/// «ひとつの言語に5つのアプリ» under the baseline of its neighbours. The
/// override is scoped to h1–h3: every other consumer of `--font-serif`
/// (the brand name in the header first of all) keeps the Cormorant stack
/// in all locales. The heading weight is 300, so the light cut of both
/// faces must be served next to the regular one.
#[test]
fn cjk_locales_lead_the_heading_stack_with_the_gothic_face() {
    let input = include_str!("../style/input.css");
    for (lang, name) in [("ja", "cjk-ja"), ("ko", "cjk-ko")] {
        let rule = input
            .find(&format!("html[lang=\"{lang}\"] :is(h1, h2, h3)"))
            .and_then(|start| {
                input[start..]
                    .find('}')
                    .map(|end| &input[start..start + end])
            })
            .unwrap_or_else(|| panic!("{lang} heading stack rule"));
        assert!(
            rule.contains(&format!("font-family: var(--font-heading-{name})")),
            "{lang} headings must switch the stack, got: {rule}"
        );
    }
    for (name, face) in [("cjk-ja", "Noto Sans JP"), ("cjk-ko", "Noto Sans KR")] {
        // The declaration up to its `;`, whitespace-normalized: the formatter
        // wraps long values, the pin is about the stack, not the line breaks.
        let declaration = input
            .find(&format!("--font-heading-{name}:"))
            .and_then(|start| {
                input[start..]
                    .find(';')
                    .map(|end| &input[start..start + end])
            })
            .unwrap_or_else(|| panic!("cjk heading stack {name}"))
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        assert!(
            declaration.starts_with(&format!(
                "--font-heading-{name}: \"{face}\", \"Noto Sans\","
            )),
            "{name} must lead with {face} and take Latin from Noto Sans, got: {declaration}"
        );
    }
    assert!(
        !input.contains("--font-serif-cjk"),
        "the heading stack is sans: its token must not be named serif"
    );
    assert!(
        !input.contains("html[lang=\"ja\"] {\n  --font-serif"),
        "the override must not replace --font-serif page-wide"
    );

    let artifact = include_str!("../style/landing.processed.css");
    for rule in [
        "html[lang=ja] :is(h1,h2,h3){font-family:var(--font-heading-cjk-ja)}",
        "html[lang=ko] :is(h1,h2,h3){font-family:var(--font-heading-cjk-ko)}",
    ] {
        assert!(artifact.contains(rule), "committed artifact lacks `{rule}`");
    }
}

/// The light cut of Noto Sans JP / KR is served for the weight-300 headings
/// of the JA and KO locales, from the same directory and the same
/// `unicode-range` as the regular cut.
#[test]
fn cjk_heading_faces_carry_the_light_weight() {
    let input = include_str!("../style/input.css");
    for (logical, family) in [("jp", "Noto Sans JP"), ("kr", "Noto Sans KR")] {
        let mut weights = Vec::new();
        for face in input.split("@font-face").skip(1) {
            let body = &face[..face.find('}').unwrap_or(face.len())];
            if body.contains(&format!("font-family: \"{family}\";")) {
                let weight = body
                    .lines()
                    .find_map(|l| l.trim().strip_prefix("font-weight: "))
                    .unwrap_or_else(|| panic!("weight of a {family} face"));
                weights.push(weight.trim_end_matches(';').to_string());
            }
        }
        weights.sort();
        assert_eq!(
            weights,
            ["300", "400"],
            "{family} must be served in weights 300 and 400"
        );
    }

    let fonts = include_str!("../public/fonts/landing/LICENSE.txt");
    for name in ["noto-sans-jp-300-", "noto-sans-kr-300-"] {
        let declared = input
            .lines()
            .find(|l| l.contains(name))
            .unwrap_or_else(|| panic!("@font-face for {name}"));
        let file = declared
            .split("/fonts/landing/")
            .nth(1)
            .and_then(|rest| rest.split('\"').next())
            .unwrap_or_else(|| panic!("file name of {name}"));
        assert!(
            fonts.contains(file),
            "LICENSE.txt must list the served face {file}"
        );
        assert!(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("public/fonts/landing")
                .join(file)
                .is_file(),
            "the declared face {file} must exist"
        );
    }
}
