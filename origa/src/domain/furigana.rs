use std::collections::HashSet;

use crate::dictionary::furigana_dict::{
    FuriganaEntry, FuriganaStore, ReadingSpan, get_furigana_dict, is_furigana_dict_loaded,
};
use crate::domain::JapaneseText;
use crate::domain::furigana_annotator::AnnotatedSpan;
use crate::domain::{
    OrigaError, hiragana_to_katakana, japanese::JapaneseChar, lookup_precomputed,
    tokenizer::tokenize_text,
};

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct FuriganaSegment {
    text: String,
    reading: Option<String>,
    is_known: bool,
}

impl FuriganaSegment {
    pub fn new(text: String, reading: Option<String>, is_known: bool) -> Self {
        Self {
            text,
            // Owner norm 29.11 (uwuwu#1783): ruby readings are katakana on
            // every surface, whatever script the source stored. This is the
            // single entrance for readings from spans, tokens and context.
            reading: reading.map(|r| hiragana_to_katakana(&r)),
            is_known,
        }
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn reading(&self) -> Option<&str> {
        self.reading.as_deref()
    }

    pub fn has_reading(&self) -> bool {
        self.reading.is_some()
    }

    pub fn is_known(&self) -> bool {
        self.is_known
    }
}

pub fn furiganize_segments(
    text: &str,
    known_kanji: &HashSet<char>,
) -> Result<Vec<FuriganaSegment>, OrigaError> {
    // Kanji-free fast path: furigana attaches only to kanji, so texts
    // without kanji (phrase translations, Latin fragments) render as one
    // plain segment without touching any dictionary.
    if !text.contains_kanji() {
        return if text.trim().is_empty() {
            Ok(Vec::new())
        } else {
            Ok(vec![FuriganaSegment::new(text.to_string(), None, false)])
        };
    }

    // Precomputed fast path: the store is keyed by this exact render
    // string. Entries with empty spans serve token translations only —
    // see the `precomputed` module contract — and must not shadow the
    // live paths below.
    if let Some(entry) = lookup_precomputed(text)
        && !entry.furigana_spans.is_empty()
    {
        return Ok(spans_to_segments(entry.furigana_spans, known_kanji));
    }

    // Single-word fast path: card words are dictionary lemmas, so the
    // furigana dictionary answers them directly — no tokenizer needed.
    if let Some(dict) = get_furigana_dict()
        && let Some(span) = annotate_single_word(text, dict)
    {
        return Ok(spans_to_segments(vec![span], known_kanji));
    }

    if is_furigana_dict_loaded() {
        let spans = crate::domain::furigana_annotator::annotate_text(text)?;
        return Ok(spans_to_segments(spans, known_kanji));
    }

    let tokens = tokenize_text(text).map_err(|e| OrigaError::FuriganaError {
        reason: e.to_string(),
    })?;
    Ok(tokens
        .into_iter()
        .map(|token| token_to_furigana_segment(token, known_kanji))
        .collect())
}

/// Curated preferred readings, keyed by the exact `lookup_word` key.
/// One row (uwuwu#1982): 敵's dictionary lists かたき first, but every
/// corpus surface agrees on てき — Sudachi tokenizes it as テキ in and out
/// of context, all example f-pairs read てき, and the kanji frequency is
/// テキ 128 against かたき 8. Owner-sanctioned narrow fix (11.12.2026);
/// the class-wide audit lives in uwuwu#2259.
const PREFERRED_READINGS: &[(&str, &str)] = &[("敵", "てき")];

/// Single-word preferred readings (uwuwu#2423): words where the reading
/// of the first shown meaning's JMdict entry differs from the furigana
/// dictionary's first entry, proven by the slice-0 probe over the raw
/// JMdict XML (report and evidence list in the task body; owner chose
/// this proven subset 14.12.2026, the unproven remainder is uwuwu#2450).
/// These rows act only on the single-word path (`annotate_single_word`);
/// the sentence annotator never sees this table. Sorted by word.
const SINGLE_WORD_PREFERRED_READINGS: &[(&str, &str)] = &[
    ("一時", "いちじ"),
    ("他所", "たしょ"),
    ("仲間", "なかま"),
    ("入用", "にゅうよう"),
    ("凡", "ぼん"),
    ("助手", "じょしゅ"),
    ("和", "わ"),
    ("回る", "まわる"),
    ("嫉み", "そねみ"),
    ("嫉む", "そねむ"),
    ("宿酔", "しゅくすい"),
    ("山脈", "さんみゃく"),
    ("巌", "いわお"),
    ("序", "じょ"),
    ("廟", "びょう"),
    ("数", "かず"),
    ("書", "しょ"),
    ("本", "ほん"),
    ("杼", "ひ"),
    ("梳く", "すく"),
    ("河岸", "かし"),
    ("猟", "りょう"),
    ("目標", "もくひょう"),
    ("真赤", "まあか"),
    ("石塊", "せっかい"),
    ("祖", "そ"),
    ("秋", "あき"),
    ("範", "はん"),
    ("菌", "きん"),
    ("蝌蚪", "かと"),
    ("詩", "し"),
    ("鉤", "かぎ"),
    ("長刀", "ちょうとう"),
    ("門", "もん"),
    ("風", "かぜ"),
    ("香しい", "かぐわしい"),
];

fn curated_entry_in<'a>(
    table: &[(&str, &str)],
    key: &str,
    entries: &'a [FuriganaEntry],
) -> Option<&'a FuriganaEntry> {
    let &(_, preferred) = table.iter().find(|(word, _)| *word == key)?;
    let preferred = hiragana_to_katakana(preferred);
    entries
        .iter()
        .find(|entry| hiragana_to_katakana(&entry.reading) == preferred)
}

/// The curated entry for `key` when the dictionary actually carries the
/// preferred reading, otherwise `None` (the caller falls through to its
/// next rule; the single-word choice falls through to the first entry).
/// Readings compare after the katakana norm, like every surface.
pub(crate) fn curated_entry<'a>(
    key: &str,
    entries: &'a [FuriganaEntry],
) -> Option<&'a FuriganaEntry> {
    curated_entry_in(PREFERRED_READINGS, key, entries)
}

