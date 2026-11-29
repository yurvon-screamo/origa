//! Общие правила схлопывания написаний одного слова (uwuwu#1463).
//!
//! Правило применяется только к списку написаний, который пользователь
//! набирает через разделители. Предложения не фильтруются: каждое
//! самостоятельное слово обязано остаться в выдаче (NFT-3).

use crate::domain::{JapaneseChar, katakana_to_hiragana, tokenizer::TokenInfo};

/// Чтение поверхности токена в хирагане (Sudachi кладёт чтение в катакану).
pub fn hiragana_reading(token: &TokenInfo) -> String {
    katakana_to_hiragana(token.phonological_base_form())
}

/// Чтение словарной леммы из словаря фуриганы — не спряжённой поверхности.
pub fn lemma_reading(lemma: &str) -> String {
    if let Some(reading) = crate::dictionary::furigana_dict::get_furigana_dict()
        .and_then(|dict| dict.lookup_word(lemma).into_iter().next())
        .map(|entry| katakana_to_hiragana(&entry.reading))
        .filter(|reading| !reading.is_empty())
    {
        return reading;
    }
    // В нативном контуре словарь фуриганы не загружен; читаем саму лемму.
    crate::domain::tokenize_text(lemma)
        .ok()
        .and_then(|tokens| {
            tokens
                .iter()
                .find(|token| token.part_of_speech().is_vocabulary_word())
                .map(hiragana_reading)
        })
        .unwrap_or_default()
}

fn is_separator(c: char) -> bool {
    matches!(
        c,
        ' ' | '\u{3000}'
            | '\t'
            | '\n'
            | '\r'
            | '、'
            | ','
            | '，'
            | '・'
            | '/'
            | '。'
            | '！'
            | '？'
            | '!'
            | '?'
            | '"'
            | '\''
            | '「'
            | '」'
            | '『'
            | '』'
    )
}

/// Первый хираганный знак чтения части: у написаний одного слова он общий
/// (かく / 書く / かいた → か), у предложений из нескольких слов — нет.
fn first_reading_char(part: &str) -> Option<char> {
    crate::domain::tokenize_text(part).ok().and_then(|tokens| {
        tokens.first().map(|token| {
            katakana_to_hiragana(token.phonological_surface_form())
                .chars()
                .next()
        })?
    })
}

fn is_word_char(c: char) -> bool {
    c.is_hiragana() || c.is_katakana() || c.is_kanji() || c == '々'
}

/// Одна часть списка написаний содержит не более одного знаменательного
/// слова. Остальные токены — спрягаемые хвосты и частицы (かいた, よんで,
/// おもう → お + もう). Предложение несёт несколько знаменательных слов.
fn is_single_writing(part: &str) -> bool {
    use crate::domain::PartOfSpeech;
    const SENTENCE_TAILS: &[&str] = &[
        "を", "が", "に", "へ", "と", "も", "の", "や", "は", "から", "まで", "です", "ます", "ね",
        "よ", "ぞ", "わ",
    ];
    crate::domain::tokenize_text(part)
        .map(|tokens| {
            !tokens.is_empty()
                && !tokens
                    .iter()
                    .any(|token| SENTENCE_TAILS.contains(&token.orthographic_surface_form()))
                && tokens
                    .iter()
                    .filter(|token| {
                        matches!(
                            token.part_of_speech(),
                            PartOfSpeech::Noun
                                | PartOfSpeech::ProperNoun
                                | PartOfSpeech::Verb
                                | PartOfSpeech::IAdjective
                                | PartOfSpeech::NaAdjective
                                | PartOfSpeech::Pronoun
                                | PartOfSpeech::Numeral
                                | PartOfSpeech::Determiner
                        )
                    })
                    .count()
                    <= 1
        })
        .unwrap_or(false)
}

/// Список написаний одного слова (たべる 食べる たべました), а не
/// предложение. Разделители — пробелы и знаки пунктуации; каждая часть —
/// короткое написание из каны и кандзи. На корпусе фраз этот гейт открывается
/// только на списках написаний, не на предложениях.
pub fn is_writing_list(text: &str) -> bool {
    let parts: Vec<&str> = text
        .split(is_separator)
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .collect();
    parts.len() >= 2
        && parts.iter().any(|p| p.chars().any(|c| c.is_kanji()))
        && parts
            .iter()
            .filter_map(|part| first_reading_char(part))
            .all(|c| Some(c) == first_reading_char(parts[0]))
        && parts
            .iter()
            .all(|p| p.chars().count() <= 24 && p.chars().all(is_word_char) && is_single_writing(p))
}

struct Row {
    a: char,
    i: char,
    e: char,
    o: char,
    te: &'static str,
    past: &'static str,
}

