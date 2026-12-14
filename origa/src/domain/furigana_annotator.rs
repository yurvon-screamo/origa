use crate::dictionary::furigana_dict::{
    FuriganaEntry, FuriganaStore, ReadingSpan, get_furigana_dict,
};
use crate::domain::OrigaError;
use crate::domain::furigana::curated_entry;
use crate::domain::hiragana_to_katakana;
use crate::domain::tokenizer::{TokenInfo, tokenize_text};
use serde::{Deserialize, Serialize};

#[derive(
    Debug,
    Clone,
    PartialEq,
    Eq,
    Serialize,
    Deserialize,
    rkyv::Archive,
    rkyv::Serialize,
    rkyv::Deserialize,
)]
pub struct AnnotatedSpan {
    pub text: String,
    pub reading: Option<String>,
    pub reading_spans: Vec<ReadingSpan>,
}

enum InternalToken {
    Single {
        surface: String,
        lookup_text: String,
        reading_hint: Option<String>,
    },
    Merged {
        text: String,
        reading_hint: Option<String>,
    },
}

pub fn annotate_text(text: &str) -> Result<Vec<AnnotatedSpan>, OrigaError> {
    let dict = get_furigana_dict().ok_or(OrigaError::FuriganaError {
        reason: "Furigana dictionary not loaded".to_string(),
    })?;

    let tokens = tokenize_text(text)?;
    if tokens.is_empty() {
        return Ok(vec![]);
    }

    let internal_tokens = build_internal_tokens(&tokens, dict);

    Ok(internal_tokens
        .into_iter()
        .map(|token| resolve_annotation(token, dict))
        .collect())
}

fn build_internal_tokens(tokens: &[TokenInfo], dict: &FuriganaStore) -> Vec<InternalToken> {
    if tokens.is_empty() {
        return vec![];
    }

    let mut result = Vec::new();
    let mut buffer_start: usize = 0;
    let mut buffer_end: usize = 1;
    let mut possibilities = dict.lookup_prefixed(tokens[0].orthographic_surface_form());

    while buffer_start < tokens.len() {
        let next_exists = buffer_end < tokens.len();

        let current_substring = concat_surfaces(&tokens[buffer_start..buffer_end]);
        let possibilities_remain = possibilities
            .iter()
            .any(|p| p.text.starts_with(current_substring.as_str()));

        if next_exists && possibilities_remain {
            buffer_end += 1;
            continue;
        }

        let longest_end = find_longest_match(tokens, buffer_start, buffer_end, &possibilities);

        if longest_end <= buffer_start + 1 {
            let token = &tokens[buffer_start];
            let hint_raw = token.phonological_surface_form();
            let reading_hint = if hint_raw.is_empty() {
                None
            } else {
                Some(hint_raw.to_string())
            };
            result.push(InternalToken::Single {
                surface: token.orthographic_surface_form().to_string(),
                lookup_text: token.orthographic_base_form().to_string(),
                reading_hint,
            });
            buffer_start += 1;
        } else {
            let text = concat_surfaces(&tokens[buffer_start..longest_end]);
            // Constituent token readings survive the merge (uwuwu#2259):
            // the concatenated surface hint lets the merged branch pick a
            // contextual entry instead of always taking the first one.
            let hint: String = tokens[buffer_start..longest_end]
                .iter()
                .map(|t| t.phonological_surface_form())
                .collect();
            let reading_hint = if hint.is_empty() { None } else { Some(hint) };
            result.push(InternalToken::Merged { text, reading_hint });
            buffer_start = longest_end;
        }

        buffer_end = buffer_start + 1;
        if let Some(t) = tokens.get(buffer_start) {
            possibilities = dict.lookup_prefixed(t.orthographic_surface_form());
        }
    }

    result
}

fn find_longest_match(
    tokens: &[TokenInfo],
    buffer_start: usize,
    buffer_end: usize,
    possibilities: &[FuriganaEntry],
) -> usize {
    let mut longest_end = buffer_end;
    while longest_end > buffer_start {
        let substring = concat_surfaces(&tokens[buffer_start..longest_end]);
        if possibilities.iter().any(|p| p.text == substring) {
            break;
        }
        longest_end -= 1;
    }
    longest_end
}

fn concat_surfaces(tokens: &[TokenInfo]) -> String {
    tokens
        .iter()
        .map(|t| t.orthographic_surface_form())
        .collect()
}