/// Single-word entry choice: the #1982 curated row wins when present,
/// then the uwuwu#2423 single-word row, then the first entry (the
/// historical behavior, kept for every not-yet-curated word — e.g.
/// 明日 stays on あした). The sentence annotator keeps using
/// `curated_entry` + hint matching only, so the single-word rows
/// never override context. Readings compare after the katakana norm.
fn single_word_preferred_entry<'a>(
    key: &str,
    entries: &'a [FuriganaEntry],
) -> Option<&'a FuriganaEntry> {
    curated_entry_in(PREFERRED_READINGS, key, entries)
        .or_else(|| curated_entry_in(SINGLE_WORD_PREFERRED_READINGS, key, entries))
        .or_else(|| entries.first())
}

/// Resolves the furigana of a whole string treated as one dictionary
/// word. Mirrors the `Single` branch of the annotator's
/// `resolve_annotation` (katakana-normalized reading, span layout), but
/// skips tokenization: the caller guarantees the text is already a lemma.
fn annotate_single_word(text: &str, dict: &FuriganaStore) -> Option<AnnotatedSpan> {
    let entries = dict.lookup_word(text);
    let best = single_word_preferred_entry(text, &entries)?;
    Some(AnnotatedSpan {
        text: text.to_string(),
        reading: Some(best.reading.clone()),
        reading_spans: best
            .reading_spans
            .iter()
            .map(|span| ReadingSpan {
                start_index: span.start_index,
                end_index: span.end_index,
                text: span.text.clone(),
            })
            .collect(),
    })
}

fn token_to_furigana_segment(
    token: crate::domain::tokenizer::TokenInfo,
    known_kanji: &HashSet<char>,
) -> FuriganaSegment {
    let surface = token.orthographic_surface_form().to_string();
    let contains_kanji = surface.chars().any(|c| c.is_kanji());

    if contains_kanji {
        let all_kanji_known = surface
            .chars()
            .filter(|c| c.is_kanji())
            .all(|c| known_kanji.contains(&c));

        let reading = token.phonological_surface_form();
        let reading = if reading.is_empty() {
            None
        } else {
            Some(reading.to_string())
        };
        FuriganaSegment::new(surface, reading, all_kanji_known)
    } else {
        FuriganaSegment::new(surface, None, false)
    }
}

pub(crate) fn spans_to_segments(
    spans: Vec<AnnotatedSpan>,
    known_kanji: &HashSet<char>,
) -> Vec<FuriganaSegment> {
    spans
        .into_iter()
        .flat_map(|span| {
            let has_kanji = span.text.chars().any(|c| c.is_kanji());
            if span.reading_spans.is_empty() || !has_kanji {
                let reading = if has_kanji { span.reading } else { None };
                let is_known = reading.is_some()
                    && span
                        .text
                        .chars()
                        .filter(|c| c.is_kanji())
                        .all(|c| known_kanji.contains(&c));
                vec![FuriganaSegment::new(span.text, reading, is_known)]
            } else {
                apply_reading_spans(&span.text, &span.reading_spans, known_kanji)
            }
        })
        .collect()
}

fn apply_reading_spans(
    text: &str,
    spans: &[ReadingSpan],
    known_kanji: &HashSet<char>,
) -> Vec<FuriganaSegment> {
    let chars: Vec<char> = text.chars().collect();

    // Reading spans come from the JmdictFurigana entry matched by lemma, but
    // they are laid over the token surface. With SudachiDict the surface can
    // be shorter than the dictionary word (and indices are char-based there),
    // so an out-of-range span used to panic mid-poll and kill the wasm
    // executor. Any span that does not fit the surface exactly is dropped,
    // and the segment carries no reading at all (uwuwu#2259): attaching the
    // first partial span text to the whole segment taught readings like
    // フレア over 触, which is worse than no ruby.
    let spans_fit = !spans.is_empty()
        && spans
            .iter()
            .all(|s| s.end_index < chars.len() && s.start_index <= s.end_index);
    if !spans_fit {
        return vec![FuriganaSegment::new(text.to_string(), None, false)];
    }

    let mut segments = Vec::new();
    let mut last_end: usize = 0;

    for span in spans {
        let start = span.start_index;
        let end = span.end_index;

        if start > last_end {
            let gap: String = chars[last_end..start].iter().collect();
            if !gap.is_empty() {
                segments.push(FuriganaSegment::new(gap, None, false));
            }
        }

        let base_text: String = chars[start..=end].iter().collect();
        let is_known = base_text
            .chars()
            .filter(|c| c.is_kanji())
            .all(|c| known_kanji.contains(&c));
        segments.push(FuriganaSegment::new(
            base_text,
            Some(span.text.clone()),
            is_known,
        ));

        last_end = end + 1;
    }

    if last_end < chars.len() {
        let tail: String = chars[last_end..].iter().collect();
        if !tail.is_empty() {
            segments.push(FuriganaSegment::new(tail, None, false));
        }
    }

    segments
}

fn html_escape(s: &str) -> String {
    let mut result = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => result.push_str("&amp;"),
            '<' => result.push_str("&lt;"),
            '>' => result.push_str("&gt;"),
            '"' => result.push_str("&quot;"),
            _ => result.push(c),
        }
    }
    result
}

pub fn furiganize_text_html(segments: &[FuriganaSegment]) -> String {
    segments
        .iter()
        .map(|seg| match &seg.reading {
            Some(reading) => {
                let class = if seg.is_known { "furigana-hidden furigana-ruby" } else { "furigana-ruby" };
                format!(
                    "<ruby class=\"{}\">{}<rp>(</rp><rt class=\"furigana-rt\">{}</rt><rp>)</rp></ruby>",
                    class, html_escape(&seg.text), html_escape(reading)
                )
            }
            None => html_escape(&seg.text),
        })
        .collect()
}

pub fn furiganize_text(text: &str, known_kanji: &HashSet<char>) -> Result<String, OrigaError> {
    let segments = furiganize_segments(text, known_kanji)?;
    Ok(furiganize_text_html(&segments))
}

