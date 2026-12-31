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
    // The formatter wraps long selectors: rules are searched whitespace-normalized.
    let flat = normalize(input);
    for (lang, name) in [("ja", "cjk-ja"), ("ko", "cjk-ko")] {
        let rule = flat
            .find(&format!("html[lang=\"{lang}\"] :is(h1, h2, h3"))
            .and_then(|start| flat[start..].find('}').map(|end| &flat[start..start + end]))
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
        "html[lang=ja] :is(h1,h2,h3,.blog-post__body h1:first-of-type,.docs-article__body h1:first-of-type){font-family:var(--font-heading-cjk-ja)}",
        "html[lang=ko] :is(h1,h2,h3,.blog-post__body h1:first-of-type,.docs-article__body h1:first-of-type){font-family:var(--font-heading-cjk-ko)}",
    ] {
        let wanted = normalize(rule);
        assert!(
            normalize(artifact).contains(&wanted),
            "committed artifact lacks `{wanted}`"
        );
    }
}

/// Specificity (ids, classes, elements) of a comment-free selector list, as
/// the cascade sees it: the highest of its complex selectors. Covers the simple shapes
/// the landing stylesheets use: type selectors, classes, `[attr]`,
/// pseudo-classes, and `:is()` / `:not()` / `:where()` (the first two take
/// their most specific argument, the last one counts as nothing).
fn specificity(selector: &str) -> (usize, usize, usize) {
    let mut parts = Vec::new();
    let (mut depth, mut start) = (0usize, 0usize);
    for (i, ch) in selector.char_indices() {
        match ch {
            '(' => depth += 1,
            ')' => depth -= 1,
            ',' if depth == 0 => parts.push(&selector[start..i]),
            _ => {},
        }
        if ch == ',' && depth == 0 {
            start = i + 1;
        }
    }
    parts.push(&selector[start..]);
    parts
        .iter()
        .map(|p| complex_specificity(p.trim()))
        .max()
        .unwrap()
}

fn complex_specificity(complex: &str) -> (usize, usize, usize) {
    let mut total = (0, 0, 0);
    let (mut depth, mut start) = (0usize, 0usize);
    for (i, ch) in complex.char_indices() {
        match ch {
            '(' => depth += 1,
            ')' => depth -= 1,
            ' ' | '>' | '+' | '~' if depth == 0 => {
                let part = &complex[start..i];
                if !part.is_empty() && !matches!(part, ">" | "+" | "~") {
                    total = add(total, compound_specificity(part));
                }
                start = i + 1;
            },
            _ => {},
        }
    }
    let last = &complex[start..];
    if !last.is_empty() {
        total = add(total, compound_specificity(last));
    }
    total
}

fn add(a: (usize, usize, usize), b: (usize, usize, usize)) -> (usize, usize, usize) {
    (a.0 + b.0, a.1 + b.1, a.2 + b.2)
}

fn compound_specificity(compound: &str) -> (usize, usize, usize) {
    let mut spec = (0, 0, 0);
    let mut rest = compound;
    while !rest.is_empty() {
        let (head, tail) = split_compound(rest);
        rest = tail;
        let head = head.trim();
        if matches!(head, "" | "*" | "|" | ":") {
        } else if let Some(arg) = head
            .strip_prefix(":is(")
            .or_else(|| head.strip_prefix(":not("))
        {
            let arg = arg.strip_suffix(')').unwrap_or(arg);
            spec = add(spec, specificity(arg));
        } else if head.starts_with(":where(") {
            // counts as nothing
        } else if head.starts_with("::") {
            // pseudo-element: not part of the (id, class, element) triple
        } else if head.starts_with(':') {
            spec.1 += 1;
        } else if head.starts_with('#') {
            spec.0 += 1;
        } else if head.starts_with('.') || head.starts_with('[') {
            spec.1 += 1;
        } else {
            spec.2 += 1;
        }
    }
    spec
}

fn split_compound(compound: &str) -> (&str, &str) {
    let delimiter = |ch: char| matches!(ch, '.' | ':' | '#' | '[' | ' ' | '>' | '+' | '~');
    let first = compound.chars().next().unwrap_or(' ');
    let end = match first {
        // `[attr=value]`: to the closing bracket
        '[' => compound.find(']').map(|i| i + 1),
        // `::before`: a pseudo-element of its own
        ':' if compound.starts_with("::") => compound[2..]
            .char_indices()
            .find(|(_, ch)| delimiter(*ch))
            .map(|(i, _)| i + 2),
        // `:is(…)`, `:nth-child(…)`: to the closing parenthesis
        ':' if compound.contains('(') => compound.find(')').map(|i| i + 1),
        // `:first-of-type`, `.class`, `#id`, `tag`
        _ => compound
            .char_indices()
            .skip(1)
            .find(|(_, ch)| delimiter(*ch))
            .map(|(i, _)| i),
    }
    .unwrap_or(compound.len());
    compound.split_at(end.max(1))
}