/// Whether a dictionary entry agrees with the token's surface reading
/// `hint` (already katakana-normalized), under any of the uwuwu#2259
/// relations: equal readings, the hint is a stem prefix of the lemma
/// reading, the lemma reading prefixes the hint, or the hint starts
/// with the entry's kanji-span text (godan stem alternation: token
/// 行っ with hint イッ against 行く|いく|0:い).
fn hint_matches(hint: &str, entry: &FuriganaEntry) -> bool {
    if hint.is_empty() {
        return false;
    }
    let reading = hiragana_to_katakana(&entry.reading);
    if reading == hint || reading.starts_with(hint) || hint.starts_with(&reading) {
        return true;
    }
    let kanji_part: String = entry
        .reading_spans
        .iter()
        .map(|s| hiragana_to_katakana(&s.text))
        .collect();
    !kanji_part.is_empty() && hint.starts_with(&kanji_part)
}

/// Picks the entry for one token (uwuwu#2259 choice contract): the
/// curated preferred entry (uwuwu#1982) wins outright; otherwise the
/// first entry whose reading agrees with the token hint. `None` means
/// no entry matched — the caller renders the hint itself, or nothing
/// when there is no hint, never a guessed first entry.
fn choose_entry<'a>(
    key: &str,
    entries: &'a [FuriganaEntry],
    hint: Option<&str>,
) -> Option<&'a FuriganaEntry> {
    if let Some(best) = curated_entry(key, entries) {
        return Some(best);
    }
    let hint = hint.filter(|h| !h.is_empty())?;
    let hint = hiragana_to_katakana(hint);
    entries.iter().find(|entry| hint_matches(&hint, entry))
}

fn span_from_entry(text: String, best: &FuriganaEntry) -> AnnotatedSpan {
    AnnotatedSpan {
        text,
        reading: Some(best.reading.clone()),
        reading_spans: best
            .reading_spans
            .iter()
            .map(|s| ReadingSpan {
                start_index: s.start_index,
                end_index: s.end_index,
                text: s.text.clone(),
            })
            .collect(),
    }
}

