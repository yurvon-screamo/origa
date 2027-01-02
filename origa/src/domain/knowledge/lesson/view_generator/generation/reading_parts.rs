use crate::domain::japanese::JapaneseChar;

/// One run of a word: a kanji run or a kana run, with its slice of the
/// whole-word reading.
pub(super) struct ReadingPart {
    pub(super) text: String,
    pub(super) reading: String,
    pub(super) is_kanji: bool,
}

/// Splits a word and its reading into kana/kanji runs with aligned
/// readings. Kana runs match the reading literally; a kanji run takes
/// everything up to the next kana anchor (or the end). `None` when the
/// reading does not fit the word shape.
pub(super) fn reading_parts(word: &str, reading: &str) -> Option<Vec<ReadingPart>> {
    let mut runs: Vec<(bool, String)> = Vec::new();
    for ch in word.chars() {
        let kanji = ch.is_kanji();
        match runs.last_mut() {
            Some((last_kanji, text)) if *last_kanji == kanji => text.push(ch),
            _ => runs.push((kanji, ch.to_string())),
        }
    }
    let reading_chars: Vec<char> = reading.chars().collect();
    let mut parts = Vec::with_capacity(runs.len());
    let mut pos = 0usize;
    for (index, (is_kanji, text)) in runs.iter().enumerate() {
        if !is_kanji {
            let len = text.chars().count();
            let slice: String = reading_chars.get(pos..pos + len)?.iter().collect();
            if slice != *text {
                return None;
            }
            pos += len;
            parts.push(ReadingPart {
                text: text.clone(),
                reading: slice,
                is_kanji: false,
            });
            continue;
        }
        // The kanji run ends where the following kana run begins in the
        // reading; the last run takes the remainder.
        let end = match runs.get(index + 1) {
            None => reading_chars.len(),
            Some((_, anchor)) => {
                let anchor_chars: Vec<char> = anchor.chars().collect();
                let mut found = None;
                let mut scan = pos;
                while scan + anchor_chars.len() <= reading_chars.len() {
                    if reading_chars[scan..scan + anchor_chars.len()] == anchor_chars[..] {
                        found = Some(scan);
                        break;
                    }
                    scan += 1;
                }
                found?
            },
        };
        let slice: String = reading_chars.get(pos..end)?.iter().collect();
        if slice.is_empty() {
            return None;
        }
        pos = end;
        parts.push(ReadingPart {
            text: text.clone(),
            reading: slice,
            is_kanji: true,
        });
    }
    (pos == reading_chars.len()).then_some(parts)
}

/// Parts from a dictionary entry's per-kanji reading spans: adjacent
/// kanji (相手) stay separate pieces, unlike the run alignment. Gaps
/// between spans must be kana (okurigana) — their reading is themselves.
/// The composed readings must reproduce the entry reading.
pub(super) fn reading_parts_from_entry(
    word: &str,
    entry: &crate::dictionary::furigana_dict::FuriganaEntry,
) -> Option<Vec<ReadingPart>> {
    if entry.reading_spans.is_empty() {
        return reading_parts(word, &entry.reading);
    }
    let chars: Vec<char> = word.chars().collect();
    let fits = entry
        .reading_spans
        .iter()
        .all(|s| s.end_index < chars.len() && s.start_index <= s.end_index);
    if !fits {
        return None;
    }
    let mut parts = Vec::new();
    let mut last_end = 0usize;
    let kana_gap = |from: usize, to: usize, parts: &mut Vec<ReadingPart>| -> Option<()> {
        if from >= to {
            return Some(());
        }
        let gap: String = chars[from..to].iter().collect();
        if gap.chars().any(|c| c.is_kanji()) {
            return None;
        }
        parts.push(ReadingPart {
            text: gap.clone(),
            reading: gap,
            is_kanji: false,
        });
        Some(())
    };
    for span in &entry.reading_spans {
        kana_gap(last_end, span.start_index, &mut parts)?;
        let text: String = chars[span.start_index..=span.end_index].iter().collect();
        parts.push(ReadingPart {
            text,
            reading: span.text.clone(),
            is_kanji: true,
        });
        last_end = span.end_index + 1;
    }
    kana_gap(last_end, chars.len(), &mut parts)?;
    let composed: String = parts.iter().map(|p| p.reading.as_str()).collect();
    (composed == entry.reading).then_some(parts)
}
