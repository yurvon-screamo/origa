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

/// Segments for the kanji word-reading mode (uwuwu #3447, US-3): the
/// studied kanji never carries furigana — even when it is known — while
/// every other kanji follows the usual known-kanji rule. A segment that
/// bundles the target with other kanji (a dictionary entry without
/// per-kanji spans) loses its reading as a whole, target included.
pub fn furiganize_segments_kanji_reading(
    text: &str,
    known_kanji: &HashSet<char>,
    target: char,
) -> Result<Vec<FuriganaSegment>, OrigaError> {
    let mut known = known_kanji.clone();
    known.insert(target);
    // Prefer the single-word dictionary path: its per-kanji reading spans
    // keep the target in its own segment, so stripping it leaves the
    // other kanji's furigana intact. The generic path can bundle the
    // whole word into one segment; stripping that segment is the
    // documented fallback.
    let segments = match get_furigana_dict().and_then(|dict| annotate_single_word(text, dict)) {
        Some(span) => spans_to_segments(vec![span], &known),
        None => furiganize_segments(text, &known)?,
    };
    Ok(segments
        .into_iter()
        .map(|segment| {
            if segment.text().contains(target) {
                FuriganaSegment::new(segment.text().to_string(), None, true)
            } else {
                segment
            }
        })
        .collect())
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
    ("お菜", "おさい"),
    ("一味", "ひとあじ"),
    ("一文字", "ひともじ"),
    ("一時", "いちじ"),
    ("一目", "いちもく"),
    ("七分", "しちぶ"),
    ("三十日", "みそか"),
    ("三省", "さんしょう"),
    ("三重", "みえ"),
    ("上る", "のぼる"),
    ("上蓋", "うわぶた"),
    ("下端", "したば"),
    ("下野", "しもつけ"),
    ("不粋", "ぶすい"),
    ("中", "ちゅう"),
    ("中道", "なかみち"),
    ("丸", "がん"),
    ("乾物", "かんぶつ"),
    ("乾草", "かんそう"),
    ("二言", "ふたこと"),
    ("他所", "たしょ"),
    ("仙人掌", "せんにんしょう"),
    ("代", "だい"),
    ("仮名", "かな"),
    ("仲間", "なかま"),
    ("件", "くだり"),
    ("会", "かい"),
    ("伝手", "てんじゅ"),
    ("位", "い"),
    ("住家", "じゅうか"),
    ("何の", "なんの"),
    ("何奴", "なにやつ"),
    ("何時から", "なんじから"),
    ("作り", "づくり"),
    ("僕", "ぼく"),
    ("児", "じ"),
    ("入用", "にゅうよう"),
    ("八分", "はちぶ"),
    ("公事", "くじ"),
    ("共", "とも"),
    ("内面", "うちづら"),
    ("凡", "ぼん"),
    ("凡そ", "およそ"),
    ("凸", "とつ"),
    ("初め", "ぞめ"),
    ("刺", "とげ"),
    ("刺傷", "ししょう"),
    ("前科者", "ぜんかもの"),
    ("助手", "じょしゅ"),
    ("勲", "くん"),
    ("千万", "ちよろず"),
    ("半生", "はんせい"),
    ("半間", "はんげん"),
    ("単", "たん"),
    ("博士", "はくし"),
    ("博奕", "ばくえき"),
    ("卜", "ぼく"),
    ("卮", "し"),
    ("台", "うてな"),
    ("司", "し"),
    ("吃驚", "きっきょう"),
    ("吐く", "はく"),
    ("和", "わ"),
    ("喫驚", "きっきょう"),
    ("嘔吐", "おうと"),
    ("嚇す", "かくす"),
    ("四月", "よつき"),
    ("回る", "まわる"),
    ("国民", "くにたみ"),
    ("圧す", "あっす"),
    ("地", "じ"),
    ("塁", "るい"),
    ("塒", "ねぐら"),
    ("境界", "けいかい"),
    ("壕", "ごう"),
    ("声", "しょう"),
    ("夕", "ゆう"),
    ("夕涼", "ゆうすず"),
    ("夕陽", "せきよう"),
    ("大事", "おおごと"),
    ("大刀", "だいとう"),
    ("大形", "おおがた"),
    ("大根", "おおね"),
    ("大業", "たいぎょう"),
    ("大聖", "だいしょう"),
    ("大酒", "たいしゅ"),
    ("天津", "てんしん"),
    ("夷", "い"),
    ("女子", "めこ"),
    ("妃", "ひ"),
    ("婚", "こん"),
    ("婦", "ふ"),
    ("媒鳥", "ばいちょう"),
    ("嫉み", "そねみ"),
    ("嫉む", "そねむ"),
    ("字", "じ"),
    ("孤", "こ"),
    ("孫", "そん"),
    ("守り", "まもり"),
    ("宗", "しゅう"),
    ("実に", "げに"),
    ("家人", "けにん"),
    ("家捜し", "やさがし"),
    ("宿す", "しゅくす"),
    ("宿酔", "しゅくすい"),
    ("寄居虫", "ごうな"),
    ("寺", "じ"),
    ("寿", "じゅ"),
    ("小波", "こなみ"),
    ("小雪", "しょうせつ"),
    ("居処", "いど"),
    ("山脈", "さんみゃく"),
    ("岬", "みさき"),
    ("巌", "いわお"),
    ("巖", "いわお"),
    ("工", "こう"),
    ("巵", "し"),
    ("巻", "かん"),
    ("幡", "ばん"),
    ("干物", "ひもの"),
    ("干鱈", "ひだら"),
    ("平", "へい"),
    ("年明け", "ねんあけ"),
    ("幹", "から"),
    ("幼児", "ようじ"),
    ("序", "じょ"),
    ("度", "ど"),
    ("廟", "びょう"),
    ("弛み", "たゆみ"),
    ("弛める", "たるめる"),
    ("弩", "ど"),
    ("強請る", "ゆする"),
    ("形体", "なりかたち"),
    ("形相", "けいそう"),
    ("彼", "かれ"),
    ("後", "ご"),
    ("得", "う"),
    ("得る", "える"),
    ("御坊", "ごぼう"),
    ("御父様", "おもうさま"),
    ("御酒", "ごしゅ"),
    ("心", "しん"),
    ("心中", "しんちゅう"),
    ("忌", "き"),
    ("忍", "にん"),
    ("応え", "いらえ"),
    ("悪性", "あくせい"),
    ("惨酷", "さんこく"),
    ("我家", "わいえ"),
    ("手強い", "てづよい"),
    ("手拭", "てふき"),
    ("手書", "しゅしょ"),
    ("打ち壊す", "うちこわす"),
    ("拘わる", "かかわる"),
    ("捕縄", "ほじょう"),
    ("掛かり", "がかり"),
    ("掛け", "がけ"),
    ("揺籃", "ようらん"),
    ("摂政", "せっせい"),
    ("撚る", "よる"),
    ("数", "かず"),
    ("文", "ぶん"),
    ("斑馬", "はんば"),
    ("斧", "よき"),
    ("新馬", "しんば"),
    ("旌", "せい"),
    ("日", "にち"),
    ("日傭", "ひよう"),
    ("時", "じ"),
    ("書", "しょ"),
    ("月日", "がっぴ"),
    ("期", "ご"),
    ("木目", "もくめ"),
    ("未", "み"),
    ("本", "ほん"),
    ("本屋", "ほんや"),
    ("札", "さね"),
    ("杓", "しゃく"),
    ("杜鵑", "とけん"),
    ("条", "じょう"),
    ("杼", "ひ"),
    ("果", "か"),
    ("架", "か"),
    ("柵", "しがらみ"),
    ("桜桃", "おうとう"),
    ("梃", "てこ"),
    ("梯", "はし"),
    ("梳く", "すく"),
    ("椛", "もみじ"),
    ("業", "ぎょう"),
    ("極", "きょく"),
    ("極める", "きわめる"),
    ("構", "かじ"),
    ("様", "さま"),
    ("横風", "よこかぜ"),
    ("橋", "きょう"),
    ("次官", "すけ"),
    ("正しく", "ただしく"),
    ("正座", "せいざ"),
    ("正業", "しょうごう"),
    ("此", "こん"),
    ("武士", "もののふ"),
    ("段", "だん"),
    ("段段", "だんだん"),
    ("毀れる", "こぼれる"),
    ("気", "げ"),
    ("気味", "ぎみ"),
    ("水色", "すいしょく"),
    ("汀", "みぎわ"),
    ("汚れ", "よごれ"),
    ("河岸", "かし"),
    ("浬", "かいり"),
    ("海鰻", "うみうなぎ"),
    ("済す", "なす"),
    ("溢れる", "あふれる"),
    ("漁り", "すなどり"),
    ("漆", "うるし"),
    ("火口", "ひぐち"),
    ("灯火", "ともしび"),
    ("炬", "きょ"),
    ("点々", "てんてん"),
    ("点火", "とぼし"),
    ("点点", "てんてん"),
    ("焚く", "たく"),
    ("無粋", "ぶすい"),
    ("然", "さ"),
    ("熱", "ねち"),
    ("爾", "おれ"),
    ("片言", "へんげん"),
    ("牙", "げ"),
    ("物", "ぶつ"),
    ("物心", "ぶっしん"),
    ("猟", "りょう"),
    ("環", "かん"),
    ("生姜", "しょうきょう"),
    ("甦生", "そせい"),
    ("界", "かい"),
    ("畔", "ほとり"),
    ("留まる", "とどまる"),
    ("留める", "とどめる"),
    ("畝", "ほ"),
    ("畳", "たたみ"),
    ("疲れ", "づかれ"),
    ("痕", "こん"),
    ("白子", "しらす"),
    ("皎々", "きょうきょう"),
    ("皴", "しゅん"),
    ("目標", "もくひょう"),
    ("真直ぐ", "ますぐ"),
    ("真赤", "まあか"),
    ("真面目", "まじめ"),
    ("眩い", "まばゆい"),
    ("眼", "まなこ"),
    ("矩", "く"),
    ("短", "みじか"),
    ("石塊", "せっかい"),
    ("破る", "やぶる"),
    ("礫", "つぶて"),
    ("社", "しゃ"),
    ("祖", "そ"),
    ("神曲", "しんきょく"),
    ("禍", "まが"),
    ("秋", "あき"),
    ("種", "くさ"),
    ("空ける", "うつける"),
    ("空地", "くうち"),
    ("突き", "つつき"),
    ("窟", "やぐら"),
    ("立方", "りっぽう"),
    ("範", "はん"),
    ("簇生", "ぞくせい"),
    ("籬", "まがき"),
    ("米", "こめ"),
    ("粗", "そ"),
    ("粟", "ぞく"),
    ("粧う", "よそう"),
    ("精霊", "しょうりょう"),
    ("糞蝿", "ふんばえ"),
    ("糞蠅", "ふんばえ"),
    ("素面", "しらふ"),
    ("細目", "ほそめ"),
    ("絃", "げん"),
    ("緩い", "ゆるい"),
    ("美い", "うっつい"),
    ("群", "むら"),
    ("翠色", "すいしょく"),
    ("老舗", "ろうほ"),
    ("聖人", "しょうにん"),
    ("肉薄", "にくうす"),
    ("胆", "い"),
    ("能う", "あたう"),
    ("脊", "せ"),
    ("自然", "じねん"),
    ("舳", "じく"),
    ("舷", "げん"),
    ("艶", "えん"),
    ("艶やか", "つややか"),
    ("艷やか", "つややか"),
    ("艾", "もぐさ"),
    ("芒", "のぎ"),
    ("英斤", "えいきん"),
    ("荷重", "におも"),
    ("菌", "きん"),
    ("菖蒲", "あやめ"),
    ("菜", "さい"),
    ("華", "か"),
    ("蒸す", "むす"),
    ("薑", "はじかみ"),
    ("蜻蛉", "とんぼ"),
    ("蝌蚪", "かと"),
    ("蝗", "ばった"),
    ("蝦", "えび"),
    ("蟆", "ひき"),
    ("行", "こう"),
    ("行者", "あんじゃ"),
    ("表す", "ひょうす"),
    ("被せる", "かぶせる"),
    ("裏", "うら"),
    ("見物", "みもの"),
    ("親", "しん"),
    ("親族", "うから"),
    ("角力", "かくりょく"),
    ("訪う", "おとなう"),
    ("詞", "し"),
    ("詩", "し"),
    ("認印", "にんいん"),
    ("諡", "し"),
    ("諸", "もろ"),
    ("豕", "い"),
    ("豚", "とん"),
    ("貢", "こう"),
    ("貴方", "あなた"),
    ("質", "しち"),
    ("赤金", "あかきん"),
    ("足下", "そっか"),
    ("路", "じ"),
    ("躯", "むくろ"),
    ("軒", "けん"),
    ("辺", "へ"),
    ("追従", "ついしょう"),
    ("逆", "さか"),
    ("過ぎる", "よぎる"),
    ("道楽", "みちがく"),
    ("邪", "じゃ"),
    ("邸", "てい"),
    ("部", "べ"),
    ("都", "と"),
    ("野", "や"),
    ("野兎", "やと"),
    ("野鼠", "やそ"),
    ("金", "きん"),
    ("金玉", "きんぎょく"),
    ("鈎", "かぎ"),
    ("鉤", "かぎ"),
    ("銀杏", "ぎんなん"),
    ("銭", "ぜに"),
    ("錐", "すい"),
    ("錘", "いわ"),
    ("長刀", "ちょうとう"),
    ("門", "もん"),
    ("間", "かん"),
    ("間数", "けんすう"),
    ("閾", "いき"),
    ("降る", "ふる"),
    ("除ける", "よける"),
    ("陰", "かげ"),
    ("障礙", "しょうげ"),
    ("集る", "たかる"),
    ("雑", "ぞう"),
    ("霊祭", "れいさい"),
    ("露", "つゆ"),
    ("顔", "かんばせ"),
    ("願", "がん"),
    ("風", "かぜ"),
    ("飛行", "ひぎょう"),
    ("飲水", "いんすい"),
    ("飴", "たがね"),
    ("香しい", "かぐわしい"),
    ("骨", "ほね"),
    ("高", "こう"),
    ("高潮", "たかしお"),
    ("鰥", "やもめ"),
    ("鰥夫", "やもめ"),
    ("麩", "ふ"),
    ("黒人", "こくじん"),
    ("黒炭", "くろずみ"),
    ("０", "ぜろ"),
    ("１分", "いっぷん"),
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

    /// uwuwu #3447 (US-3): in the kanji word-reading mode the target kanji
    /// never carries furigana, even when it is a known kanji; other
    /// not-known kanji of the word keep theirs.
    #[test]
    fn kanji_reading_segments_hide_only_the_target_kanji() {
        crate::corpus::real_dictionaries_or_skip!();
        setup_furigana_dict();
        let loaded = crate::dictionary::furigana_dict::get_furigana_dict()
            .is_some_and(|dict| !dict.lookup_word("相手").is_empty());
        if !loaded {
            return;
        }
        let known: HashSet<char> = HashSet::from(['相']);

        let segments = furiganize_segments_kanji_reading("相手", &known, '相').unwrap();

        let target: Vec<&FuriganaSegment> = segments.iter().filter(|s| s.text() == "相").collect();
        assert_eq!(
            target.len(),
            1,
            "the target is its own segment: {segments:?}"
        );
        assert_eq!(
            target[0].reading(),
            None,
            "no furigana over the studied kanji"
        );
        let other = segments
            .iter()
            .find(|s| s.text().contains('手'))
            .expect("the second kanji segment exists");
        assert!(
            other.has_reading(),
            "the unstudied kanji keeps its furigana"
        );
        assert!(!other.is_known());
    }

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

    /// uwuwu#2450 proven class: every word the slice-1 attribution
    /// proved (first shown meaning's entry reading differs from the
    /// dictionary's first entry) resolves to the first meaning's reading
    /// on the single-word path. Case args: word, current first reading
    /// in JmdictFurigana, proven expected reading. Owner decision
    /// 2026-12-14 pinning all 352 (gate G2 threshold lifted by owner).
    #[rstest]
    #[case::お菜("お菜", "おかず", "おさい")]
    #[case::一味("一味", "いちみ", "ひとあじ")]
    #[case::一文字("一文字", "いちもんじ", "ひともじ")]
    #[case::一目("一目", "ひとめ", "いちもく")]
    #[case::七分("七分", "しちぶん", "しちぶ")]
    #[case::三十日("三十日", "さんじゅうにち", "みそか")]
    #[case::三省("三省", "さんせい", "さんしょう")]
    #[case::三重("三重", "さんじゅう", "みえ")]
    #[case::上る("上る", "あがる", "のぼる")]
    #[case::上蓋("上蓋", "あげぶた", "うわぶた")]
    #[case::下端("下端", "かたん", "したば")]
    #[case::下野("下野", "げや", "しもつけ")]
    #[case::不粋("不粋", "ぶいき", "ぶすい")]
    #[case::中("中", "なか", "ちゅう")]
    #[case::中道("中道", "ちゅうどう", "なかみち")]
    #[case::丸("丸", "まる", "がん")]
    #[case::乾物("乾物", "ほしもの", "かんぶつ")]
    #[case::乾草("乾草", "ほしくさ", "かんそう")]
    #[case::二言("二言", "にごん", "ふたこと")]
    #[case::仙人掌("仙人掌", "サボテン", "せんにんしょう")]
    #[case::代("代", "しろ", "だい")]
    #[case::仮名("仮名", "かめい", "かな")]
    #[case::件("件", "くだん", "くだり")]
    #[case::会("会", "え", "かい")]
    #[case::伝手("伝手", "つて", "てんじゅ")]
    #[case::位("位", "くらい", "い")]
    #[case::住家("住家", "すみか", "じゅうか")]
    #[case::何の("何の", "どの", "なんの")]
    #[case::何奴("何奴", "どいつ", "なにやつ")]
    #[case::何時から("何時から", "いつから", "なんじから")]
    #[case::作り("作り", "つくり", "づくり")]
    #[case::僕("僕", "しもべ", "ぼく")]
    #[case::児("児", "こ", "じ")]
    #[case::八分("八分", "はっぷん", "はちぶ")]
    #[case::公事("公事", "こうじ", "くじ")]
    #[case::共("共", "ども", "とも")]
    #[case::内面("内面", "ないめん", "うちづら")]
    #[case::凡そ("凡そ", "おおよそ", "およそ")]
    #[case::凸("凸", "でこ", "とつ")]
    #[case::初め("初め", "はじめ", "ぞめ")]
    #[case::刺("刺", "し", "とげ")]
    #[case::刺傷("刺傷", "さしきず", "ししょう")]
    #[case::前科者("前科者", "ぜんかしゃ", "ぜんかもの")]
    #[case::勲("勲", "いさお", "くん")]
    #[case::千万("千万", "せんばん", "ちよろず")]
    #[case::半生("半生", "はんしょう", "はんせい")]
    #[case::半間("半間", "はんま", "はんげん")]
    #[case::単("単", "ひとえ", "たん")]
    #[case::博士("博士", "はかせ", "はくし")]
    #[case::博奕("博奕", "ばくち", "ばくえき")]
    #[case::卜("卜", "うらない", "ぼく")]
    #[case::卮("卮", "さかずき", "し")]
    #[case::台("台", "だい", "うてな")]
    #[case::司("司", "つかさ", "し")]
    #[case::吃驚("吃驚", "びっくり", "きっきょう")]
    #[case::吐く("吐く", "つく", "はく")]
    #[case::喫驚("喫驚", "びっくり", "きっきょう")]
    #[case::嘔吐("嘔吐", "へど", "おうと")]
    #[case::嚇す("嚇す", "おどす", "かくす")]
    #[case::四月("四月", "しがつ", "よつき")]
    #[case::国民("国民", "こくみん", "くにたみ")]
    #[case::圧す("圧す", "へす", "あっす")]
    #[case::地("地", "ち", "じ")]
    #[case::塁("塁", "とりで", "るい")]
    #[case::塒("塒", "とぐろ", "ねぐら")]
    #[case::境界("境界", "きょうかい", "けいかい")]
    #[case::壕("壕", "ほり", "ごう")]
    #[case::声("声", "こえ", "しょう")]
    #[case::夕("夕", "しゃく", "ゆう")]
    #[case::夕涼("夕涼", "ゆうすずみ", "ゆうすず")]
    #[case::夕陽("夕陽", "ゆうひ", "せきよう")]
    #[case::大事("大事", "だいじ", "おおごと")]
    #[case::大刀("大刀", "たち", "だいとう")]
    #[case::大形("大形", "おおぎょう", "おおがた")]
    #[case::大根("大根", "だいこん", "おおね")]
    #[case::大業("大業", "おおわざ", "たいぎょう")]
    #[case::大聖("大聖", "たいせい", "だいしょう")]
    #[case::大酒("大酒", "おおざけ", "たいしゅ")]
    #[case::天津("天津", "あまつ", "てんしん")]
    #[case::夷("夷", "えびす", "い")]
    #[case::女子("女子", "じょし", "めこ")]
    #[case::妃("妃", "きさき", "ひ")]
    #[case::婚("婚", "くながい", "こん")]
    #[case::婦("婦", "よめ", "ふ")]
    #[case::媒鳥("媒鳥", "おとり", "ばいちょう")]
    #[case::字("字", "あざ", "じ")]
    #[case::孤("孤", "みなしご", "こ")]
    #[case::孫("孫", "まご", "そん")]
    #[case::守り("守り", "もり", "まもり")]
    #[case::宗("宗", "むね", "しゅう")]
    #[case::実に("実に", "まことに", "げに")]
    #[case::家人("家人", "かじん", "けにん")]
    #[case::家捜し("家捜し", "いえさがし", "やさがし")]
    #[case::宿す("宿す", "やどす", "しゅくす")]
    #[case::寄居虫("寄居虫", "やどかり", "ごうな")]
    #[case::寺("寺", "てら", "じ")]
    #[case::寿("寿", "ことぶき", "じゅ")]
    #[case::小波("小波", "さざなみ", "こなみ")]
    #[case::小雪("小雪", "こゆき", "しょうせつ")]
    #[case::居処("居処", "いどころ", "いど")]
    #[case::岬("岬", "さき", "みさき")]
    #[case::巖("巖", "いわ", "いわお")]
    #[case::工("工", "たくみ", "こう")]
    #[case::巵("巵", "さかずき", "し")]
    #[case::巻("巻", "まき", "かん")]
    #[case::幡("幡", "はた", "ばん")]
    #[case::干物("干物", "ほしもの", "ひもの")]
    #[case::干鱈("干鱈", "ほしだら", "ひだら")]
    #[case::平("平", "ひら", "へい")]
    #[case::年明け("年明け", "としあけ", "ねんあけ")]
    #[case::幹("幹", "みき", "から")]
    #[case::幼児("幼児", "おさなご", "ようじ")]
    #[case::度("度", "たび", "ど")]
    #[case::弛み("弛み", "ゆるみ", "たゆみ")]
    #[case::弛める("弛める", "ゆるめる", "たるめる")]
    #[case::弩("弩", "いしゆみ", "ど")]
    #[case::強請る("強請る", "ねだる", "ゆする")]
    #[case::形体("形体", "けいたい", "なりかたち")]
    #[case::形相("形相", "ぎょうそう", "けいそう")]
    #[case::彼("彼", "あれ", "かれ")]
    #[case::後("後", "あと", "ご")]
    #[case::得("得", "とく", "う")]
    #[case::得る("得る", "うる", "える")]
    #[case::御坊("御坊", "おんぼう", "ごぼう")]
    #[case::御父様("御父様", "おとうさま", "おもうさま")]
    #[case::御酒("御酒", "おさけ", "ごしゅ")]
    #[case::心("心", "こころ", "しん")]
    #[case::心中("心中", "しんじゅう", "しんちゅう")]
    #[case::忌("忌", "いみ", "き")]
    #[case::忍("忍", "しのび", "にん")]
    #[case::応え("応え", "こたえ", "いらえ")]
    #[case::悪性("悪性", "あくしょう", "あくせい")]
    #[case::惨酷("惨酷", "ざんこく", "さんこく")]
    #[case::我家("我家", "わがや", "わいえ")]
    #[case::手強い("手強い", "てごわい", "てづよい")]
    #[case::手拭("手拭", "てぬぐい", "てふき")]
    #[case::手書("手書", "てがき", "しゅしょ")]
    #[case::打ち壊す("打ち壊す", "ぶちこわす", "うちこわす")]
    #[case::拘わる("拘わる", "こだわる", "かかわる")]
    #[case::捕縄("捕縄", "とりなわ", "ほじょう")]
    #[case::掛かり("掛かり", "かかり", "がかり")]
    #[case::掛け("掛け", "かけ", "がけ")]
    #[case::揺籃("揺籃", "ゆりかご", "ようらん")]
    #[case::摂政("摂政", "せっしょう", "せっせい")]
    #[case::撚る("撚る", "ひねる", "よる")]
    #[case::文("文", "ふみ", "ぶん")]
    #[case::斑馬("斑馬", "しまうま", "はんば")]
    #[case::斧("斧", "おの", "よき")]
    #[case::新馬("新馬", "あらうま", "しんば")]
    #[case::旌("旌", "はた", "せい")]
    #[case::日("日", "ひ", "にち")]
    #[case::日傭("日傭", "ひやとい", "ひよう")]
    #[case::時("時", "とき", "じ")]
    #[case::月日("月日", "つきひ", "がっぴ")]
    #[case::期("期", "き", "ご")]
    #[case::木目("木目", "きめ", "もくめ")]
    #[case::未("未", "ひつじ", "み")]
    #[case::本屋("本屋", "ほんおく", "ほんや")]
    #[case::札("札", "さつ", "さね")]
    #[case::杓("杓", "ひしゃく", "しゃく")]
    #[case::杜鵑("杜鵑", "ほととぎす", "とけん")]
    #[case::条("条", "すじ", "じょう")]
    #[case::果("果", "はて", "か")]
    #[case::架("架", "たるき", "か")]
    #[case::柵("柵", "さく", "しがらみ")]
    #[case::桜桃("桜桃", "さくらんぼ", "おうとう")]
    #[case::梃("梃", "ちょう", "てこ")]
    #[case::梯("梯", "はしご", "はし")]
    #[case::椛("椛", "なぎ", "もみじ")]
    #[case::業("業", "ごう", "ぎょう")]
    #[case::極("極", "ごく", "きょく")]
    #[case::極める("極める", "きめる", "きわめる")]
    #[case::構("構", "かまえ", "かじ")]
    #[case::様("様", "ざま", "さま")]
    #[case::横風("横風", "おうふう", "よこかぜ")]
    #[case::橋("橋", "はし", "きょう")]
    #[case::次官("次官", "じかん", "すけ")]
    #[case::正しく("正しく", "まさしく", "ただしく")]
    #[case::正座("正座", "しょうざ", "せいざ")]
    #[case::正業("正業", "せいぎょう", "しょうごう")]
    #[case::此("此", "これ", "こん")]
    #[case::武士("武士", "ぶし", "もののふ")]
    #[case::段("段", "たん", "だん")]
    #[case::段段("段段", "ぎざぎざ", "だんだん")]
    #[case::毀れる("毀れる", "こわれる", "こぼれる")]
    #[case::気("気", "き", "げ")]
    #[case::気味("気味", "きみ", "ぎみ")]
    #[case::水色("水色", "みずいろ", "すいしょく")]
    #[case::汀("汀", "なぎさ", "みぎわ")]
    #[case::汚れ("汚れ", "けがれ", "よごれ")]
    #[case::浬("浬", "ノット", "かいり")]
    #[case::海鰻("海鰻", "あなご", "うみうなぎ")]
    #[case::済す("済す", "すます", "なす")]
    #[case::溢れる("溢れる", "あぶれる", "あふれる")]
    #[case::漁り("漁り", "あさり", "すなどり")]
    #[case::漆("漆", "しち", "うるし")]
    #[case::火口("火口", "かこう", "ひぐち")]
    #[case::灯火("灯火", "とうか", "ともしび")]
    #[case::炬("炬", "たいまつ", "きょ")]
    #[case::点々("点々", "ちょぼちょぼ", "てんてん")]
    #[case::点火("点火", "てんか", "とぼし")]
    #[case::点点("点点", "ちょぼちょぼ", "てんてん")]
    #[case::焚く("焚く", "やく", "たく")]
    #[case::無粋("無粋", "ぶいき", "ぶすい")]
    #[case::然("然", "ぜん", "さ")]
    #[case::熱("熱", "ねつ", "ねち")]
    #[case::爾("爾", "なんじ", "おれ")]
    #[case::片言("片言", "かたこと", "へんげん")]
    #[case::牙("牙", "きば", "げ")]
    #[case::物("物", "もの", "ぶつ")]
    #[case::物心("物心", "ものごころ", "ぶっしん")]
    #[case::環("環", "わ", "かん")]
    #[case::生姜("生姜", "しょうが", "しょうきょう")]
    #[case::甦生("甦生", "こうせい", "そせい")]
    #[case::界("界", "さかい", "かい")]
    #[case::畔("畔", "あぜ", "ほとり")]
    #[case::留まる("留まる", "とまる", "とどまる")]
    #[case::留める("留める", "とめる", "とどめる")]
    #[case::畝("畝", "うね", "ほ")]
    #[case::畳("畳", "じょう", "たたみ")]
    #[case::疲れ("疲れ", "つかれ", "づかれ")]
    #[case::痕("痕", "あと", "こん")]
    #[case::白子("白子", "しらこ", "しらす")]
    #[case::皎々("皎々", "こうこう", "きょうきょう")]
    #[case::皴("皴", "しわ", "しゅん")]
    #[case::真直ぐ("真直ぐ", "まっすぐ", "ますぐ")]
    #[case::真面目("真面目", "しんめんもく", "まじめ")]
    #[case::眩い("眩い", "まぶい", "まばゆい")]
    #[case::眼("眼", "め", "まなこ")]
    #[case::矩("矩", "のり", "く")]
    #[case::短("短", "たん", "みじか")]
    #[case::破る("破る", "わる", "やぶる")]
    #[case::礫("礫", "こいし", "つぶて")]
    #[case::社("社", "やしろ", "しゃ")]
    #[case::神曲("神曲", "かみきょく", "しんきょく")]
    #[case::禍("禍", "わざわい", "まが")]
    #[case::種("種", "しゅ", "くさ")]
    #[case::空ける("空ける", "あける", "うつける")]
    #[case::空地("空地", "あきち", "くうち")]
    #[case::突き("突き", "つき", "つつき")]
    #[case::窟("窟", "いわや", "やぐら")]
    #[case::立方("立方", "たちかた", "りっぽう")]
    #[case::簇生("簇生", "そうせい", "ぞくせい")]
    #[case::籬("籬", "かき", "まがき")]
    #[case::米("米", "メートル", "こめ")]
    #[case::粗("粗", "ほぼ", "そ")]
    #[case::粟("粟", "あわ", "ぞく")]
    #[case::粧う("粧う", "よそおう", "よそう")]
    #[case::精霊("精霊", "せいれい", "しょうりょう")]
    #[case::糞蝿("糞蝿", "くそばえ", "ふんばえ")]
    #[case::糞蠅("糞蠅", "くそばえ", "ふんばえ")]
    #[case::素面("素面", "すめん", "しらふ")]
    #[case::細目("細目", "さいもく", "ほそめ")]
    #[case::絃("絃", "つる", "げん")]
    #[case::緩い("緩い", "ぬるい", "ゆるい")]
    #[case::美い("美い", "うまい", "うっつい")]
    #[case::群("群", "ぐん", "むら")]
    #[case::翠色("翠色", "みどりいろ", "すいしょく")]
    #[case::老舗("老舗", "しにせ", "ろうほ")]
    #[case::聖人("聖人", "せいじん", "しょうにん")]
    #[case::肉薄("肉薄", "にくはく", "にくうす")]
    #[case::胆("胆", "きも", "い")]
    #[case::能う("能う", "よう", "あたう")]
    #[case::脊("脊", "せい", "せ")]
    #[case::自然("自然", "しぜん", "じねん")]
    #[case::舳("舳", "へさき", "じく")]
    #[case::舷("舷", "ふなばた", "げん")]
    #[case::艶("艶", "つや", "えん")]
    #[case::艶やか("艶やか", "あでやか", "つややか")]
    #[case::艷やか("艷やか", "あでやか", "つややか")]
    #[case::艾("艾", "よもぎ", "もぐさ")]
    #[case::芒("芒", "すすき", "のぎ")]
    #[case::英斤("英斤", "ポンド", "えいきん")]
    #[case::荷重("荷重", "かじゅう", "におも")]
    #[case::菖蒲("菖蒲", "しょうぶ", "あやめ")]
    #[case::菜("菜", "な", "さい")]
    #[case::華("華", "はな", "か")]
    #[case::蒸す("蒸す", "ふかす", "むす")]
    #[case::薑("薑", "しょうが", "はじかみ")]
    #[case::蜻蛉("蜻蛉", "かげろう", "とんぼ")]
    #[case::蝗("蝗", "いなご", "ばった")]
    #[case::蝦("蝦", "かえる", "えび")]
    #[case::蟆("蟆", "ぶと", "ひき")]
    #[case::行("行", "ぎょう", "こう")]
    #[case::行者("行者", "ぎょうじゃ", "あんじゃ")]
    #[case::表す("表す", "あらわす", "ひょうす")]
    #[case::被せる("被せる", "きせる", "かぶせる")]
    #[case::裏("裏", "うち", "うら")]
    #[case::見物("見物", "けんぶつ", "みもの")]
    #[case::親("親", "おや", "しん")]
    #[case::親族("親族", "しんぞく", "うから")]
    #[case::角力("角力", "すもう", "かくりょく")]
    #[case::訪う("訪う", "とう", "おとなう")]
    #[case::詞("詞", "ことば", "し")]
    #[case::認印("認印", "みとめいん", "にんいん")]
    #[case::諡("諡", "おくりな", "し")]
    #[case::諸("諸", "しょ", "もろ")]
    #[case::豕("豕", "ぶた", "い")]
    #[case::豚("豚", "ぶた", "とん")]
    #[case::貢("貢", "みつぎ", "こう")]
    #[case::貴方("貴方", "きほう", "あなた")]
    #[case::質("質", "しつ", "しち")]
    #[case::赤金("赤金", "あかがね", "あかきん")]
    #[case::足下("足下", "あしもと", "そっか")]
    #[case::路("路", "みち", "じ")]
    #[case::躯("躯", "からだ", "むくろ")]
    #[case::軒("軒", "のき", "けん")]
    #[case::辺("辺", "へん", "へ")]
    #[case::追従("追従", "ついじゅう", "ついしょう")]
    #[case::逆("逆", "ぎゃく", "さか")]
    #[case::過ぎる("過ぎる", "すぎる", "よぎる")]
    #[case::道楽("道楽", "どうらく", "みちがく")]
    #[case::邪("邪", "よこしま", "じゃ")]
    #[case::邸("邸", "やしき", "てい")]
    #[case::部("部", "ぶ", "べ")]
    #[case::都("都", "みやこ", "と")]
    #[case::野("野", "の", "や")]
    #[case::野兎("野兎", "のうさぎ", "やと")]
    #[case::野鼠("野鼠", "のねずみ", "やそ")]
    #[case::金("金", "かね", "きん")]
    #[case::金玉("金玉", "きんたま", "きんぎょく")]
    #[case::鈎("鈎", "はり", "かぎ")]
    #[case::銀杏("銀杏", "いちょう", "ぎんなん")]
    #[case::銭("銭", "せん", "ぜに")]
    #[case::錐("錐", "きり", "すい")]
    #[case::錘("錘", "おもり", "いわ")]
    #[case::間("間", "あいだ", "かん")]
    #[case::間数("間数", "まかず", "けんすう")]
    #[case::閾("閾", "しきい", "いき")]
    #[case::降る("降る", "くだる", "ふる")]
    #[case::除ける("除ける", "のける", "よける")]
    #[case::陰("陰", "いん", "かげ")]
    #[case::障礙("障礙", "しょうがい", "しょうげ")]
    #[case::集る("集る", "あつまる", "たかる")]
    #[case::雑("雑", "ざつ", "ぞう")]
    #[case::霊祭("霊祭", "たままつり", "れいさい")]
    #[case::露("露", "ろ", "つゆ")]
    #[case::顔("顔", "かお", "かんばせ")]
    #[case::願("願", "ねがい", "がん")]
    #[case::飛行("飛行", "ひこう", "ひぎょう")]
    #[case::飲水("飲水", "のみみず", "いんすい")]
    #[case::飴("飴", "あめ", "たがね")]
    #[case::骨("骨", "こつ", "ほね")]
    #[case::高("高", "たか", "こう")]
    #[case::高潮("高潮", "こうちょう", "たかしお")]
    #[case::鰥("鰥", "やもお", "やもめ")]
    #[case::鰥夫("鰥夫", "やもお", "やもめ")]
    #[case::麩("麩", "ふすま", "ふ")]
    #[case::黒人("黒人", "くろと", "こくじん")]
    #[case::黒炭("黒炭", "こくたん", "くろずみ")]
    #[case::zero("０", "れい", "ぜろ")]
    #[case::one_min("１分", "いちぶ", "いっぷん")]
    fn single_word_proven_class_2450_resolves_to_first_meaning_reading(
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
            "uwuwu#2450 proven class: {word}"
        );
    }

    /// uwuwu#2450 corpus pin: on the live JmdictFurigana the single-word
    /// resolver serves the proven reading for every pinned word.
    #[rstest]
    #[case::お菜("お菜", "おさい")]
    #[case::一味("一味", "ひとあじ")]
    #[case::一文字("一文字", "ひともじ")]
    #[case::一目("一目", "いちもく")]
    #[case::七分("七分", "しちぶ")]
    #[case::三十日("三十日", "みそか")]
    #[case::三省("三省", "さんしょう")]
    #[case::三重("三重", "みえ")]
    #[case::上る("上る", "のぼる")]
    #[case::上蓋("上蓋", "うわぶた")]
    #[case::下端("下端", "したば")]
    #[case::下野("下野", "しもつけ")]
    #[case::不粋("不粋", "ぶすい")]
    #[case::中("中", "ちゅう")]
    #[case::中道("中道", "なかみち")]
    #[case::丸("丸", "がん")]
    #[case::乾物("乾物", "かんぶつ")]
    #[case::乾草("乾草", "かんそう")]
    #[case::二言("二言", "ふたこと")]
    #[case::仙人掌("仙人掌", "せんにんしょう")]
    #[case::代("代", "だい")]
    #[case::仮名("仮名", "かな")]
    #[case::件("件", "くだり")]
    #[case::会("会", "かい")]
    #[case::伝手("伝手", "てんじゅ")]
    #[case::位("位", "い")]
    #[case::住家("住家", "じゅうか")]
    #[case::何の("何の", "なんの")]
    #[case::何奴("何奴", "なにやつ")]
    #[case::何時から("何時から", "なんじから")]
    #[case::作り("作り", "づくり")]
    #[case::僕("僕", "ぼく")]
    #[case::児("児", "じ")]
    #[case::八分("八分", "はちぶ")]
    #[case::公事("公事", "くじ")]
    #[case::共("共", "とも")]
    #[case::内面("内面", "うちづら")]
    #[case::凡そ("凡そ", "およそ")]
    #[case::凸("凸", "とつ")]
    #[case::初め("初め", "ぞめ")]
    #[case::刺("刺", "とげ")]
    #[case::刺傷("刺傷", "ししょう")]
    #[case::前科者("前科者", "ぜんかもの")]
    #[case::勲("勲", "くん")]
    #[case::千万("千万", "ちよろず")]
    #[case::半生("半生", "はんせい")]
    #[case::半間("半間", "はんげん")]
    #[case::単("単", "たん")]
    #[case::博士("博士", "はくし")]
    #[case::博奕("博奕", "ばくえき")]
    #[case::卜("卜", "ぼく")]
    #[case::卮("卮", "し")]
    #[case::台("台", "うてな")]
    #[case::司("司", "し")]
    #[case::吃驚("吃驚", "きっきょう")]
    #[case::吐く("吐く", "はく")]
    #[case::喫驚("喫驚", "きっきょう")]
    #[case::嘔吐("嘔吐", "おうと")]
    #[case::嚇す("嚇す", "かくす")]
    #[case::四月("四月", "よつき")]
    #[case::国民("国民", "くにたみ")]
    #[case::圧す("圧す", "あっす")]
    #[case::地("地", "じ")]
    #[case::塁("塁", "るい")]
    #[case::塒("塒", "ねぐら")]
    #[case::境界("境界", "けいかい")]
    #[case::壕("壕", "ごう")]
    #[case::声("声", "しょう")]
    #[case::夕("夕", "ゆう")]
    #[case::夕涼("夕涼", "ゆうすず")]
    #[case::夕陽("夕陽", "せきよう")]
    #[case::大事("大事", "おおごと")]
    #[case::大刀("大刀", "だいとう")]
    #[case::大形("大形", "おおがた")]
    #[case::大根("大根", "おおね")]
    #[case::大業("大業", "たいぎょう")]
    #[case::大聖("大聖", "だいしょう")]
    #[case::大酒("大酒", "たいしゅ")]
    #[case::天津("天津", "てんしん")]
    #[case::夷("夷", "い")]
    #[case::女子("女子", "めこ")]
    #[case::妃("妃", "ひ")]
    #[case::婚("婚", "こん")]
    #[case::婦("婦", "ふ")]
    #[case::媒鳥("媒鳥", "ばいちょう")]
    #[case::字("字", "じ")]
    #[case::孤("孤", "こ")]
    #[case::孫("孫", "そん")]
    #[case::守り("守り", "まもり")]
    #[case::宗("宗", "しゅう")]
    #[case::実に("実に", "げに")]
    #[case::家人("家人", "けにん")]
    #[case::家捜し("家捜し", "やさがし")]
    #[case::宿す("宿す", "しゅくす")]
    #[case::寄居虫("寄居虫", "ごうな")]
    #[case::寺("寺", "じ")]
    #[case::寿("寿", "じゅ")]
    #[case::小波("小波", "こなみ")]
    #[case::小雪("小雪", "しょうせつ")]
    #[case::居処("居処", "いど")]
    #[case::岬("岬", "みさき")]
    #[case::巖("巖", "いわお")]
    #[case::工("工", "こう")]
    #[case::巵("巵", "し")]
    #[case::巻("巻", "かん")]
    #[case::幡("幡", "ばん")]
    #[case::干物("干物", "ひもの")]
    #[case::干鱈("干鱈", "ひだら")]
    #[case::平("平", "へい")]
    #[case::年明け("年明け", "ねんあけ")]
    #[case::幹("幹", "から")]
    #[case::幼児("幼児", "ようじ")]
    #[case::度("度", "ど")]
    #[case::弛み("弛み", "たゆみ")]
    #[case::弛める("弛める", "たるめる")]
    #[case::弩("弩", "ど")]
    #[case::強請る("強請る", "ゆする")]
    #[case::形体("形体", "なりかたち")]
    #[case::形相("形相", "けいそう")]
    #[case::彼("彼", "かれ")]
    #[case::後("後", "ご")]
    #[case::得("得", "う")]
    #[case::得る("得る", "える")]
    #[case::御坊("御坊", "ごぼう")]
    #[case::御父様("御父様", "おもうさま")]
    #[case::御酒("御酒", "ごしゅ")]
    #[case::心("心", "しん")]
    #[case::心中("心中", "しんちゅう")]
    #[case::忌("忌", "き")]
    #[case::忍("忍", "にん")]
    #[case::応え("応え", "いらえ")]
    #[case::悪性("悪性", "あくせい")]
    #[case::惨酷("惨酷", "さんこく")]
    #[case::我家("我家", "わいえ")]
    #[case::手強い("手強い", "てづよい")]
    #[case::手拭("手拭", "てふき")]
    #[case::手書("手書", "しゅしょ")]
    #[case::打ち壊す("打ち壊す", "うちこわす")]
    #[case::拘わる("拘わる", "かかわる")]
    #[case::捕縄("捕縄", "ほじょう")]
    #[case::掛かり("掛かり", "がかり")]
    #[case::掛け("掛け", "がけ")]
    #[case::揺籃("揺籃", "ようらん")]
    #[case::摂政("摂政", "せっせい")]
    #[case::撚る("撚る", "よる")]
    #[case::文("文", "ぶん")]
    #[case::斑馬("斑馬", "はんば")]
    #[case::斧("斧", "よき")]
    #[case::新馬("新馬", "しんば")]
    #[case::旌("旌", "せい")]
    #[case::日("日", "にち")]
    #[case::日傭("日傭", "ひよう")]
    #[case::時("時", "じ")]
    #[case::月日("月日", "がっぴ")]
    #[case::期("期", "ご")]
    #[case::木目("木目", "もくめ")]
    #[case::未("未", "み")]
    #[case::本屋("本屋", "ほんや")]
    #[case::札("札", "さね")]
    #[case::杓("杓", "しゃく")]
    #[case::杜鵑("杜鵑", "とけん")]
    #[case::条("条", "じょう")]
    #[case::果("果", "か")]
    #[case::架("架", "か")]
    #[case::柵("柵", "しがらみ")]
    #[case::桜桃("桜桃", "おうとう")]
    #[case::梃("梃", "てこ")]
    #[case::梯("梯", "はし")]
    #[case::椛("椛", "もみじ")]
    #[case::業("業", "ぎょう")]
    #[case::極("極", "きょく")]
    #[case::極める("極める", "きわめる")]
    #[case::構("構", "かじ")]
    #[case::様("様", "さま")]
    #[case::横風("横風", "よこかぜ")]
    #[case::橋("橋", "きょう")]
    #[case::次官("次官", "すけ")]
    #[case::正しく("正しく", "ただしく")]
    #[case::正座("正座", "せいざ")]
    #[case::正業("正業", "しょうごう")]
    #[case::此("此", "こん")]
    #[case::武士("武士", "もののふ")]
    #[case::段("段", "だん")]
    #[case::段段("段段", "だんだん")]
    #[case::毀れる("毀れる", "こぼれる")]
    #[case::気("気", "げ")]
    #[case::気味("気味", "ぎみ")]
    #[case::水色("水色", "すいしょく")]
    #[case::汀("汀", "みぎわ")]
    #[case::汚れ("汚れ", "よごれ")]
    #[case::浬("浬", "かいり")]
    #[case::海鰻("海鰻", "うみうなぎ")]
    #[case::済す("済す", "なす")]
    #[case::溢れる("溢れる", "あふれる")]
    #[case::漁り("漁り", "すなどり")]
    #[case::漆("漆", "うるし")]
    #[case::火口("火口", "ひぐち")]
    #[case::灯火("灯火", "ともしび")]
    #[case::炬("炬", "きょ")]
    #[case::点々("点々", "てんてん")]
    #[case::点火("点火", "とぼし")]
    #[case::点点("点点", "てんてん")]
    #[case::焚く("焚く", "たく")]
    #[case::無粋("無粋", "ぶすい")]
    #[case::然("然", "さ")]
    #[case::熱("熱", "ねち")]
    #[case::爾("爾", "おれ")]
    #[case::片言("片言", "へんげん")]
    #[case::牙("牙", "げ")]
    #[case::物("物", "ぶつ")]
    #[case::物心("物心", "ぶっしん")]
    #[case::環("環", "かん")]
    #[case::生姜("生姜", "しょうきょう")]
    #[case::甦生("甦生", "そせい")]
    #[case::界("界", "かい")]
    #[case::畔("畔", "ほとり")]
    #[case::留まる("留まる", "とどまる")]
    #[case::留める("留める", "とどめる")]
    #[case::畝("畝", "ほ")]
    #[case::畳("畳", "たたみ")]
    #[case::疲れ("疲れ", "づかれ")]
    #[case::痕("痕", "こん")]
    #[case::白子("白子", "しらす")]
    #[case::皎々("皎々", "きょうきょう")]
    #[case::皴("皴", "しゅん")]
    #[case::真直ぐ("真直ぐ", "ますぐ")]
    #[case::真面目("真面目", "まじめ")]
    #[case::眩い("眩い", "まばゆい")]
    #[case::眼("眼", "まなこ")]
    #[case::矩("矩", "く")]
    #[case::短("短", "みじか")]
    #[case::破る("破る", "やぶる")]
    #[case::礫("礫", "つぶて")]
    #[case::社("社", "しゃ")]
    #[case::神曲("神曲", "しんきょく")]
    #[case::禍("禍", "まが")]
    #[case::種("種", "くさ")]
    #[case::空ける("空ける", "うつける")]
    #[case::空地("空地", "くうち")]
    #[case::突き("突き", "つつき")]
    #[case::窟("窟", "やぐら")]
    #[case::立方("立方", "りっぽう")]
    #[case::簇生("簇生", "ぞくせい")]
    #[case::籬("籬", "まがき")]
    #[case::米("米", "こめ")]
    #[case::粗("粗", "そ")]
    #[case::粟("粟", "ぞく")]
    #[case::粧う("粧う", "よそう")]
    #[case::精霊("精霊", "しょうりょう")]
    #[case::糞蝿("糞蝿", "ふんばえ")]
    #[case::糞蠅("糞蠅", "ふんばえ")]
    #[case::素面("素面", "しらふ")]
    #[case::細目("細目", "ほそめ")]
    #[case::絃("絃", "げん")]
    #[case::緩い("緩い", "ゆるい")]
    #[case::美い("美い", "うっつい")]
    #[case::群("群", "むら")]
    #[case::翠色("翠色", "すいしょく")]
    #[case::老舗("老舗", "ろうほ")]
    #[case::聖人("聖人", "しょうにん")]
    #[case::肉薄("肉薄", "にくうす")]
    #[case::胆("胆", "い")]
    #[case::能う("能う", "あたう")]
    #[case::脊("脊", "せ")]
    #[case::自然("自然", "じねん")]
    #[case::舳("舳", "じく")]
    #[case::舷("舷", "げん")]
    #[case::艶("艶", "えん")]
    #[case::艶やか("艶やか", "つややか")]
    #[case::艷やか("艷やか", "つややか")]
    #[case::艾("艾", "もぐさ")]
    #[case::芒("芒", "のぎ")]
    #[case::英斤("英斤", "えいきん")]
    #[case::荷重("荷重", "におも")]
    #[case::菖蒲("菖蒲", "あやめ")]
    #[case::菜("菜", "さい")]
    #[case::華("華", "か")]
    #[case::蒸す("蒸す", "むす")]
    #[case::薑("薑", "はじかみ")]
    #[case::蜻蛉("蜻蛉", "とんぼ")]
    #[case::蝗("蝗", "ばった")]
    #[case::蝦("蝦", "えび")]
    #[case::蟆("蟆", "ひき")]
    #[case::行("行", "こう")]
    #[case::行者("行者", "あんじゃ")]
    #[case::表す("表す", "ひょうす")]
    #[case::被せる("被せる", "かぶせる")]
    #[case::裏("裏", "うら")]
    #[case::見物("見物", "みもの")]
    #[case::親("親", "しん")]
    #[case::親族("親族", "うから")]
    #[case::角力("角力", "かくりょく")]
    #[case::訪う("訪う", "おとなう")]
    #[case::詞("詞", "し")]
    #[case::認印("認印", "にんいん")]
    #[case::諡("諡", "し")]
    #[case::諸("諸", "もろ")]
    #[case::豕("豕", "い")]
    #[case::豚("豚", "とん")]
    #[case::貢("貢", "こう")]
    #[case::貴方("貴方", "あなた")]
    #[case::質("質", "しち")]
    #[case::赤金("赤金", "あかきん")]
    #[case::足下("足下", "そっか")]
    #[case::路("路", "じ")]
    #[case::躯("躯", "むくろ")]
    #[case::軒("軒", "けん")]
    #[case::辺("辺", "へ")]
    #[case::追従("追従", "ついしょう")]
    #[case::逆("逆", "さか")]
    #[case::過ぎる("過ぎる", "よぎる")]
    #[case::道楽("道楽", "みちがく")]
    #[case::邪("邪", "じゃ")]
    #[case::邸("邸", "てい")]
    #[case::部("部", "べ")]
    #[case::都("都", "と")]
    #[case::野("野", "や")]
    #[case::野兎("野兎", "やと")]
    #[case::野鼠("野鼠", "やそ")]
    #[case::金("金", "きん")]
    #[case::金玉("金玉", "きんぎょく")]
    #[case::鈎("鈎", "かぎ")]
    #[case::銀杏("銀杏", "ぎんなん")]
    #[case::銭("銭", "ぜに")]
    #[case::錐("錐", "すい")]
    #[case::錘("錘", "いわ")]
    #[case::間("間", "かん")]
    #[case::間数("間数", "けんすう")]
    #[case::閾("閾", "いき")]
    #[case::降る("降る", "ふる")]
    #[case::除ける("除ける", "よける")]
    #[case::陰("陰", "かげ")]
    #[case::障礙("障礙", "しょうげ")]
    #[case::集る("集る", "たかる")]
    #[case::雑("雑", "ぞう")]
    #[case::霊祭("霊祭", "れいさい")]
    #[case::露("露", "つゆ")]
    #[case::顔("顔", "かんばせ")]
    #[case::願("願", "がん")]
    #[case::飛行("飛行", "ひぎょう")]
    #[case::飲水("飲水", "いんすい")]
    #[case::飴("飴", "たがね")]
    #[case::骨("骨", "ほね")]
    #[case::高("高", "こう")]
    #[case::高潮("高潮", "たかしお")]
    #[case::鰥("鰥", "やもめ")]
    #[case::鰥夫("鰥夫", "やもめ")]
    #[case::麩("麩", "ふ")]
    #[case::黒人("黒人", "こくじん")]
    #[case::黒炭("黒炭", "くろずみ")]
    #[case::zero("０", "ぜろ")]
    #[case::one_min("１分", "いっぷん")]
    fn single_word_proven_class_2450_reading_in_live_corpus(
        #[case] word: &str,
        #[case] expected: &str,
    ) {
        // Arrange
        let Some(dict) = real_furigana_store() else {
            return;
        };

        // Act
        let span = annotate_single_word(word, &dict).expect("word is in JmdictFurigana");

        // Assert
        assert_eq!(
            hiragana_to_katakana(span.reading.as_deref().expect("word resolves a reading")),
            hiragana_to_katakana(expected),
            "uwuwu#2450 corpus pin: {word} span: {span:?}"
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

    /// uwuwu#2450 tester spot check (Sentry RUST-1B replica): on the live
    /// JmdictFurigana the single-word resolver serves あき for 秋 (the
    /// dictionary still lists とき first); the row is the #2423 table row,
    /// no new pin row is added here.
    #[test]
    fn aki_word_single_reading_is_aki_in_live_corpus() {
        // Arrange
        let Some(dict) = real_furigana_store() else {
            return;
        };

        // Act
        let span = annotate_single_word("秋", &dict).expect("秋 is in JmdictFurigana");

        // Assert
        assert_eq!(span.reading.as_deref(), Some("あき"), "span: {span:?}");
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

    /// uwuwu#2450 screen-entry pin: `furiganize_segments` serves ちゅう
    /// for 中 via the single-word fast path (中 is the words-add UI word
    /// chosen by the plan criterion: shortest proven word, first in
    /// table order). The wider 352-word screen loop is not feasible
    /// against the shared embedded fixture: extending it broke
    /// manual_form nodict classification counts in the full suite;
    /// the live-corpus resolver pins above cover all 352 on the same
    /// `annotate_single_word` path the fast path delegates to.
    #[test]
    fn furiganize_segments_serves_proven_reading_for_naka() {
        // Arrange
        let _guard = crate::domain::tokenizer::precomputed::STORE_TEST_LOCK
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        reset_precomputed_store();
        crate::corpus::real_dictionaries_or_skip!();
        setup_furigana_dict();
        let dict = get_furigana_dict().expect("shared furigana fixture is installed");
        let entries = dict.lookup_word("中");
        assert_eq!(
            entries.first().map(|e| e.reading.as_str()),
            Some("なか"),
            "precondition: global dictionary lists なか first for 中: {entries:?}"
        );
        assert!(
            entries.iter().any(|e| e.reading == "ちゅう"),
            "precondition: global dictionary carries 中|ちゅう: {entries:?}"
        );
        let known_kanji: HashSet<char> = HashSet::new();

        // Act
        let segments = furiganize_segments("中", &known_kanji).unwrap();

        // Assert
        let readings: String = segments
            .iter()
            .filter_map(FuriganaSegment::reading)
            .collect();
        assert_eq!(readings, "チュウ", "segments: {segments:?}");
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
中|なか|0:なか
中|ちゅう|0:ちゅう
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
