use std::collections::HashSet;

use ammonia::clean;
use ego_tree::NodeRef;
use leptos::prelude::*;
use origa::domain::{furiganize_text, furiganize_text_precomputed};

use crate::store::auth_store::AuthStore;
use pulldown_cmark::{Options, Parser, html};
use scraper::{Html, Node};
#[allow(unused_imports, wildcard_imports)]
pub use self::part_a::*;
#[allow(unused_imports, wildcard_imports)]
use self::part_b::*;
#[allow(unused_imports, wildcard_imports)]
use self::part_c::*;
#[allow(unused_imports)]
mod part_c;

#[allow(unused_imports)]
mod part_b;

#[allow(unused_imports)]
mod part_a;


#[derive(Clone, Copy, PartialEq, Default, Debug)]
pub enum MarkdownVariant {
    #[default]
    Default,
    Compact,
    Large,
}

/// Terminal punctuation that must never start a visual line. Chromium's
/// emergency word-break ignores kinsoku rules (UAX #14 LB13), so a wrapped
/// line can start with "," / ";" / "!" / "、" — gluing is required.
const TRAILING_PUNCT: &str = "、。，．，．；：！？;:,.!?…»」』）)]";


fn render_markdown(content: &str) -> String {
    let mut options = Options::empty();
    options.insert(Options::ENABLE_STRIKETHROUGH);
    options.insert(Options::ENABLE_TABLES);

    let parser = Parser::new_ext(content, options);
    let mut html_output = String::new();
    html::push_html(&mut html_output, parser);

    clean(&html_output)
}

// Furigana is intentionally skipped inside existing ruby markup to avoid
// nested <ruby> elements. Code-fence (<pre><code>) content is NOT skipped:
// grammar "how_to_form" blocks are still rendered as code fences and
// contain Japanese-language content that needs furigana (see
// cdn/grammar/rules/*.json). Grammar "examples" fences are converted to
// paragraphs before rendering (ui_components::markdown_examples), so the
// furigana pass applies to them as plain text nodes — same result, no
// fence dependency.
const SKIP_TAGS: &[&str] = &["ruby", "rt", "rp"];

/// HTML void elements: no content model, no closing tag. Emitting one is
/// not merely invalid — Chromium's HTML parser acts on an end tag `</br>`
/// as a `<br>` start tag (HTML5 §in-body), so `add_furigana_to_html`'s
/// round-trip used to double every hard break (the "false indents" bug:
/// an empty line appeared between the JP example line and its translation).
const VOID_TAGS: &[&str] = &[
    "area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "param", "source",
    "track", "wbr",
];

fn is_void_element(tag: &str) -> bool {
    VOID_TAGS.contains(&tag)
}

/// Serializes the opening tag. Attribute values come from the sanitized
/// markdown render (ammonia/pulldown-cmark output) and are written verbatim.
fn write_element_start(elem: &scraper::node::Element, output: &mut String) {
    output.push_str(&format!("<{}", elem.name()));
    for (name, value) in elem.attrs() {
        output.push_str(&format!(" {}=\"{}\"", name, value));
    }
    output.push('>');
}




