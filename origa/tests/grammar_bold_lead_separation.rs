//! NFT-1 (uwuwu#2585): no bold lead at a line start in the shipped
//! grammar corpus may be glued to the following text by a single newline.
//! The NFT-1 class is paragraph-start bold fragments (string start,
//! after a blank line, or after a heading line); the detector below
//! counts the line-start superset — any bold fragment at the start of
//! a line, including a soft break mid-paragraph. On both shipped
//! snapshots (before and after the pass) the two sets coincide.
//!
//! The corpus pass that introduced this invariant converted 300
//! occurrences of `**lead**\ntext` (single newline renders as a space
//! inside one markdown paragraph, so the lead glued to the text on
//! grammar-detail) into `**lead**\n\ntext` — the lead becomes its own
//! paragraph, matching the corpus's pre-existing separated leads.
//! The sha256 pin alone does not protect the class: a future corpus
//! snapshot that reintroduces a glued lead would pass the pin gate as
//! soon as the pin is bumped. This test pins the invariant itself, in
//! every string field and locale of the shipped corpus.
//!
//! Run-in leads (`**lead** text`, continuation in the same paragraph)
//! are a second, valid corpus style and are outside the class.
//!
//! Graceful-skips locally when the v3 corpus is absent (fresh clone) or
//! newer than the committed pin (corpus deploy window open); CI fails
//! loudly on both, because it unpacks the corpus and the pin from the
//! artifact. See `common/grammar_corpus.rs`.

// Test code: `unwrap()`/`expect()` are the assertion language of tests (clippy.toml
// exempts `#[test]` bodies; integration tests and their helpers are not `#[cfg(test)]`).
#![allow(clippy::unwrap_used, clippy::expect_used)]
#[path = "common/grammar_corpus.rs"]
mod grammar_corpus;

/// Count bold fragments at the start of a line (string start or right
/// after `\n`) immediately followed by a single newline — a newline
/// that is not part of a blank line and has text after it. This is the
/// line-start superset of the NFT-1 paragraph-start class: a soft
/// break mid-paragraph (`текст\n**термин**\nпродолжение`) also counts,
/// pinned by `bold_fragment_after_soft_line_break_counts_as_glued`.
/// Fragments containing a newline are not leads and never count.
fn glued_bold_leads(text: &str) -> usize {
    let bytes = text.as_bytes();
    let mut count = 0;
    let mut search_from = 0;
    while let Some(open_rel) = text[search_from..].find("**") {
        let open = search_from + open_rel;
        let Some(close_rel) = text[open + 2..].find("**") else {
            break;
        };
        let close = open + 2 + close_rel;
        let fragment = &text[open + 2..close];
        search_from = close + 2;
        if fragment.contains('\n') {
            continue;
        }
        let at_line_start = open == 0 || bytes[open - 1] == b'\n';
        if !at_line_start {
            continue;
        }
        let after = close + 2;
        let single_newline = after < bytes.len()
            && bytes[after] == b'\n'
            && !(after + 1 < bytes.len() && bytes[after + 1] == b'\n')
            && after + 1 < bytes.len();
        if single_newline {
            count += 1;
        }
    }
    count
}

fn total_glued_bold_leads(value: &serde_json::Value) -> usize {
    match value {
        serde_json::Value::String(text) => glued_bold_leads(text),
        serde_json::Value::Array(items) => items.iter().map(total_glued_bold_leads).sum(),
        serde_json::Value::Object(fields) => fields.values().map(total_glued_bold_leads).sum(),
        _ => 0,
    }
}

#[test]
fn bold_lead_followed_by_single_newline_counts_as_glued() {
    assert_eq!(glued_bold_leads("**Общие факты**\nЭта форма также…"), 1);
    assert_eq!(glued_bold_leads("# Заголовок\n**Лиды**\nТекст"), 1);
    assert_eq!(glued_bold_leads("Абзац.\n\n**Лиды**\nТекст"), 1);
}

#[test]
fn bold_fragment_after_soft_line_break_counts_as_glued() {
    assert_eq!(glued_bold_leads("Текст\n**термин**\nпродолжение"), 1);
}

#[test]
fn bold_lead_followed_by_blank_line_is_separated() {
    assert_eq!(glued_bold_leads("**Лиды**\n\nТекст"), 0);
}

#[test]
fn run_in_bold_continuing_same_line_is_not_glued() {
    assert_eq!(glued_bold_leads("**Лиды:** текст продолжается"), 0);
    assert_eq!(glued_bold_leads("Текст **термин**\nпродолжение"), 0);
}

/// The shipped corpus (and the CDN snapshot it pins) must carry zero
/// glued bold leads in any field or locale — the #2585 corpus pass
/// took the count from 300 to 0, and this pin keeps it there.
#[test]
fn shipped_grammar_corpus_has_no_glued_bold_leads() {
    if grammar_corpus::corpus_pin_drifted("grammar_bold_lead_separation") {
        return;
    }
    let path = origa::corpus::cdn_dir()
        .join("grammar")
        .join("grammar_v3.json");
    if !origa::corpus::corpus_available("grammar_bold_lead_separation", &path) {
        return;
    }
    let raw = std::fs::read_to_string(&path).unwrap_or_else(|err| {
        panic!(
            "cannot read grammar store at {}: {err} — a present-but-broken corpus is a seed bug",
            path.display()
        )
    });
    let corpus: serde_json::Value = serde_json::from_str(&raw).expect("v3 corpus parses");

    assert_eq!(
        total_glued_bold_leads(&corpus),
        0,
        "glued bold leads (single newline after a line-start bold \
         fragment) re-entered grammar_v3.json — separate them with a \
         blank line (uwuwu#2585, NFT-1)"
    );
}
