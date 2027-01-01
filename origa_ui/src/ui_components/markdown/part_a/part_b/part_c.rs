//! Helpers for `glue_trailing_punctuation`, extracted without behavior change (uwuwu#3493).

use super::*;

use std::iter::Peekable;
use std::str::CharIndices;

type Chars<'a> = Peekable<CharIndices<'a>>;

/// Copies an already-glued span verbatim so a second pass does not nest
/// spans. Returns true when the block at `idx` was one of ours.
pub(super) fn copy_own_span_if_present(
    html: &str,
    idx: usize,
    chars: &mut Chars<'_>,
    out: &mut String,
) -> bool {
    if !html[idx..].starts_with("<span class=\"markdown-no-break\">") {
        return false;
    }
    let Some(end) = html[idx..].find("</span>") else {
        return false;
    };
    let end = idx + end + "</span>".len();
    out.push_str(&html[idx..end]);
    // Re-sync the iterator past the copied block.
    while let Some(&(pos, _)) = chars.peek() {
        if pos >= end {
            break;
        }
        chars.next();
    }
    true
}

/// Copies an HTML entity (`&amp;`, `&lt;`, `&#39;` …) verbatim: its `;`
/// is markup, not glueable punctuation. The leading `&` is consumed here.
pub(super) fn copy_entity(chars: &mut Chars<'_>, out: &mut String) {
    out.push('&');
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

/// Emits one anchor char plus its trailing punctuation run, wrapped in a
/// no-break span when the run is non-empty.
pub(super) fn push_anchor_cluster(
    html: &str,
    idx: usize,
    c: char,
    chars: &mut Chars<'_>,
    out: &mut String,
) {
    let mut punct_run = String::new();
    while let Some(&(_, next)) = chars.peek() {
        if TRAILING_PUNCT.contains(next) {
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
}