#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui_components::example_fences_to_paragraphs;

    #[test]
    fn test_render_basic_markdown() {
        let input = "**bold** and *italic*";
        let output = render_markdown(input);
        assert!(output.contains("<strong>bold</strong>"));
        assert!(output.contains("<em>italic</em>"));
    }

    #[test]
    fn test_render_heading() {
        let input = "# Heading 1\n## Heading 2";
        let output = render_markdown(input);
        assert!(output.contains("<h1>Heading 1</h1>"));
        assert!(output.contains("<h2>Heading 2</h2>"));
    }

    #[test]
    fn test_render_list() {
        let input = "- item 1\n- item 2";
        let output = render_markdown(input);
        assert!(output.contains("<ul>"));
        assert!(output.contains("<li>item 1</li>"));
        assert!(output.contains("<li>item 2</li>"));
    }

    #[test]
    fn test_render_code() {
        let input = "`inline code`";
        let output = render_markdown(input);
        assert!(output.contains("<code>inline code</code>"));
    }

    #[test]
    fn test_render_link() {
        let input = "[text](https://example.com)";
        let output = render_markdown(input);
        assert!(output.contains("<a"));
        assert!(output.contains("href=\"https://example.com\""));
        assert!(output.contains(">text</a>"));
    }

    #[test]
    fn test_sanitize_script_tag() {
        let input = "<script>alert('xss')</script>";
        let output = render_markdown(input);
        assert!(!output.contains("<script>"));
        assert!(!output.contains("alert"));
    }

    #[test]
    fn test_sanitize_javascript_link() {
        let input = "[click](javascript:alert('xss'))";
        let output = render_markdown(input);
        assert!(!output.contains("javascript:"));
    }

    #[test]
    fn test_sanitize_event_handler() {
        let input = "<img src=\"x\" onerror=\"alert('xss')\">";
        let output = render_markdown(input);
        assert!(!output.contains("onerror"));
    }

    #[test]
    fn test_empty_input() {
        let output = render_markdown("");
        assert!(output.is_empty());
    }

    #[test]
    fn glue_wraps_letter_with_trailing_punctuation() {
        let out = glue_trailing_punctuation("стремительный, проворный");
        assert_eq!(
            out,
            "стремительны<span class=\"markdown-no-break\">й,</span> проворный"
        );
    }

    #[test]
    fn glue_wraps_punctuation_runs() {
        let out = glue_trailing_punctuation("проворный; молниеносный");
        assert!(out.contains("<span class=\"markdown-no-break\">й;</span>"));
    }

    #[test]
    fn glue_handles_japanese_punctuation() {
        let out = glue_trailing_punctuation("はやい、すばやい");
        assert!(out.contains("<span class=\"markdown-no-break\">い、</span>"));
    }

    #[test]
    fn glue_no_change_without_punctuation() {
        assert_eq!(glue_trailing_punctuation("просто текст"), "просто текст");
    }

    #[test]
    fn glue_preserves_tag_interiors() {
        let out = glue_trailing_punctuation("<p class=\"x\">слово, второе</p>");
        assert!(out.starts_with("<p class=\"x\">"));
        assert!(out.ends_with("</p>"));
        assert!(out.contains("<span class=\"markdown-no-break\">о,</span>"));
    }

    #[test]
    fn glue_preserves_html_entities() {
        // &amp; must not be treated as an anchor+punct cluster
        let out = glue_trailing_punctuation("rock &amp; roll, друг");
        assert!(out.contains("&amp;"));
        assert!(out.contains("<span class=\"markdown-no-break\">l,</span>"));
    }

    #[test]
    fn glue_span_is_idempotent() {
        let once = glue_trailing_punctuation("быстрый, скорый");
        let twice = glue_trailing_punctuation(&once);
        assert_eq!(once, twice);
    }

    #[test]
    fn glue_does_not_touch_punctuation_alone() {
        // A punctuation run not preceded by a word char (e.g. after a space
        // or at string start) is not wrapped: there is nothing to glue to.
        assert_eq!(glue_trailing_punctuation("..."), "...");
    }

    #[test]
    fn test_add_furigana_preserves_html_structure() {
        let html = "<p>Hello world</p>";
        let known_kanji = HashSet::new();
        let output = add_furigana_to_html(html, &known_kanji);
        assert!(output.contains("<p>"));
        assert!(output.contains("</p>"));
        assert!(output.contains("Hello"));
        assert!(output.contains("world"));
    }

    #[test]
    fn test_add_furigana_skips_code_tag() {
        let html = "<code>test</code>";
        let known_kanji = HashSet::new();
        let output = add_furigana_to_html(html, &known_kanji);
        assert!(output.contains("<code>test</code>"));
    }

    #[test]
    fn test_pre_tag_not_skipped_for_furigana() {
        // Regression for issue #178 W-12: grammar-rule example blocks are
        // rendered as <pre><code>...</code></pre> by pulldown-cmark when the
        // source uses ``` ``` ``` fences. All 3253 example blocks across 332
        // grammar rule files contain Japanese language content (audit-verified)
        // and need furigana. Keeping <pre> out of SKIP_TAGS lets the text-node
        // walker apply ruby markup to these example blocks.
        //
        // Note on test scope: a full behavioral test that asserts ruby markup
        // appears inside <pre> requires the lindera dictionary to be loaded,
        // which is not available in `origa_ui` unit tests. The behavioral
        // verification lives in `origa/src/domain/furigana.rs` integration
        // tests (e.g. `furigana_text_unknown_kanji_gets_reading`) which run
        // with the real CDN dictionary. This const-membership test guards
        // the regression path that would re-introduce `<pre>` to SKIP_TAGS.
        assert!(
            !SKIP_TAGS.contains(&"pre"),
            "pre must not be skipped: furigana is needed inside grammar example code-fences"
        );
        assert!(SKIP_TAGS.contains(&"ruby"));
        assert!(SKIP_TAGS.contains(&"rt"));
        assert!(SKIP_TAGS.contains(&"rp"));
    }

    #[test]
    fn test_add_furigana_skips_ruby_tag() {
        let html = "<ruby>食<rt>しょく</rt></ruby>";
        let known_kanji = HashSet::new();
        let output = add_furigana_to_html(html, &known_kanji);
        assert!(output.contains("<ruby>"));
        assert!(output.contains("<rt>"));
    }

    #[test]
    fn test_add_furigana_preserves_links() {
        let html = "<a href=\"https://example.com\">link</a>";
        let known_kanji = HashSet::new();
        let output = add_furigana_to_html(html, &known_kanji);
        assert!(output.contains("href=\"https://example.com\""));
        assert!(output.contains(">link</a>"));
    }

    #[test]
    fn test_add_furigana_nested_elements() {
        let html = "<div><p>text</p></div>";
        let known_kanji = HashSet::new();
        let output = add_furigana_to_html(html, &known_kanji);
        assert!(output.contains("<div>"));
        assert!(output.contains("<p>"));
        assert!(output.contains("text"));
        assert!(output.contains("</p>"));
        assert!(output.contains("</div>"));
    }

    #[test]
    fn test_add_furigana_code_inside_p() {
        let html = "<p>text <code>code</code> more</p>";
        let known_kanji = HashSet::new();
        let output = add_furigana_to_html(html, &known_kanji);
        assert!(output.contains("text"));
        assert!(output.contains("<code>code</code>"));
        assert!(output.contains("more"));
    }

    #[test]
    fn furigana_pass_preserves_whitespace_only_text_nodes() {
        // Regression (uwuwu#2257): the softbreak between a bold heading and
        // an inline-code badge ("**Вежливость**" / "`～ます`" in the corpus)
        // is a whitespace-only text node. The furigana pass used to feed it
        // through the domain, which returns an empty segment list for
        // whitespace without kanji — the separator vanished and the badge
        // stuck to the word ("Вежливость～ます").
        let html = "<p><strong>Вежливость</strong>\n<code>～ます</code></p>";
        let output = add_furigana_to_html(html, &HashSet::new());
        assert!(
            output.contains("</strong>\n<code>～ます</code>"),
            "whitespace-only node must survive the furigana pass verbatim; got: {output}"
        );
    }

    #[test]
    fn furigana_pass_preserves_other_whitespace_only_nodes() {
        // Tester widening of the uwuwu#2257 pin: the bug class is any
        // whitespace-only text node, not just the corpus "\n" softbreak —
        // spaces/tabs before an inline link or at a paragraph start must
        // survive verbatim too, or inline elements stick together.
        let cases: [(&str, &str); 3] = [
            (
                "<p><strong>Вежливость</strong>   <code>～ます</code></p>",
                "</strong>   <code>～ます</code>",
            ),
            (
                "<p><strong>Тема</strong>\t<a href=\"https://example.com\">ссылка</a></p>",
                "</strong>\t<a href=\"https://example.com\">ссылка</a>",
            ),
            (
                "<p>  <code>～ます</code></p>",
                "<p>  <code>～ます</code></p>",
            ),
        ];
        for (html, expected) in cases {
            let output = add_furigana_to_html(html, &HashSet::new());
            assert!(
                output.contains(expected),
                "whitespace-only node must survive verbatim; expected {expected:?} in: {output}"
            );
        }
    }

    #[test]
    fn test_render_hard_break() {
        let input = "line1  \nline2";
        let output = render_markdown(input);
        assert!(
            output.contains("<br"),
            "Expected hard break, got: {}",
            output
        );
    }

    #[test]
    fn furigana_pass_serializes_hard_break_without_closing_tag() {
        // Regression for the "false indents" bug report (task VwvKYcJQHp):
        // the furigana DOM round-trip used to emit `</br>` for the hard
        // break. Chromium's HTML parser treats an end tag `</br>` as another
        // `<br>` start tag (HTML5 §in-body: parse error acted on as a br
        // start token), so every hard break rendered as TWO breaks with an
        // empty line between the JP example line and its translation.
        let html = "<p>line1<br />\nline2</p>";
        let output = add_furigana_to_html(html, &HashSet::new());
        assert!(
            !output.contains("</br>"),
            "void <br> must not get a closing tag (it re-parses as a second <br>); got: {output}"
        );
        assert_eq!(
            output.matches("<br").count(),
            1,
            "exactly one break must survive the round-trip; got: {output}"
        );
    }

    #[test]
    fn furigana_pass_serializes_thematic_break_without_closing_tag() {
        // Same void-serialization contract for <hr>.
        let html = "<p>a</p>\n<hr />\n<p>b</p>";
        let output = add_furigana_to_html(html, &HashSet::new());
        assert!(
            !output.contains("</hr>"),
            "void <hr> must not get a closing tag; got: {output}"
        );
        assert!(output.contains("<hr"), "got: {output}");
    }

    #[test]
    fn furigana_pass_keeps_example_fences_break_count() {
        // Full grammar-examples pipeline: three JP/RU fences become three
        // paragraphs, each with exactly one hard break — no phantom empty
        // lines from re-parsed `</br>` end tags.
        let fences = "```\nこの荷物の重さは三キロです。\nЭтот багаж весит три килограмма.\n```\n\n```\nこのジャムの甘さはちょうどいいです。\nЭтот джем в меру сладкий.\n```\n\n```\n図書館の静かさに驚きました。\nМеня удивило, насколько тихо было в библиотеке.\n```";
        let rendered = render_markdown(&example_fences_to_paragraphs(fences));
        let output = add_furigana_to_html(&rendered, &HashSet::new());
        assert_eq!(
            output.matches("<p>").count(),
            3,
            "each fence stays its own paragraph; got: {output}"
        );
        assert_eq!(
            output.matches("<br").count(),
            3,
            "one break per example pair; got: {output}"
        );
        assert!(
            !output.contains("</br>"),
            "no re-parseable br end tags; got: {output}"
        );
    }
}