fn resolve_annotation(token: InternalToken, dict: &FuriganaStore) -> AnnotatedSpan {
    match token {
        InternalToken::Single {
            surface,
            lookup_text,
            reading_hint,
        } => {
            let entries = dict.lookup_word(&lookup_text);

            match choose_entry(&lookup_text, &entries, reading_hint.as_deref()) {
                Some(best) => span_from_entry(surface, best),
                None => AnnotatedSpan {
                    text: surface,
                    reading: reading_hint,
                    reading_spans: vec![],
                },
            }
        },
        InternalToken::Merged { text, reading_hint } => {
            let entries = dict.lookup_word(&text);
            match choose_entry(&text, &entries, reading_hint.as_deref()) {
                Some(best) => span_from_entry(text, best),
                None => AnnotatedSpan {
                    text,
                    reading: reading_hint,
                    reading_spans: vec![],
                },
            }
        },
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;

    /// Embedded furigana dictionary (corpus-free); the tokenizer fixture
    /// is loaded by the `real_dictionaries_or_skip!` guard at test sites.
    fn setup_furigana_dict() {
        let content = "\
食べる|たべる|0:た
食べ物|たべもの|0:たべ;2:もの
大人|おとな|0-1:おとな
大人|だいじん|0-1:だいじん
指|ゆび|0:ゆび
本|もと|0:もと
本|ほん|0:ほん
数|しばしば|0:しばしば
数|かず|0:かず
";
        let _ = crate::dictionary::furigana_dict::init_furigana_dict(content);
    }

    #[test]
    fn annotate_text_returns_empty_for_empty_input() {
        crate::corpus::real_dictionaries_or_skip!();
        setup_furigana_dict();
        let result = annotate_text("").unwrap();
        assert!(result.is_empty());
    }

    #[test]
    fn annotate_text_produces_spans_for_known_word() {
        crate::corpus::real_dictionaries_or_skip!();
        setup_furigana_dict();
        let result = annotate_text("食べ物").unwrap();
        assert!(!result.is_empty());

        let food = result.iter().find(|s| s.text.contains('食'));
        assert!(food.is_some());
        let span = food.unwrap();
        assert!(span.reading.is_some());
        assert!(!span.reading_spans.is_empty());
    }

    #[test]
    fn annotate_text_fallback_when_no_dict_entry() {
        crate::corpus::real_dictionaries_or_skip!();
        setup_furigana_dict();
        let result = annotate_text("食べます").unwrap();
        assert!(!result.is_empty());

        let tabe = result.iter().find(|s| s.text == "食べ");
        assert!(tabe.is_some());
        assert!(tabe.unwrap().reading.is_some());
    }

    // 明日 has multiple readings: あした (most common), あす (literary),
    // みょうにち (formal). JmdictFurigana.txt lists them in frequency order.
    fn teki_dict() -> FuriganaStore {
        // Corpus order: かたき first, てき second (uwuwu#1982).
        let content = "\
敵|かたき|0:かたき
敵|てき|0:てき
";
        FuriganaStore::Owned(
            crate::dictionary::furigana_dict::FuriganaDictionary::from_text(content).unwrap(),
        )
    }

    /// uwuwu#1982: in a sentence without context pairs the Single path must
    /// resolve 敵 to its curated reading てき, not the first entry かたき.
    #[test]
    fn teki_single_token_uses_teki_despite_first_entry() {
        let dict = teki_dict();
        let token = InternalToken::Single {
            surface: "敵".to_string(),
            lookup_text: "敵".to_string(),
            reading_hint: Some("テキ".to_string()),
        };

        let span = resolve_annotation(token, &dict);

        assert_eq!(span.reading.as_deref(), Some("てき"));
    }

    /// uwuwu#1982 key pin: the curated table is indexed by the `lookup_word`
    /// key (`lookup_text`), not the token surface — a surface that differs
    /// from the lemma must still resolve through the lemma's entry.
    #[test]
    fn teki_single_token_key_is_lookup_text_not_surface() {
        let dict = teki_dict();
        let token = InternalToken::Single {
            surface: "敵に".to_string(),
            lookup_text: "敵".to_string(),
            reading_hint: Some("テキ".to_string()),
        };

        let span = resolve_annotation(token, &dict);

        assert_eq!(span.text, "敵に");
        assert_eq!(span.reading.as_deref(), Some("てき"));
    }

    /// uwuwu#1982: the Merged branch applies the same curated choice.
    #[test]
    fn teki_merged_token_uses_teki() {
        let dict = teki_dict();

        let span = resolve_annotation(
            InternalToken::Merged {
                text: "敵".to_string(),
                reading_hint: None,
            },
            &dict,
        );

        assert_eq!(span.reading.as_deref(), Some("てき"));
    }

    // The sentence annotator follows the tokenizer hint (uwuwu#2259):
    // Sudachi chose the lemma in context, so its surface reading アス
    // outranks dictionary frequency here. The single-word path keeps the
    // first entry (あした) — frequency is right where there is no context.
    #[test]
    fn annotate_text_picks_contextual_reading_for_multi_reading_word() {
        // Build a local dictionary to avoid depending on test execution
        // order — the global OnceLock may already be populated by other
        // test modules with inline data that doesn't include 明日.
        let content = "\
明日|あした|0-1:あした
明日|あす|0-1:あす
";
        let dict = FuriganaStore::Owned(
            crate::dictionary::furigana_dict::FuriganaDictionary::from_text(content).unwrap(),
        );

        // Resolve the annotation for the 明日 token as a Single-type
        // InternalToken — this is the path that previously called
        // sort_by_reading_hint and could pick the wrong reading.
        let token = InternalToken::Single {
            surface: "明日".to_string(),
            lookup_text: "明日".to_string(),
            reading_hint: Some("アス".to_string()),
        };
        let span = resolve_annotation(token, &dict);

        let reading = span.reading.as_ref().expect("明日 should have a reading");
        // The reading_hint アス matches the あす entry exactly (uwuwu#2259
        // step 2a), so the contextual reading wins over frequency order.
        // The annotator keeps the source reading; segment construction
        // normalizes it to katakana for consumers (uwuwu#1783).
        assert_eq!(
            reading, "あす",
            "明日 in context should use the hint-matched reading あす, got {}",
            reading
        );
    }

    fn fixture_dict(content: &str) -> FuriganaStore {
        FuriganaStore::Owned(
            crate::dictionary::furigana_dict::FuriganaDictionary::from_text(content).unwrap(),
        )
    }

    fn annotate_with_local_dict(text: &str, dict: &FuriganaStore) -> Vec<AnnotatedSpan> {
        let tokens = tokenize_text(text).unwrap();
        build_internal_tokens(&tokens, dict)
            .into_iter()
            .map(|t| resolve_annotation(t, dict))
            .collect()
    }

    #[rstest]
    #[case::watashi_mo("私も行った。", "いく")]
    #[case::watashi_ga("私が行った。", "いく")]
    #[case::sagyou_wo("作業を行った。", "おこなう")]
    #[case::shigoto_wo("仕事を行った。", "おこなう")]
    fn itta_span_reading_follows_contextual_lemma(#[case] text: &str, #[case] expected: &str) {
        crate::corpus::real_dictionaries_or_skip!();
        let dict = fixture_dict("行く|いく|0:い\n行う|おこなう|0:おこな\n");

        let spans = annotate_with_local_dict(text, &dict);
        let itta = spans
            .iter()
            .find(|s| s.text == "行っ")
            .unwrap_or_else(|| panic!("span 行っ missing in {text}: {spans:?}"));
        assert_eq!(itta.reading.as_deref(), Some(expected), "text: {text}");

        // Segment level (acceptance pin): the reading rendered over 行 is
        // the lemma's kanji-part reading in katakana, never the other lemma.
        let segments =
            crate::domain::furigana::spans_to_segments(spans, &std::collections::HashSet::new());
        let kanji_segment = segments
            .iter()
            .find(|s| s.text() == "行")
            .unwrap_or_else(|| panic!("segment 行 missing in {text}: {segments:?}"));
        let expected_segment_reading = if expected == "いく" {
            "イ"
        } else {
            "オコナ"
        };
        assert_eq!(
            kanji_segment.reading(),
            Some(expected_segment_reading),
            "text: {text}"
        );
        if expected == "いく" {
            assert!(
                segments
                    .iter()
                    .all(|s| !s.reading().unwrap_or_default().contains("オコナ")),
                "no オコナ segment may survive in {text}: {segments:?}"
            );
        }
    }

    fn single(surface: &str, lookup: &str, hint: Option<&str>) -> InternalToken {
        InternalToken::Single {
            surface: surface.to_string(),
            lookup_text: lookup.to_string(),
            reading_hint: hint.map(str::to_string),
        }
    }

    #[test]
    fn resolve_single_matches_godan_stem_alternation_by_kanji_part() {
        // Token 行っ (hint イッ) against lemma 行く: no exact/prefix match
        // on the whole reading, but the hint starts with the kanji-part
        // イ of the first entry's span (uwuwu#2259 step 2d).
        let dict = fixture_dict("行く|いく|0:い\n行く|ゆく|0:ゆ\n");
        let span = resolve_annotation(single("行っ", "行く", Some("イッ")), &dict);

        assert_eq!(span.reading.as_deref(), Some("いく"));
        assert_eq!(span.reading_spans.len(), 1);
        assert_eq!(span.reading_spans[0].text, "い");
    }

    #[test]
    fn resolve_single_matches_inflected_stem_by_lemma_prefix() {
        // Token 食べ (hint タベ) against lemma 食べる|たべる|0:た: the lemma
        // reading starts with the hint (uwuwu#2259 step 2b), so the entry
        // wins and its span binds タ to 食 only.
        let dict = fixture_dict("食べる|たべる|0:た\n");
        let span = resolve_annotation(single("食べ", "食べる", Some("タベ")), &dict);

        assert_eq!(span.reading.as_deref(), Some("たべる"));
        assert_eq!(span.reading_spans.len(), 1);
        assert_eq!(span.reading_spans[0].text, "た");
        assert_eq!(
            (
                span.reading_spans[0].start_index,
                span.reading_spans[0].end_index
            ),
            (0, 0)
        );
    }

    #[test]
    fn resolve_single_without_match_renders_hint_over_whole_token() {
        // No entry agrees with the hint: the hint itself renders over the
        // whole token surface, with no partial span slicing (uwuwu#2259
        // step 3). A guessed first entry would teach わし here.
        let dict = fixture_dict("私|わし|0:わし\n");
        let span = resolve_annotation(single("私", "私", Some("ワタクシ")), &dict);

        assert_eq!(span.reading.as_deref(), Some("ワタクシ"));
        assert!(span.reading_spans.is_empty());
    }

    #[test]
    fn resolve_single_without_match_or_hint_carries_no_reading() {
        // Empty hint and no match: no reading at all, never the first
        // dictionary entry (uwuwu#2259 step 3).
        let dict = fixture_dict("私|わし|0:わし\n");
        let span = resolve_annotation(single("私", "私", None), &dict);

        assert_eq!(span.reading, None);
        assert!(span.reading_spans.is_empty());
    }

    #[test]
    fn resolve_curated_entry_beats_hint_match() {
        // Priority (uwuwu#1982 slot, uwuwu#2259 step 1): the curated
        // preferred reading wins even when the hint matches another entry.
        let dict = fixture_dict("敵|かたき|0:かたき\n敵|てき|0:てき\n");
        let span = resolve_annotation(single("敵", "敵", Some("カタキ")), &dict);

        assert_eq!(span.reading.as_deref(), Some("てき"));
    }

    #[test]
    fn resolve_single_word_table_does_not_override_sentence_hint() {
        // Surface separation (uwuwu#2423): the single-word preferred
        // ほん for 本 must not leak into the sentence path — a token
        // whose context hint reads もと keeps もと here, while the
        // single-word resolver serves ほん (pinned in furigana.rs).
        let dict = fixture_dict("本|もと|0:もと\n本|ほん|0:ほん\n");
        let span = resolve_annotation(single("本", "本", Some("モト")), &dict);

        assert_eq!(span.reading.as_deref(), Some("もと"));
    }

    #[test]
    fn resolve_2450_single_word_table_does_not_override_sentence_hint() {
        // Surface separation (uwuwu#2450): the proven-class row ちゅう for
        // 中 must not leak into the sentence path — a token whose context
        // hint reads なか keeps なか here, while the single-word resolver
        // serves ちゅう (pinned in furigana.rs).
        let dict = fixture_dict("中|なか|0:なか\n中|ちゅう|0:ちゅう\n");
        let span = resolve_annotation(single("中", "中", Some("ナカ")), &dict);

        assert_eq!(span.reading.as_deref(), Some("なか"));
    }

    #[test]
    fn resolve_merged_without_match_renders_concatenated_hint_over_group() {
        // 今日は merged against the greeting entry こんにちは: constituent
        // hints キョウ+ハ do not match it, so the concatenated hint renders
        // over the whole group (owner decision 12.12.2026).
        let dict = fixture_dict("今日は|こんにちは|0:こん;1:にち\n");
        let span = resolve_annotation(
            InternalToken::Merged {
                text: "今日は".to_string(),
                reading_hint: Some("キョウハ".to_string()),
            },
            &dict,
        );

        assert_eq!(span.reading.as_deref(), Some("キョウハ"));
        assert!(span.reading_spans.is_empty());
    }

    #[test]
    fn resolve_merged_matching_hint_keeps_entry_spans() {
        // A genuine greeting context: concatenated hints match the entry
        // exactly, so the entry and its per-kanji spans render as before.
        let dict = fixture_dict("今日は|こんにちは|0:こん;1:にち\n");
        let span = resolve_annotation(
            InternalToken::Merged {
                text: "今日は".to_string(),
                reading_hint: Some("コンニチハ".to_string()),
            },
            &dict,
        );

        assert_eq!(span.reading.as_deref(), Some("こんにちは"));
        assert_eq!(span.reading_spans.len(), 2);
        assert_eq!(span.reading_spans[0].text, "こん");
        assert_eq!(span.reading_spans[1].text, "にち");
    }

    /// Live-corpus dictionary (Low-1 of the result review, uwuwu#2259):
    /// the fixture pins above prove the mechanism deterministically; the
    /// two tests below pin the same behavior on the real
    /// JmdictFurigana entries the plan's slice-0 probes measured.
    fn live_dict() -> FuriganaStore {
        let path = crate::corpus::cdn_dir().join("dictionaries/JmdictFurigana.txt");
        let content = std::fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("reading live furigana corpus {}: {e}", path.display()));
        FuriganaStore::Owned(
            crate::dictionary::furigana_dict::FuriganaDictionary::from_text(&content).unwrap(),
        )
    }

    fn annotate_with_dict(text: &str, dict: &FuriganaStore) -> Vec<AnnotatedSpan> {
        let tokens = tokenize_text(text).unwrap();
        build_internal_tokens(&tokens, dict)
            .into_iter()
            .map(|token| resolve_annotation(token, dict))
            .collect()
    }

    #[test]
    fn annotate_live_corpus_inflected_verb_matches_lemma_entry() {
        // Arrange: real corpus + real tokenizer (guard skips loudly when
        // the local corpus seed is absent, per the corpus contract).
        crate::corpus::real_dictionaries_or_skip!();
        let dict = live_dict();

        // Act
        let spans = annotate_with_dict("食べます", &dict);

        // Assert: token 食べ (hint タベ) resolves to the live entry
        // 食べる|たべる|0:た — reading bound to 食 only.
        let tabe = spans
            .iter()
            .find(|s| s.text == "食べ")
            .expect("食べる stem span");
        assert_eq!(tabe.reading.as_deref(), Some("たべる"));
        assert_eq!(tabe.reading_spans.len(), 1);
        assert_eq!(
            (
                tabe.reading_spans[0].start_index,
                tabe.reading_spans[0].end_index,
                tabe.reading_spans[0].text.as_str(),
            ),
            (0, 0, "た")
        );
    }

    #[test]
    fn annotate_live_corpus_godan_stem_matches_first_entry() {
        // Arrange
        crate::corpus::real_dictionaries_or_skip!();
        let dict = live_dict();

        // Act
        let spans = annotate_with_dict("行きます", &dict);

        // Assert: token 行き (base 行く, hint イキ) resolves to the live
        // first entry 行く|いく|0:い — reading bound to 行 only.
        let iki = spans
            .iter()
            .find(|s| s.text == "行き")
            .expect("行く stem span");
        assert_eq!(iki.reading.as_deref(), Some("いく"));
        assert_eq!(iki.reading_spans.len(), 1);
        assert_eq!(
            (
                iki.reading_spans[0].start_index,
                iki.reading_spans[0].end_index,
                iki.reading_spans[0].text.as_str(),
            ),
            (0, 0, "い")
        );
    }

    #[test]
    fn annotate_live_corpus_today_group_uses_token_readings_not_greeting_entry() {
        // Arrange: real corpus + real tokenizer; the slice-0 symptom row.
        crate::corpus::real_dictionaries_or_skip!();
        let dict = live_dict();

        // Act
        let spans = annotate_with_dict("今日は月曜日じゃありません。", &dict);

        // Assert: the merged group 今日は follows the constituent token
        // readings (キョウ+ハ) rendered over the group — never the greeting
        // entry こんにちは (uwuwu#2259, owner decision 12.12.2026).
        let today = spans
            .iter()
            .find(|s| s.text == "今日は")
            .expect("今日は merged span");
        assert_eq!(today.reading.as_deref(), Some("キョウハ"));
        assert!(today.reading_spans.is_empty());
    }

    #[test]
    fn annotate_live_corpus_tomorrow_in_sentence_uses_contextual_entry() {
        // Arrange
        crate::corpus::real_dictionaries_or_skip!();
        let dict = live_dict();

        // Act
        let spans = annotate_with_dict("明日行きます。", &dict);

        // Assert: in a sentence the tokenizer hint アス picks the あす
        // entry over the frequency-first あした (uwuwu#2259 step 2a); the
        // single-word path keeps あした (pinned at the single-word resolver).
        let ashita = spans.iter().find(|s| s.text == "明日").expect("明日 span");
        assert_eq!(ashita.reading.as_deref(), Some("あす"));
    }

    #[test]
    fn annotate_live_corpus_watashi_in_sentence_uses_contextual_entry() {
        // Arrange
        crate::corpus::real_dictionaries_or_skip!();
        let dict = live_dict();

        // Act
        let spans = annotate_with_dict("私は会社員です。", &dict);

        // Assert: token 私 carries hint ワタクシ, which matches the
        // わたくし entry exactly (step 2a) — so the sentence annotator
        // renders わたくし, the token source the grammar front/answer
        // pair now shares, instead of the dictionary-first わたし on one
        // side and ワタクシ on the other (segment construction normalizes
        // the script to katakana for the screen).
        let watashi = spans.iter().find(|s| s.text == "私").expect("私 span");
        assert_eq!(watashi.reading.as_deref(), Some("わたくし"));
    }

    #[test]
    fn resolve_merged_without_hint_carries_no_reading() {
        // No constituent token readings and no curated entry: the merged
        // group carries no reading at all, never the guessed first entry
        // (uwuwu#2259 step 3, merged branch).
        let dict = fixture_dict("今日は|こんにちは|0:こん;1:にち\n");
        let span = resolve_annotation(
            InternalToken::Merged {
                text: "今日は".to_string(),
                reading_hint: None,
            },
            &dict,
        );

        assert_eq!(span.reading, None);
        assert!(span.reading_spans.is_empty());
    }
}