/// The specificity calculator against the shapes the landing uses.
#[test]
fn specificity_calculator_matches_the_cascade() {
    for (selector, expected) in [
        ("h1", (0, 0, 1)),
        (".home-hero__title", (0, 1, 0)),
        ("html[lang=\"ja\"]", (0, 1, 1)),
        (".blog-post__body h1:first-of-type", (0, 2, 1)),
        ("#id .class p:hover", (1, 2, 1)),
        (
            "html[lang=\"ja\"] :is(h1, h2, h3, .blog-post__body h1:first-of-type)",
            (0, 3, 2),
        ),
        ("h1, .a .b h2", (0, 2, 1)),
        ("a::before", (0, 0, 1)),
    ] {
        assert_eq!(specificity(selector), expected, "{selector}");
    }
}

/// The cascade contract of the heading override (uwuwu#3454): every rule of
/// the stylesheets that sets `--font-serif` on an `h1`–`h3` must be less
/// specific than the override, or the JA/KO headings of that container keep
/// Cormorant for Latin letters and digits — the #3439 symptom back on the
/// most visible heading of a blog post or a docs page.
#[test]
fn heading_override_outspecifies_every_serif_heading_rule() {
    let input = strip_comments(include_str!("../style/input.css"));
    let landing = strip_comments(include_str!("../style/landing.css"));
    let input = input.as_str();
    let landing = landing.as_str();

    let flat_input = normalize(&strip_comments(input));
    let overrides: Vec<_> = ["ja", "ko"]
        .iter()
        .map(|lang| {
            let rule = flat_input
                .find(&format!("html[lang=\"{lang}\"] :is(h1, h2, h3"))
                .and_then(|start| {
                    flat_input[start..]
                        .find('{')
                        .map(|end| &flat_input[start..start + end])
                })
                .unwrap_or_else(|| panic!("{lang} heading stack rule"));
            specificity(rule)
        })
        .collect();
    assert_eq!(overrides[0], overrides[1], "ja and ko overrides must match");
    let r#override = overrides[0];

    for (name, css) in [("input.css", input), ("landing.css", landing)] {
        for (selector, block) in rules(css) {
            if !block.contains("font-family: var(--font-serif)") {
                continue;
            }
            if !selector
                .split(',')
                .any(|s| s.contains("h1") || s.contains("h2") || s.contains("h3"))
            {
                continue;
            }
            let spec = specificity(selector);
            assert!(
                spec < r#override,
                "`{selector}` ({name}) sets --font-serif on a heading at                  specificity {spec:?}; the JA/KO override is {override:?} and                  loses the cascade there — add the container to the override                  or lower the rule"
            );
        }
    }
}

/// The stylesheet without its `/* … */` comments: a comment that quotes a
/// selector (landing.css explains its rules that way) must not leak into the
/// prelude of the rule that follows it.
/// The stylesheet on single-spaced lines: the formatter's line wraps must
/// not decide whether a rule is found.
fn normalize(css: &str) -> String {
    css.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .replace("( ", "(")
        .replace(" )", ")")
}

fn strip_comments(css: &str) -> String {
    let mut out = String::with_capacity(css.len());
    let mut rest = css;
    while let Some(start) = rest.find("/*") {
        out.push_str(&rest[..start]);
        let Some(end) = rest[start..].find("*/") else {
            break;
        };
        rest = &rest[start + end + 2..];
    }
    out.push_str(rest);
    out
}

/// `(selector, block)` pairs of a comment-free stylesheet with one nesting level
/// (`@media { … }`): the prelude of each innermost block and its body.
fn rules(css: &str) -> Vec<(&str, &str)> {
    let mut out = Vec::new();
    let mut rest = css;
    while let Some(open) = rest.find('{') {
        let (prelude, after) = rest.split_at(open);
        let Some(close) = after.find('}') else { break };
        let (body, tail) = after[1..].split_at(close - 1);
        let selector = prelude.rsplit(['}', '{']).next().unwrap_or(prelude).trim();
        if !body.contains('{') && !selector.starts_with('@') {
            out.push((selector, body));
        }
        rest = tail;
    }
    out
}

/// The light cut of Noto Sans JP / KR is served for the weight-300 headings
/// of the JA and KO locales, from the same directory and the same
/// `unicode-range` as the regular cut.
#[test]
fn cjk_heading_faces_carry_the_light_weight() {
    let input = include_str!("../style/input.css");
    for family in ["Noto Sans JP", "Noto Sans KR"] {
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
