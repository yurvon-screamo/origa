//! Part of `part_a.rs`, extracted without behavior change (uwuwu#3493).

use super::*;

#[allow(unused_imports, wildcard_imports)]
use self::part_c::*;
#[allow(unused_imports)]
mod part_c;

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
    let mut out = String::with_capacity(html.len());
    let mut chars = html.char_indices().peekable();
    let mut in_tag = false;
    while let Some((idx, c)) = chars.next() {
        if c == '<' {
            if copy_own_span_if_present(html, idx, &mut chars, &mut out) {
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
            copy_entity(&mut chars, &mut out);
            continue;
        }
        if is_anchor(c) {
            push_anchor_cluster(html, idx, c, &mut chars, &mut out);
        } else {
            out.push(c);
        }
    }
    out
}