fn row(last: char) -> Option<Row> {
    let r = match last {
        'く' => Row {
            a: 'か',
            i: 'き',
            e: 'け',
            o: 'こ',
            te: "いて",
            past: "いた",
        },
        'ぐ' => Row {
            a: 'が',
            i: 'ぎ',
            e: 'げ',
            o: 'ご',
            te: "いで",
            past: "いだ",
        },
        'む' => Row {
            a: 'ま',
            i: 'み',
            e: 'め',
            o: 'も',
            te: "んで",
            past: "んだ",
        },
        'ぶ' => Row {
            a: 'ば',
            i: 'び',
            e: 'べ',
            o: 'ぼ',
            te: "んで",
            past: "んだ",
        },
        'ぬ' => Row {
            a: 'な',
            i: 'に',
            e: 'ね',
            o: 'の',
            te: "んで",
            past: "んだ",
        },
        'つ' => Row {
            a: 'た',
            i: 'ち',
            e: 'て',
            o: 'と',
            te: "って",
            past: "った",
        },
        'る' => Row {
            a: 'ら',
            i: 'り',
            e: 'れ',
            o: 'ろ',
            te: "って",
            past: "った",
        },
        'う' => Row {
            a: 'わ',
            i: 'い',
            e: 'え',
            o: 'お',
            te: "って",
            past: "った",
        },
        'す' => Row {
            a: 'さ',
            i: 'し',
            e: 'せ',
            o: 'そ',
            te: "して",
            past: "した",
        },
        _ => return None,
    };
    Some(r)
}

/// Точные написания, которые глагол с такой словарной основой принимает.
/// Сюда входят словарная форма, прошедшая, て, отрицание, прошедшее
/// отрицание, ます/ました, вежливое отрицание, たい, потенциальная,
/// волитивная и обе условные формы (ば и たら). Нет совпадения — нет схлопывания.
pub fn verb_forms(reading: &str) -> Vec<String> {
    if reading.is_empty() {
        return Vec::new();
    }
    let mut forms = vec![reading.to_string()];
    let mut chars = reading.chars();
    let Some(last) = chars.next_back() else {
        return forms;
    };
    let stem: String = chars.collect();

    if last == 'る' {
        // Один и тот же знак бывает и в годан (帰る), и в итидан (食べる)
        // спряжении — допускаем оба набора форм.
        forms.extend([
            format!("{stem}たら"),
            format!("{stem}た"),
            format!("{stem}て"),
            format!("{stem}ない"),
            format!("{stem}なかった"),
            format!("{stem}ます"),
            format!("{stem}ました"),
            format!("{stem}ません"),
            format!("{stem}たい"),
            format!("{stem}られる"),
            format!("{stem}れば"),
            format!("{stem}よう"),
        ]);
    }
    if let Some(r) = row(last) {
        forms.extend([
            format!("{stem}{}ら", r.past),
            format!("{stem}{}", r.past),
            format!("{stem}{}", r.te),
            format!("{stem}{}ない", r.a),
            format!("{stem}{}なかった", r.a),
            format!("{stem}{}ます", r.i),
            format!("{stem}{}ました", r.i),
            format!("{stem}{}ません", r.i),
            format!("{stem}{}たい", r.i),
            format!("{stem}{}る", r.e),
            format!("{stem}{}ば", r.e),
            format!("{stem}{}う", r.o),
        ]);
    }
    forms
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verb_forms_covers_twelve_cells_without_prefix_matches() {
        let forms = verb_forms("かく");
        for form in [
            "かく",
            "かいた",
            "かいて",
            "かかない",
            "かかなかった",
            "かきます",
            "かきました",
            "かきません",
            "かきたい",
            "かける",
            "かけば",
            "かこう",
            "かいたら",
        ] {
            assert!(forms.iter().any(|f| f == form), "missing {form}");
        }
        assert!(!forms.iter().any(|form| form == "かい"));
        assert!(verb_forms("").is_empty());
    }

    #[test]
    fn writing_list_accepts_punctuation_and_iteration_marks() {
        crate::test_support::init_real_dictionaries();
        assert!(is_writing_list("かく 書く かいた"));
        assert!(is_writing_list("かく\u{3000}書く\u{3000}かいた"));
        assert!(is_writing_list("かく、書く、かいた"));
        assert!(is_writing_list("かく, 書く, かいた"));
        assert!(is_writing_list("かく 書く かいた。"));
        assert!(is_writing_list("時々 時"));
        assert!(!is_writing_list("本を読むのはほんとうに楽しいです。"));
        assert!(!is_writing_list("いえいえ。気をつけて行ってきて下さいね"));
        assert!(!is_writing_list("会う約束をした。お金があった。"));
    }
}