/// Precompute-path twin of [`furiganize_text`]: renders the store's
/// furigana spans for exactly this string. Returns `None` when the store
/// has no usable entry (no entry, or empty spans per the `precomputed`
/// contract) — the caller then falls back to the live path.
pub fn furiganize_text_precomputed(text: &str, known_kanji: &HashSet<char>) -> Option<String> {
    let entry = lookup_precomputed(text)?;
    if entry.furigana_spans.is_empty() {
        return None;
    }
    Some(furiganize_text_html(&spans_to_segments(
        entry.furigana_spans,
        known_kanji,
    )))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{PrecomputedEntry, install_precomputed_entry, reset_precomputed_store};
    use rstest::rstest;

    // The store key is synthetic but still contains kanji: `furiganize_segments`
    // exits before the store on kanji-free text. No dictionary-backed card
    // path can install it, so a parallel writer cannot overwrite these spans.
    const PRECOMPUTE_HIT_KEY: &str = "__TEST_HIT_KANJI_語__";

    #[test]
    fn should_create_segment_with_reading() {
        let segment = FuriganaSegment::new("食べ".to_string(), Some("タベ".to_string()), false);
        assert_eq!(segment.text(), "食べ");
        assert_eq!(segment.reading(), Some("タベ"));
        assert!(segment.has_reading());
        assert!(!segment.is_known());
    }

    #[test]
    fn should_create_segment_without_reading() {
        let segment = FuriganaSegment::new("たべ".to_string(), None, false);
        assert_eq!(segment.text(), "たべ");
        assert_eq!(segment.reading(), None);
        assert!(!segment.has_reading());
    }

    #[test]
    fn should_create_segment_with_known_kanji() {
        let segment = FuriganaSegment::new("食".to_string(), Some("ショク".to_string()), true);
        assert!(segment.is_known());
    }

    #[test]
    fn should_furiganize_kanji_word_with_reading() {
        crate::corpus::real_dictionaries_or_skip!();
        let known_kanji: HashSet<char> = HashSet::new();
        let segments = furiganize_segments("食べ物", &known_kanji).unwrap();
        assert!(!segments.is_empty());
        assert!(segments.iter().any(|s| s.has_reading()));
    }

    /// Real-corpus furigana store built from the local JmdictFurigana.txt.
    /// `init_real_dictionaries` does not load the furigana dictionary and
    /// the process-global slot may already carry an embedded test fixture
    /// without the word under test — so corpus pins build their own store
    /// and call the resolver directly. Skips (locally) when unseeded.
    fn real_furigana_store() -> Option<FuriganaStore> {
        let path = crate::corpus::cdn_dir().join("dictionaries/JmdictFurigana.txt");
        if crate::corpus::corpus_absent(&path, "JmdictFurigana dictionary") {
            return None;
        }
        let content = std::fs::read_to_string(&path).expect("JmdictFurigana read (probed above)");
        Some(FuriganaStore::Owned(
            crate::dictionary::furigana_dict::FuriganaDictionary::from_text(&content)
                .expect("JmdictFurigana parses"),
        ))
    }

    /// uwuwu#1982: the question side of the 敵 card must teach てき, not the
    /// dictionary's first entry かたき — the example's context pairs already
    /// read てき (ADR-084), so the card contradicted itself.
    #[test]
    fn teki_word_single_reading_is_teki() {
        let Some(dict) = real_furigana_store() else {
            return;
        };

        let span = annotate_single_word("敵", &dict).expect("敵 is in JmdictFurigana");

        assert_eq!(span.reading.as_deref(), Some("てき"), "span: {span:?}");
    }

    /// uwuwu#1982 slice 2: the resolver reading for 敵 must hit the
    /// composite pitch-audio key 敵|てき in the real index, not fall back
    /// to the bare word clip.
    #[test]
    fn teki_word_pitch_lookup_hits_composite_key() {
        let Some(dict) = real_furigana_store() else {
            return;
        };
        let pitch_path = crate::corpus::cdn_dir().join("pitch/index.json");
        if crate::corpus::corpus_absent(&pitch_path, "pitch audio index") {
            return;
        }
        let pitch_json = std::fs::read_to_string(&pitch_path).expect("pitch index (probed above)");
        let index = crate::dictionary::pitch_audio::PitchAudioIndex::from_json(&pitch_json)
            .expect("pitch index parses");

        let span = annotate_single_word("敵", &dict).expect("敵 is in JmdictFurigana");
        let reading_hira = crate::domain::katakana_to_hiragana(
            span.reading.as_deref().expect("敵 resolves a reading"),
        );
        let entry = index
            .find_audio_for_reading("敵", &reading_hira)
            .expect("pitch entry for 敵");
        let composite = index
            .get_entry("敵|てき")
            .expect("composite key 敵|てき exists in the real pitch index");
        assert_eq!(
            entry.file(),
            composite.file(),
            "resolver reading {reading_hira} must hit the composite clip, \
             got bare-word fallback {:?}",
            index.get_entry("敵").map(|e| e.file())
        );
    }

    #[test]
    fn should_furiganize_hiragana_without_reading() {
        crate::corpus::real_dictionaries_or_skip!();
        let known_kanji: HashSet<char> = HashSet::new();
        let segments = furiganize_segments("たべもの", &known_kanji).unwrap();
        assert!(!segments.is_empty());
        assert!(segments.iter().all(|s| !s.has_reading()));
    }

    // Standalone kanji that Lindera classifies as Unknown (no UniDic lemma on
    // its own — e.g. 璃 in character names) carries no derivable kana reading,
    // so the furigana segment must surface `reading == None` rather than
    // `Some("")`. An empty-string reading would render `<rt></rt>` and lie via
    // `has_reading() == true`.
    #[test]
    fn should_furiganize_unknown_kanji_without_empty_reading() {
        crate::corpus::real_dictionaries_or_skip!();
        let known_kanji: HashSet<char> = HashSet::new();
        // 杏璃 is a single token in SudachiDict now; 蕗 alone is not a lemma,
        // so a name ending in it takes the unknown-kanji path.
        let segments = furiganize_segments("杏蕩", &known_kanji).unwrap();
        let ri = segments
            .iter()
            .find(|s| s.text().contains("蕩"))
            .expect("unknown-kanji segment should exist");
        assert_eq!(ri.reading(), None);
        assert!(
            !ri.has_reading(),
            "unknown kanji must not carry an empty-string reading, got {:?}",
            ri.reading()
        );
    }

    #[test]
    fn should_furiganize_mixed_text() {
        crate::corpus::real_dictionaries_or_skip!();
        let known_kanji: HashSet<char> = HashSet::new();
        let segments = furiganize_segments("食べます", &known_kanji).unwrap();
        assert!(!segments.is_empty());
    }

    #[test]
    fn should_furiganize_non_japanese_text() {
        let known_kanji: HashSet<char> = HashSet::new();
        let segments = furiganize_segments("hello", &known_kanji).unwrap();
        assert_eq!(segments.len(), 1);
        assert_eq!(segments[0].text(), "hello");
        assert!(!segments[0].has_reading());
    }

    #[test]
    fn should_furiganize_mixed_japanese_and_ascii() {
        crate::corpus::real_dictionaries_or_skip!();
        let known_kanji: HashSet<char> = HashSet::new();
        let segments = furiganize_segments("hello食べ物world", &known_kanji).unwrap();
        assert!(!segments.is_empty());
        assert!(
            segments
                .iter()
                .any(|s| s.text() == "hello" && !s.has_reading())
        );
        assert!(
            segments
                .iter()
                .any(|s| s.text() == "world" && !s.has_reading())
        );
    }

    #[test]
    fn should_generate_html_for_segment_with_reading() {
        let segments = vec![FuriganaSegment::new(
            "食".to_string(),
            Some("ショク".to_string()),
            false,
        )];
        let html = furiganize_text_html(&segments);
        assert_eq!(
            html,
            "<ruby class=\"furigana-ruby\">食<rp>(</rp><rt class=\"furigana-rt\">ショク</rt><rp>)</rp></ruby>"
        );
    }

    #[test]
    fn should_generate_html_for_segment_without_reading() {
        let segments = vec![FuriganaSegment::new("たべ".to_string(), None, false)];
        let html = furiganize_text_html(&segments);
        assert_eq!(html, "たべ");
    }

    #[test]
    fn should_generate_html_for_mixed_segments() {
        let segments = vec![
            FuriganaSegment::new("食".to_string(), Some("ショク".to_string()), false),
            FuriganaSegment::new("べ".to_string(), None, false),
        ];
        let html = furiganize_text_html(&segments);
        assert_eq!(
            html,
            "<ruby class=\"furigana-ruby\">食<rp>(</rp><rt class=\"furigana-rt\">ショク</rt><rp>)</rp></ruby>べ"
        );
    }

    #[test]
    fn should_generate_html_with_hidden_furigana_for_known_kanji() {
        let segments = vec![FuriganaSegment::new(
            "食".to_string(),
            Some("ショク".to_string()),
            true,
        )];
        let html = furiganize_text_html(&segments);
        assert_eq!(
            html,
            "<ruby class=\"furigana-hidden furigana-ruby\">食<rp>(</rp><rt class=\"furigana-rt\">ショク</rt><rp>)</rp></ruby>"
        );
    }

    #[test]
    fn should_furiganize_text_backwards_compatible() {
        crate::corpus::real_dictionaries_or_skip!();
        let known_kanji: HashSet<char> = HashSet::new();
        let result = furiganize_text("食べ物", &known_kanji).unwrap();
        assert!(result.contains("<ruby"));
        assert!(result.contains("<rt class=\"furigana-rt\">"));
    }

    #[test]
    fn kanji_free_text_renders_one_plain_segment_without_dictionaries() {
        let known_kanji: HashSet<char> = HashSet::new();

        let segments = furiganize_segments("hello world", &known_kanji).unwrap();
        let reading = furiganize_segments("Привет мир", &known_kanji).unwrap();

        assert_eq!(segments.len(), 1);
        assert_eq!(segments[0].text(), "hello world");
        assert!(!segments[0].has_reading());
        assert_eq!(reading.len(), 1);
        assert_eq!(reading[0].text(), "Привет мир");
    }

    #[test]
    fn empty_text_returns_no_segments_without_dictionaries() {
        let known_kanji: HashSet<char> = HashSet::new();
        assert!(furiganize_segments("", &known_kanji).unwrap().is_empty());
        assert!(furiganize_segments("   ", &known_kanji).unwrap().is_empty());
    }

    #[test]
    fn precomputed_hit_answers_without_any_dictionary_loaded() {
        let _guard = crate::domain::tokenizer::precomputed::STORE_TEST_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        // Arrange: no lindera dictionary and no furigana dictionary are
        // guaranteed here — the only way this call can return Ok with a
        // reading is the precomputed store hit.
        let known_kanji: HashSet<char> = HashSet::new();
        install_precomputed_entry(
            PRECOMPUTE_HIT_KEY,
            PrecomputedEntry {
                furigana_spans: vec![AnnotatedSpan {
                    text: PRECOMPUTE_HIT_KEY.to_string(),
                    reading: Some("テストヨミ".to_string()),
                    reading_spans: vec![],
                }],
                tokens: vec![],
            },
        );

        // Act
        let segments = furiganize_segments(PRECOMPUTE_HIT_KEY, &known_kanji);

        // Assert
        let segments = segments.expect("precompute must answer without dictionaries");
        assert_eq!(segments.len(), 1);
        assert_eq!(segments[0].reading(), Some("テストヨミ"));
        reset_precomputed_store();
    }

    #[test]
    fn precomputed_hit_hides_furigana_for_known_kanji() {
        let _guard = crate::domain::tokenizer::precomputed::STORE_TEST_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        // Arrange
        install_precomputed_entry(
            PRECOMPUTE_HIT_KEY,
            PrecomputedEntry {
                furigana_spans: vec![AnnotatedSpan {
                    text: PRECOMPUTE_HIT_KEY.to_string(),
                    reading: Some("タベモノ".to_string()),
                    reading_spans: vec![],
                }],
                tokens: vec![],
            },
        );
        let mut known_kanji: HashSet<char> = HashSet::new();
        known_kanji.insert('語');

        // Act
        let segments = furiganize_segments(PRECOMPUTE_HIT_KEY, &known_kanji).unwrap();

        // Assert: is_known is resolved at render time from known_kanji,
        // so the same precomputed entry keeps tracking the user's progress.
        assert!(segments[0].is_known());
        reset_precomputed_store();
    }

    #[test]
    fn precomputed_entry_without_spans_does_not_shadow_live_paths() {
        let _guard = crate::domain::tokenizer::precomputed::STORE_TEST_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        // Arrange: entries with empty spans serve token translations only
        // and must fall through to the live furigana paths.
        install_precomputed_entry(
            "食べ物",
            PrecomputedEntry {
                furigana_spans: vec![],
                tokens: vec![],
            },
        );
        crate::corpus::real_dictionaries_or_skip!();
        let known_kanji: HashSet<char> = HashSet::new();

        // Act
        let segments = furiganize_segments("食べ物", &known_kanji).unwrap();

        // Assert
        let kanji_segments: Vec<_> = segments
            .iter()
            .filter(|s| s.text().chars().any(|c| c.is_kanji()))
            .collect();
        assert!(!kanji_segments.is_empty(), "render must not be empty");
        assert!(kanji_segments.iter().all(|s| s.has_reading()));
        assert!(furiganize_text_precomputed("食べ物", &known_kanji).is_none());
        reset_precomputed_store();
    }

    #[test]
    fn furiganize_text_precomputed_renders_ruby_from_store() {
        let _guard = crate::domain::tokenizer::precomputed::STORE_TEST_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        // Arrange
        install_precomputed_entry(
            PRECOMPUTE_HIT_KEY,
            PrecomputedEntry {
                furigana_spans: vec![AnnotatedSpan {
                    text: PRECOMPUTE_HIT_KEY.to_string(),
                    reading: Some("タベモノ".to_string()),
                    reading_spans: vec![],
                }],
                tokens: vec![],
            },
        );
        let known_kanji: HashSet<char> = HashSet::new();

        // Act
        let html = furiganize_text_precomputed(PRECOMPUTE_HIT_KEY, &known_kanji);

        // Assert
        let expected = format!(
            "<ruby class=\"furigana-ruby\">{PRECOMPUTE_HIT_KEY}<rp>(</rp><rt class=\"furigana-rt\">タベモノ</rt><rp>)</rp></ruby>"
        );
        assert_eq!(html.as_deref(), Some(expected.as_str()));
        assert!(furiganize_text_precomputed("missing", &known_kanji).is_none());
        reset_precomputed_store();
    }

    #[test]
    fn should_show_furigana_when_only_partial_kanji_known() {
        crate::corpus::real_dictionaries_or_skip!();
        let mut known_kanji: HashSet<char> = HashSet::new();
        known_kanji.insert('食');

        let segments = furiganize_segments("食べ物", &known_kanji).unwrap();

        let kanji_segments: Vec<_> = segments
            .iter()
            .filter(|s| s.text().chars().any(|c| c.is_kanji()))
            .collect();
        assert!(!kanji_segments.is_empty());
        assert!(kanji_segments.iter().any(|s| s.has_reading()));
        assert!(kanji_segments.iter().any(|s| !s.is_known()));
    }

    #[test]
    fn should_show_furigana_when_no_kanji_known() {
        crate::corpus::real_dictionaries_or_skip!();
        let known_kanji: HashSet<char> = HashSet::new();

        let segments = furiganize_segments("食べ物", &known_kanji).unwrap();

        let kanji_segments: Vec<_> = segments
            .iter()
            .filter(|s| s.text().chars().any(|c| c.is_kanji()))
            .collect();
        assert!(!kanji_segments.is_empty());
        assert!(kanji_segments.iter().all(|s| s.has_reading()));
        assert!(kanji_segments.iter().all(|s| !s.is_known()));
    }

    #[test]
    fn should_hide_furigana_when_all_kanji_known() {
        crate::corpus::real_dictionaries_or_skip!();
        let mut known_kanji: HashSet<char> = HashSet::new();
        known_kanji.insert('食');
        known_kanji.insert('物');

        let segments = furiganize_segments("食べ物", &known_kanji).unwrap();

        let kanji_segments: Vec<_> = segments
            .iter()
            .filter(|s| s.text().chars().any(|c| c.is_kanji()))
            .collect();
        assert!(!kanji_segments.is_empty());
        assert!(kanji_segments.iter().all(|s| s.has_reading()));
        assert!(kanji_segments.iter().all(|s| s.is_known()));
    }

    #[test]
    fn apply_reading_spans_span_beyond_surface_degrades_to_no_reading() {
        // Regression (grammar drawer N3 crash): a JmdictFurigana entry matched
        // by lemma can carry reading spans indexed against the dictionary
        // word, while the SudachiDict token surface is shorter. Indexing
        // chars[start..=end] then panics with "range end index out of range"
        // inside a poll, taking down the wasm executor and the whole page.
        let spans = vec![ReadingSpan {
            start_index: 0,
            end_index: 2, // "触" entry word 触れ合い (4 chars), surface 触 (1 char)
            text: "ふれあ".to_string(),
        }];
        let known_kanji: HashSet<char> = HashSet::new();
        let segments = apply_reading_spans("触", &spans, &known_kanji);

        // The span cannot be laid over the surface: degrade to one segment
        // without a reading instead of panicking — and instead of attaching
        // the partial span text フレア to the whole segment (uwuwu#2259),
        // which taught a wrong reading on screen.
        assert_eq!(segments.len(), 1);
        assert_eq!(segments[0].text(), "触");
        assert_eq!(segments[0].reading(), None);
    }

    #[test]
    fn apply_reading_spans_partial_span_reading_attaches_only_to_kanji_span() {
        // Slice 4 (uwuwu#2259, owner variant A): the katakana norm stays,
        // but a partial-span reading binds only to the kanji span of the
        // entry — ヨ over 読, never over the whole word 読む.
        let spans = vec![ReadingSpan {
            start_index: 0,
            end_index: 0,
            text: "よ".to_string(),
        }];
        let known_kanji: HashSet<char> = HashSet::new();
        let segments = apply_reading_spans("読む", &spans, &known_kanji);

        assert_eq!(segments.len(), 2);
        assert_eq!(
            (segments[0].text(), segments[0].reading()),
            ("読", Some("ヨ"))
        );
        assert_eq!((segments[1].text(), segments[1].reading()), ("む", None));
    }

    #[test]
    fn apply_reading_spans_inflected_surface_keeps_span_on_stem() {
        // Slice 4 (uwuwu#2259): 走ります tokenizes as 走り+ます; the entry
        // span 0:はし binds to 走 only, the okurigana tail carries nothing.
        let spans = vec![ReadingSpan {
            start_index: 0,
            end_index: 0,
            text: "はし".to_string(),
        }];
        let known_kanji: HashSet<char> = HashSet::new();
        let segments = apply_reading_spans("走り", &spans, &known_kanji);

        assert_eq!(segments.len(), 2);
        assert_eq!(
            (segments[0].text(), segments[0].reading()),
            ("走", Some("ハシ"))
        );
        assert_eq!((segments[1].text(), segments[1].reading()), ("り", None));
    }

    #[test]
    fn single_word_preferred_entry_curated_row_wins_and_uncurated_word_keeps_first() {
        fn entry(reading: &str) -> FuriganaEntry {
            FuriganaEntry {
                text: String::new(),
                reading: reading.to_string(),
                reading_spans: vec![],
            }
        }

        let teki_entries = vec![entry("かたき"), entry("てき")];
        assert_eq!(
            single_word_preferred_entry("敵", &teki_entries).map(|e| e.reading.as_str()),
            Some("てき"),
            "uwuwu#1982: 敵 must resolve to the curated てき"
        );

        let ashita_entries = vec![entry("あした"), entry("あす")];
        assert_eq!(
            single_word_preferred_entry("明日", &ashita_entries).map(|e| e.reading.as_str()),
            Some("あした"),
            "single-word path keeps the first entry for uncurated words"
        );
        assert!(single_word_preferred_entry("敵", &[]).is_none());
    }

    /// uwuwu#2423: the single-word resolver serves the reading of the
    /// first shown meaning's entry, not the dictionary's first entry.
    /// 本 lists もと first, but the first shown meaning reads ほん.
    #[test]
    fn single_word_hon_resolves_to_first_meaning_reading() {
        // Arrange
        let dict = FuriganaStore::Owned(
            crate::dictionary::furigana_dict::FuriganaDictionary::from_text(
                "本|もと|0:もと\n本|ほん|0:ほん\n",
            )
            .unwrap(),
        );

        // Act
        let span = annotate_single_word("本", &dict).unwrap();

        // Assert
        assert_eq!(span.reading.as_deref(), Some("ほん"));
    }

    /// uwuwu#2423 fallback: a curated word whose dictionary snapshot no
    /// longer carries the preferred reading keeps the first entry
    /// instead of losing its furigana entirely.
    #[test]
    fn single_word_curated_word_without_preferred_entry_falls_back_to_first_entry() {
        // Arrange
        let dict = FuriganaStore::Owned(
            crate::dictionary::furigana_dict::FuriganaDictionary::from_text("本|もと|0:もと\n")
                .unwrap(),
        );

        // Act
        let span = annotate_single_word("本", &dict).unwrap();

        // Assert
        assert_eq!(span.reading.as_deref(), Some("もと"));
    }

    /// uwuwu#2423 katakana norm: the table stores hiragana readings, but
    /// a dictionary entry carrying the preferred reading in katakana
    /// must still match after the norm.
    #[test]
    fn single_word_curated_word_with_katakana_entry_resolves_to_preferred() {
        // Arrange
        let dict = FuriganaStore::Owned(
            crate::dictionary::furigana_dict::FuriganaDictionary::from_text(
                "本|もと|0:もと\n本|ホン|0:ホン\n",
            )
            .unwrap(),
        );

        // Act
        let span = annotate_single_word("本", &dict).unwrap();

        // Assert
        assert_eq!(span.reading.as_deref(), Some("ホン"));
    }

    /// uwuwu#2423 class pins: every word the slice-0 probe proved (first
    /// shown meaning's entry reading differs from the dictionary's first
    /// entry) resolves to the first meaning's reading on the single-word
    /// path. Case args: word, current first reading in JmdictFurigana,
    /// proven expected reading.
    #[rstest]
    #[case::一時("一時", "ひととき", "いちじ")]
    #[case::他所("他所", "よそ", "たしょ")]
    #[case::仲間("仲間", "ちゅうげん", "なかま")]
    #[case::入用("入用", "いりよう", "にゅうよう")]
    #[case::凡("凡", "おおよそ", "ぼん")]
    #[case::助手("助手", "たすけて", "じょしゅ")]
    #[case::和("和", "なぎ", "わ")]
    #[case::回る("回る", "めぐる", "まわる")]
    #[case::嫉み("嫉み", "ねたみ", "そねみ")]
    #[case::嫉む("嫉む", "ねたむ", "そねむ")]
    #[case::宿酔("宿酔", "ふつかよい", "しゅくすい")]
    #[case::山脈("山脈", "やまなみ", "さんみゃく")]
    #[case::巌("巌", "いわ", "いわお")]
    #[case::序("序", "ついで", "じょ")]
    #[case::廟("廟", "たまや", "びょう")]
    #[case::数("数", "しばしば", "かず")]
    #[case::書("書", "ふみ", "しょ")]
    #[case::本("本", "もと", "ほん")]
    #[case::杼("杼", "とちのき", "ひ")]
    #[case::梳く("梳く", "とく", "すく")]
    #[case::河岸("河岸", "かわぎし", "かし")]
    #[case::猟("猟", "かり", "りょう")]
    #[case::目標("目標", "めじるし", "もくひょう")]
    #[case::真赤("真赤", "まっか", "まあか")]
    #[case::石塊("石塊", "いしころ", "せっかい")]
    #[case::祖("祖", "おや", "そ")]
    #[case::秋("秋", "とき", "あき")]
    #[case::範("範", "のり", "はん")]
    #[case::菌("菌", "きのこ", "きん")]
    #[case::蝌蚪("蝌蚪", "おたまじゃくし", "かと")]
    #[case::詩("詩", "うた", "し")]
    #[case::鉤("鉤", "はり", "かぎ")]
    #[case::長刀("長刀", "なぎなた", "ちょうとう")]
    #[case::門("門", "と", "もん")]
    #[case::風("風", "ふり", "かぜ")]
    #[case::香しい("香しい", "かんばしい", "かぐわしい")]
    fn single_word_proven_class_resolves_to_first_meaning_reading(
        #[case] word: &str,
        #[case] current_first: &str,
        #[case] expected: &str,
    ) {
        // Arrange
        let content =
            format!("{word}|{current_first}|0:{current_first}\n{word}|{expected}|0:{expected}\n");
        let dict = FuriganaStore::Owned(
            crate::dictionary::furigana_dict::FuriganaDictionary::from_text(&content).unwrap(),
        );

        // Act
        let span = annotate_single_word(word, &dict).unwrap();

        // Assert
        assert_eq!(
            span.reading.as_deref(),
            Some(expected),
            "uwuwu#2423 proven class: {word}"
        );
    }

    /// uwuwu#2423 corpus pin: on the live JmdictFurigana the single-word
    /// resolver serves ほん for 本 (the dictionary still lists もと first).
    #[test]
    fn hon_word_single_reading_is_hon_in_live_corpus() {
        // Arrange
        let Some(dict) = real_furigana_store() else {
            return;
        };

        // Act
        let span = annotate_single_word("本", &dict).expect("本 is in JmdictFurigana");

        // Assert
        assert_eq!(span.reading.as_deref(), Some("ほん"), "span: {span:?}");
    }

    /// uwuwu#2423 screen-entry pin: `furiganize_segments` (the path
    /// FuriganaText renders) must serve the first-meaning reading via
    /// its single-word fast path against a dictionary whose first entry
    /// is a different reading. The shared process-wide fixture carries
    /// both pairs (every racing fixture does — see `setup_furigana_dict`
    /// and its siblings); the precondition assert fails loudly if the
    /// global slot holds a dictionary without them. The 数 case also
    /// guards the delegation itself: the tokenizer hint (スウ) matches
    /// neither dictionary entry, so the sentence path cannot
    /// accidentally produce the proven reading カズ.
    #[rstest]
    #[case::本("本", "もと", "ほん", "ホン")]
    #[case::数("数", "しばしば", "かず", "カズ")]
    fn furiganize_segments_serves_first_meaning_reading_for_curated_word(
        #[case] word: &str,
        #[case] dict_first: &str,
        #[case] proven: &str,
        #[case] expected: &str,
    ) {
        // Arrange
        let _guard = crate::domain::tokenizer::precomputed::STORE_TEST_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        reset_precomputed_store();
        crate::corpus::real_dictionaries_or_skip!();
        setup_furigana_dict();
        let dict = get_furigana_dict().expect("shared furigana fixture is installed");
        let entries = dict.lookup_word(word);
        assert_eq!(
            entries.first().map(|e| e.reading.as_str()),
            Some(dict_first),
            "precondition: global dictionary lists {dict_first} first for {word}: {entries:?}"
        );
        assert!(
            entries.iter().any(|e| e.reading == proven),
            "precondition: global dictionary carries {word}|{proven}: {entries:?}"
        );
        let known_kanji: HashSet<char> = HashSet::new();

        // Act
        let segments = furiganize_segments(word, &known_kanji).unwrap();

        // Assert
        let readings: String = segments
            .iter()
            .filter_map(FuriganaSegment::reading)
            .collect();
        assert_eq!(readings, expected, "segments: {segments:?}");
    }

    /// uwuwu#2423 drift guard: every single-word table row's reading
    /// must exist in the live JmdictFurigana for that word. A corpus
    /// snapshot swap that drops a reading fails here loudly by word.
    #[test]
    fn single_word_table_rows_exist_in_live_corpus() {
        // Arrange
        let Some(dict) = real_furigana_store() else {
            return;
        };

        // Act / Assert
        for &(word, reading) in SINGLE_WORD_PREFERRED_READINGS {
            let expected = hiragana_to_katakana(reading);
            let entries = dict.lookup_word(word);
            assert!(
                entries
                    .iter()
                    .any(|entry| hiragana_to_katakana(&entry.reading) == expected),
                "uwuwu#2423 drift: live JmdictFurigana lacks {word}|{reading}"
            );
        }
    }

    #[test]
    fn apply_reading_spans_single_kanji_per_span() {
        let spans = vec![
            ReadingSpan {
                start_index: 0,
                end_index: 0,
                text: "たべ".to_string(),
            },
            ReadingSpan {
                start_index: 2,
                end_index: 2,
                text: "もの".to_string(),
            },
        ];
        let known_kanji: HashSet<char> = HashSet::new();
        let segments = apply_reading_spans("食べ物", &spans, &known_kanji);

        assert_eq!(segments.len(), 3);
        assert_eq!(segments[0].text(), "食");
        assert_eq!(segments[0].reading(), Some("タベ"));
        assert_eq!(segments[1].text(), "べ");
        assert_eq!(segments[1].reading(), None);
        assert_eq!(segments[2].text(), "物");
        assert_eq!(segments[2].reading(), Some("モノ"));
    }

    #[test]
    fn apply_reading_spans_multi_char_span() {
        let spans = vec![ReadingSpan {
            start_index: 0,
            end_index: 1,
            text: "おとな".to_string(),
        }];
        let known_kanji: HashSet<char> = HashSet::new();
        let segments = apply_reading_spans("大人", &spans, &known_kanji);

        assert_eq!(segments.len(), 1);
        assert_eq!(segments[0].text(), "大人");
        assert_eq!(segments[0].reading(), Some("オトナ"));
    }

    #[test]
    fn apply_reading_spans_known_kanji_marks_segment() {
        let spans = vec![
            ReadingSpan {
                start_index: 0,
                end_index: 0,
                text: "たべ".to_string(),
            },
            ReadingSpan {
                start_index: 2,
                end_index: 2,
                text: "もの".to_string(),
            },
        ];
        let mut known_kanji: HashSet<char> = HashSet::new();
        known_kanji.insert('食');
        let segments = apply_reading_spans("食べ物", &spans, &known_kanji);

        assert!(segments[0].is_known());
        assert!(!segments[2].is_known());
    }

    #[test]
    fn apply_reading_spans_tail_after_last_span() {
        let spans = vec![ReadingSpan {
            start_index: 0,
            end_index: 0,
            text: "ほう".to_string(),
        }];
        let known_kanji: HashSet<char> = HashSet::new();
        let segments = apply_reading_spans("方程式", &spans, &known_kanji);

        assert_eq!(segments.len(), 2);
        assert_eq!(segments[0].text(), "方");
        assert_eq!(segments[0].reading(), Some("ホウ"));
        assert_eq!(segments[1].text(), "程式");
        assert_eq!(segments[1].reading(), None);
    }

    #[test]
    fn spans_to_segments_without_reading_spans() {
        let annotated = vec![AnnotatedSpan {
            text: "食べ物".to_string(),
            reading: Some("たべもの".to_string()),
            reading_spans: vec![],
        }];
        let known_kanji: HashSet<char> = HashSet::new();
        let segments = spans_to_segments(annotated, &known_kanji);

        assert_eq!(segments.len(), 1);
        assert_eq!(segments[0].text(), "食べ物");
        assert_eq!(segments[0].reading(), Some("タベモノ"));
    }

    #[test]
    fn spans_to_segments_with_reading_spans() {
        let annotated = vec![AnnotatedSpan {
            text: "食べ物".to_string(),
            reading: Some("たべもの".to_string()),
            reading_spans: vec![
                ReadingSpan {
                    start_index: 0,
                    end_index: 0,
                    text: "たべ".to_string(),
                },
                ReadingSpan {
                    start_index: 2,
                    end_index: 2,
                    text: "もの".to_string(),
                },
            ],
        }];
        let known_kanji: HashSet<char> = HashSet::new();
        let segments = spans_to_segments(annotated, &known_kanji);

        assert_eq!(segments.len(), 3);
        assert_eq!(segments[0].text(), "食");
        assert_eq!(segments[0].reading(), Some("タベ"));
        assert_eq!(segments[1].text(), "べ");
        assert_eq!(segments[2].text(), "物");
        assert_eq!(segments[2].reading(), Some("モノ"));
    }

    /// Embedded furigana dictionary (corpus-free); the tokenizer fixture is
    /// loaded by the `real_dictionaries_or_skip!` guard at test sites.
    /// Embedded furigana dictionary (corpus-free); the tokenizer fixture is
    /// loaded by the `real_dictionaries_or_skip!` guard at test sites.
    fn setup_furigana_dict() {
        if !is_furigana_dict_loaded() {
            let content = "\
食べる|たべる|0:た
食べ物|たべもの|0:たべ;2:もの
大人|おとな|0-1:おとな
指|ゆび|0:ゆび
本|もと|0:もと
本|ほん|0:ほん
数|しばしば|0:しばしば
数|かず|0:かず
";
            let _ = crate::dictionary::furigana_dict::init_furigana_dict(content);
        }
    }

    #[test]
    fn furiganize_segments_uses_annotator_when_dict_loaded() {
        // Historically (PR #918) a parallel precomputed_* test's `食べ物`
        // entry answered above the dict paths and turned CI red. The lock and
        // reset stay as a second line of defence: today's card writers install
        // entries without spans, which cannot shadow the annotator path.
        let _guard = crate::domain::tokenizer::precomputed::STORE_TEST_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        reset_precomputed_store();
        crate::corpus::real_dictionaries_or_skip!();
        setup_furigana_dict();
        let known_kanji: HashSet<char> = HashSet::new();
        let segments = furiganize_segments("食べ物", &known_kanji).unwrap();

        let ta = segments
            .iter()
            .find(|s| s.text() == "食" && s.reading() == Some("タベ"));
        assert!(
            ta.is_some(),
            "expected segment '食' with reading 'タベ', got: {segments:?}"
        );

        let mo = segments
            .iter()
            .find(|s| s.text() == "物" && s.reading() == Some("モノ"));
        assert!(
            mo.is_some(),
            "expected segment '物' with reading 'モノ', got: {segments:?}"
        );
    }

    #[test]
    fn furiganize_segments_annotator_known_kanji() {
        // Same historical interference window as the test above. The lock
        // serialises this test with other store tests and the reset clears
        // their state; production card writers do not take it. Empty-span
        // card entries cannot shadow the annotator path anyway.
        let _guard = crate::domain::tokenizer::precomputed::STORE_TEST_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        reset_precomputed_store();
        crate::corpus::real_dictionaries_or_skip!();
        setup_furigana_dict();
        let mut known_kanji: HashSet<char> = HashSet::new();
        known_kanji.insert('食');
        let segments = furiganize_segments("食べ物", &known_kanji).unwrap();

        let ta = segments.iter().find(|s| s.text() == "食").unwrap();
        assert!(ta.is_known());
        let mo = segments.iter().find(|s| s.text() == "物").unwrap();
        assert!(!mo.is_known());
    }

    /// Grammar examples and lindera fallback are the other reading sources
    /// a screen can consume. Both must stay katakana under the 29.11 norm
    /// (uwuwu#1783), whether the source stored kana in the dictionary or in
    /// the tokenizer's phonological surface.
    #[rstest]
    #[case::grammar_peace("平和", "ヘイワ")]
    #[case::grammar_effort("努力", "ドリョク")]
    #[case::lindera_fallback("提出書類", "テイシュツショルイ")]
    fn grammar_and_fallback_readings_are_katakana(#[case] text: &str, #[case] expected: &str) {
        // Arrange
        crate::corpus::real_dictionaries_or_skip!();
        let known = HashSet::new();

        // Act
        let segments = furiganize_segments(text, &known).unwrap();
        let readings: String = segments
            .iter()
            .filter_map(FuriganaSegment::reading)
            .collect();

        // Assert
        assert_eq!(readings, expected, "katakana norm for {text}");
    }
}
