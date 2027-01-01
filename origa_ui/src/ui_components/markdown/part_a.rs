//! Part of `markdown.rs`, extracted without behavior change (uwuwu#3493).

use super::*;

/// Wraps every [word char + trailing punctuation run] cluster in a
/// `<span class="markdown-no-break">` so the browser treats it as an
/// unbreakable unit. The class resets the inherited eager breakers
/// (`word-break`/`overflow-wrap`) inside the span — without that reset the
/// parent `.markdown-text` styles re-enable breaking inside the span and
/// the glue is ineffective.
///
/// Operates on plain text only: tag interiors and HTML entities are copied
/// verbatim. Clusters split by a tag boundary (e.g. `<em>bold</em>,`) are
/// not glued — quiz option strings are plain text, verified against
/// cdn/dictionary data.
pub(crate) fn glue_trailing_punctuation(html: &str) -> String {
    let is_anchor = |c: char| c.is_alphanumeric();
    let is_trailing = |c: char| TRAILING_PUNCT.contains(c);

    let mut out = String::with_capacity(html.len());
    let mut chars = html.char_indices().peekable();
    let mut in_tag = false;

    while let Some((idx, c)) = chars.next() {
        if c == '<' {
            // Idempotency: our own glue spans are copied verbatim so a
            // second pass does not nest spans.
            if html[idx..].starts_with("<span class=\"markdown-no-break\">") {
                if let Some(end) = html[idx..].find("</span>") {
                    let end = idx + end + "</span>".len();
                    out.push_str(&html[idx..end]);
                    // Re-sync the iterator past the copied block.
                    while let Some(&(pos, _)) = chars.peek() {
                        if pos >= end {
                            break;
                        }
                        chars.next();
                    }
                    continue;
                }
            }
            in_tag = true;
            out.push(c);
            continue;
        }
        if in_tag {
            if c == '>' {
                in_tag = false;
            }
            out.push(c);
            continue;
        }
        if c == '&' {
            // Copy HTML entities (&amp; &lt; &#39; …) verbatim: their ';'
            // is markup, not glueable punctuation.
            out.push(c);
            while let Some(&(_, next)) = chars.peek() {
                if next.is_ascii_alphanumeric() || next == '#' {
                    out.push(next);
                    chars.next();
                } else {
                    break;
                }
            }
            if let Some(&(_, ';')) = chars.peek() {
                out.push(';');
                chars.next();
            }
            continue;
        }
        if is_anchor(c) {
            let mut punct_run = String::new();
            while let Some(&(_, next)) = chars.peek() {
                if is_trailing(next) {
                    punct_run.push(next);
                    chars.next();
                } else {
                    break;
                }
            }
            if punct_run.is_empty() {
                out.push(c);
            } else {
                let anchor = &html[idx..idx + c.len_utf8()];
                out.push_str("<span class=\"markdown-no-break\">");
                out.push_str(anchor);
                out.push_str(&punct_run);
                out.push_str("</span>");
            }
        } else {
            out.push(c);
        }
    }
    out
}
#[component]
pub fn MarkdownText(
    #[prop(into)] content: Signal<String>,
    known_kanji: HashSet<char>,
    #[prop(optional, into)] variant: Signal<MarkdownVariant>,
    #[prop(optional, into)] class: Signal<String>,
    #[prop(optional, default = true)] furigana: bool,
    #[prop(optional, default = false)] glue_punctuation: bool,
    #[prop(optional, into)] test_id: Signal<String>,
) -> impl IntoView {
    let auth: Option<AuthStore> = use_context::<AuthStore>();
    let html_content = Memo::new(move |_| {
        let rendered = render_markdown(&content.get());
        let rendered = if furigana {
            // Both furigana sources install after the page may have mounted
            // (the tokenizer warms in the background, the grammar precompute
            // view is spawned): read their readiness so the block re-renders
            // when either arrives (uwuwu#3016).
            if let Some(store) = auth.clone() {
                let _ = store.is_dictionary_loaded.get();
                let _ = store.is_grammar_precompute_installed.get();
            }
            add_furigana_to_html(&rendered, &known_kanji)
        } else {
            rendered
        };
        if glue_punctuation {
            glue_trailing_punctuation(&rendered)
        } else {
            rendered
        }
    });

    let test_id_val = move || {
        let val = test_id.get();
        if val.is_empty() { None } else { Some(val) }
    };

    view! {
        <div
            class=move || {
                let variant_class = match variant.get() {
                    MarkdownVariant::Default => "prose prose-sm",
                    MarkdownVariant::Compact => "prose prose-xs",
                    MarkdownVariant::Large => "prose prose-lg",
                };
                format!("markdown-text {} {}", variant_class, class.get())
            }
            data-testid=test_id_val
        >
            <div inner_html=move || html_content.get() />
        </div>
    }
}
