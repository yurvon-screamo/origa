use crate::dictionary::furigana_dict::{FuriganaEntry, FuriganaStore};
use crate::dictionary::kanji::{KanjiInfo, get_kanji_info, get_kanji_list};
use crate::domain::japanese::katakana_to_hiragana;
use crate::domain::knowledge::kanji_structure::neighbours;
use std::collections::HashMap;

/// One run of a word: a kanji run or a kana run, with its slice of the
/// whole-word reading.
use super::reading_options::convert_script;

/// Segment of a kun reading (uwuwu #3484): the reading body without the
/// kanji's own okurigana, so splicing it into a word never doubles the
/// word okurigana. The corpus stores full kun forms with no segment
/// dot, so the body is the furigana span at position 0 of a word that
/// starts with the kanji and reads exactly `full_reading` (the
/// `kun_body_candidates` precedent in `utils`); a dotted reading cuts
/// at the first dot first. Exactly one distinct body wins; zero or
/// several distinct bodies drop the candidate.
pub(in super::super) fn kun_segment(
    kanji: char,
    full_reading: &str,
    entries: &[FuriganaEntry],
) -> Option<String> {
    if let Some((body, _)) = full_reading.split_once('.') {
        return (!body.is_empty()).then(|| body.to_string());
    }
    let normalized = katakana_to_hiragana(full_reading);
    let mut bodies: Vec<String> = Vec::new();
    for entry in entries {
        if !entry.text.starts_with(kanji) || katakana_to_hiragana(&entry.reading) != normalized {
            continue;
        }
        for span in &entry.reading_spans {
            if span.start_index == 0 && !span.text.is_empty() {
                let body = katakana_to_hiragana(&span.text);
                if !bodies.contains(&body) {
                    bodies.push(body);
                }
            }
        }
    }
    if bodies.len() == 1 {
        bodies.pop()
    } else {
        None
    }
}

/// Candidate segments for the target slot: the kanji's other non-rare
/// readings first, then its neighbours', then same-level kanji readings,
/// each converted to the script of the slot reading. On-readings enter
/// as they are; kun-readings enter as their segment (uwuwu #3484), the
/// rarity check running on the full reading before extraction. The
/// prefixed furigana entries are memoized per kanji for the call.
pub(in super::super) fn target_reading_candidates(
    target: char,
    info: &KanjiInfo,
    slot_reading: &str,
    dict: &FuriganaStore,
) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut memo: HashMap<char, Vec<FuriganaEntry>> = HashMap::new();
    let push_from = |kanji: char, out: &mut Vec<String>, memo: &mut HashMap<_, _>| {
        if let Ok(other) = get_kanji_info(&kanji.to_string()) {
            let entries = memo
                .entry(kanji)
                .or_insert_with(|| dict.lookup_prefixed(&kanji.to_string()));
            let readings = other
                .on_readings()
                .iter()
                .map(|reading| (reading, false))
                .chain(other.kun_readings().iter().map(|reading| (reading, true)));
            for (reading, is_kun) in readings {
                if other.is_rare_reading(reading) {
                    continue;
                }
                let segment = if is_kun {
                    kun_segment(kanji, reading, entries)
                } else {
                    Some(reading.clone())
                };
                let Some(segment) = segment else {
                    continue;
                };
                let converted = convert_script(&segment, slot_reading);
                if !out.contains(&converted) {
                    out.push(converted);
                }
            }
        }
    };
    push_from(target, &mut out, &mut memo);
    for neighbour in neighbours(target, 16) {
        push_from(neighbour, &mut out, &mut memo);
    }
    for same_level in get_kanji_list(info.jlpt())
        .iter()
        .map(|i| i.kanji())
        .take(64)
    {
        push_from(same_level, &mut out, &mut memo);
    }
    out
}
