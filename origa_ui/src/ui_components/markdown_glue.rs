//! Gluing a word char to its trailing punctuation run so a wrapped
//! line never starts with terminal punctuation (Chromium's emergency
//! word-break ignores kinsoku rules, UAX #14 LB13).
//!
//! Operates on plain text only: tag interiors and HTML entities are
//! copied verbatim, and an existing glue span round-trips unchanged so
//! the pass is idempotent. Clusters split by a tag boundary are not
//! glued — quiz option strings are plain text.

use std::iter::Peekable;
use std::str::CharIndices;

/// Terminal punctuation that must never start a visual line.
const TRAILING_PUNCT: &str = "、。，．，．；：！？;:,.!?…»」』）)]";
const GLUE_SPAN_OPEN: &str = "<span class=\"markdown-no-break\">";
const GLUE_SPAN_CLOSE: &str = "</span>";

type CharIter<'a> = Peekable<CharIndices<'a>>;

fn is_anchor(c: char) -> bool {
    c.is_alphanumeric()
}

fn is_trailing_punct(c: char) -> bool {
    TRAILING_PUNCT.contains(c)
}

/// End offset of an existing glue span starting at `idx`, if present.
fn existing_glue_span_end(html: &str, idx: usize) -> Option<usize> {
    if !html[idx..].starts_with(GLUE_SPAN_OPEN) {
        return None;
    }
    let end = html[idx..].find(GLUE_SPAN_CLOSE)? + idx + GLUE_SPAN_CLOSE.len();
    Some(end)
}

/// Advance the iterator past every char before byte offset `end`.
fn advance_past(chars: &mut CharIter<'_>, end: usize) {
    while let Some(&(pos, _)) = chars.peek() {
        if pos >= end {
            break;
        }
        chars.next();
    }
}

/// Copy one HTML entity (`&amp;`, `&#39;`, …) verbatim: its `;` is
/// markup, not glueable punctuation.
fn copy_entity(chars: &mut CharIter<'_>, out: &mut String, first: char) {
    out.push(first);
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
}

/// The run of trailing punctuation right after the current position.
fn collect_trailing_run(chars: &mut CharIter<'_>) -> String {
    let mut punct_run = String::new();
    while let Some(&(_, next)) = chars.peek() {
        if !is_trailing_punct(next) {
            break;
        }
        punct_run.push(next);
        chars.next();
    }
    punct_run
}

/// Glue one anchor char to the punctuation run behind it, when there is one.
fn glue_word_cluster(html: &str, idx: usize, c: char, chars: &mut CharIter<'_>, out: &mut String) {
    let punct_run = collect_trailing_run(chars);
    if punct_run.is_empty() {
        out.push(c);
        return;
    }
    let anchor = &html[idx..idx + c.len_utf8()];
    out.push_str(GLUE_SPAN_OPEN);
    out.push_str(anchor);
    out.push_str(&punct_run);
    out.push_str(GLUE_SPAN_CLOSE);
}

/// Wrap every [word char + trailing punctuation run] cluster in a
/// `<span class="markdown-no-break">` so the browser treats it as an
/// unbreakable unit. The class resets the inherited eager breakers
/// (`word-break`/`overflow-wrap`) inside the span — without that reset the
/// parent `.markdown-text` styles re-enable breaking inside the span and
/// the glue is ineffective.
pub fn glue_trailing_punctuation(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut chars = html.char_indices().peekable();
    let mut in_tag = false;

    while let Some((idx, c)) = chars.next() {
        if c == '<' {
            // Idempotency: our own glue spans are copied verbatim so a
            // second pass does not nest spans.
            if let Some(end) = existing_glue_span_end(html, idx) {
                out.push_str(&html[idx..end]);
                advance_past(&mut chars, end);
                continue;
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
            copy_entity(&mut chars, &mut out, c);
            continue;
        }
        if is_anchor(c) {
            glue_word_cluster(html, idx, c, &mut chars, &mut out);
        } else {
            out.push(c);
        }
    }
    out
}
