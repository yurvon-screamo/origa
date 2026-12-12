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

fn readings_from_store(
    store: Option<&crate::dictionary::furigana_dict::FuriganaStore>,
    lemma: &str,
) -> Vec<String> {
    store
        .map(|dict| {
            dict.lookup_word(lemma)
                .into_iter()
                .map(|entry| katakana_to_hiragana(&entry.reading))
                .filter(|reading| !reading.is_empty())
                .collect()
        })
        .unwrap_or_default()
}

/// Все чтения словарной леммы. У многочтенийных глаголов (入る: いる и
/// はいる) первое чтение не покрывает все написания — в проде 「はいる 入る
/// はいって» давало бы две карточки. Для не-глаголов все чтения брать
/// нельзя: 一 читается ещё и いつ, и хираганное いつ пропадает из выдачи.
pub fn lemma_readings(lemma: &str) -> Vec<String> {
    let mut readings =
        readings_from_store(crate::dictionary::furigana_dict::get_furigana_dict(), lemma);
    if readings.is_empty() {
        // В нативном контуре словарь фуриганы не загружен; читаем лемму.
        if let Ok(tokens) = crate::domain::tokenize_text(lemma) {
            if let Some(token) = tokens
                .iter()
                .find(|token| token.part_of_speech().is_vocabulary_word())
            {
                readings.push(hiragana_reading(token));
            }
        }
    }
    readings.sort();
    readings.dedup();
    readings
}

/// Годное для справки чтение не-глагола: первое по частоте в словаре.
/// Все чтения существительных принимать нельзя — это теряет слова (NFT-3).
pub fn lemma_primary_reading(lemma: &str) -> String {
    let readings =
        readings_from_store(crate::dictionary::furigana_dict::get_furigana_dict(), lemma);
    if let Some(reading) = readings.into_iter().next() {
        return reading;
    }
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

/// Все написания, которые лемма принимает: все чтения — только у глаголов.
pub fn lemma_forms(lemma: &str, is_verb: bool) -> Vec<String> {
    let readings = if is_verb {
        lemma_readings(lemma)
    } else {
        vec![lemma_primary_reading(lemma)]
    };
    forms_from_readings(&readings, is_verb)
}

/// Чистая функция: несколько чтений одной леммы в условиях прода.
pub(crate) fn forms_from_readings(readings: &[String], is_verb: bool) -> Vec<String> {
    let mut forms: Vec<String> = readings
        .iter()
        .flat_map(|reading| {
            if is_verb {
                verb_forms(reading)
            } else {
                vec![reading.clone()]
            }
        })
        .collect();
    forms.sort();
    forms.dedup();
    forms
}

fn is_word_char(c: char) -> bool {
    c.is_hiragana() || c.is_katakana() || c.is_kanji() || c == '々'
}

/// Cheap shape filter shared by both writing-list modes (#1463, #1788).
pub(crate) fn is_writing_part(part: &str) -> bool {
    const MAX_PART_CHARS: usize = 12;
    part.chars().count() <= MAX_PART_CHARS && part.chars().all(is_word_char)
}

/// The whitespace-only writing-list mode (たべる 食べる たべました).
/// This predicate excludes punctuation; the product gate combines it
/// with the punctuation mode from `writing_list`. Dictionary-independent.
pub fn is_writing_list(text: &str) -> bool {
    let parts: Vec<&str> = text.split_whitespace().collect();
    parts.len() >= 2 && parts.iter().all(|part| is_writing_part(part))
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

/// Клетка спряжения: метка для классификатора ручного ввода (uwuwu#1795).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum VerbCell {
    Dictionary,
    /// Потенциал (`e+る`) и пассив/потенциал итидана (`られる/られた`):
    /// словарным чтением другой статьи быть может только эта клетка.
    ERow,
    /// Остальные клетки — с меткой для сводок (te/ta/nai/.../you).
    Final(&'static str),
}

/// Точные написания глагола с метками клеток — единственный источник
/// таблицы спряжения: `verb_forms` строится из него, классификатор
/// ручного ввода читает метки отсюда.
pub(crate) fn verb_cells(reading: &str) -> Vec<(VerbCell, String)> {
    if reading.is_empty() {
        return Vec::new();
    }
    let mut forms = vec![(VerbCell::Dictionary, reading.to_string())];
    let mut chars = reading.chars();
    let Some(last) = chars.next_back() else {
        return forms;
    };
    let stem: String = chars.collect();

    if last == 'る' {
        // Один и тот же знак бывает и в годан (帰る), и в итидан (食べる)
        // спряжении — допускаем оба набора форм.
        forms.extend([
            (VerbCell::Final("tara"), format!("{stem}たら")),
            (VerbCell::Final("ta"), format!("{stem}た")),
            (VerbCell::Final("te"), format!("{stem}て")),
            (VerbCell::Final("nai"), format!("{stem}ない")),
            (VerbCell::Final("nakatta"), format!("{stem}なかった")),
            (VerbCell::Final("masu"), format!("{stem}ます")),
            (VerbCell::Final("mashita"), format!("{stem}ました")),
            (VerbCell::Final("masen"), format!("{stem}ません")),
            (VerbCell::Final("tai"), format!("{stem}たい")),
            (VerbCell::ERow, format!("{stem}られる")),
            (VerbCell::ERow, format!("{stem}られた")),
            (VerbCell::Final("reba"), format!("{stem}れば")),
            (VerbCell::Final("you"), format!("{stem}よう")),
        ]);
    }
    if let Some(r) = row(last) {
        forms.extend([
            (VerbCell::Final("tara"), format!("{stem}{}ら", r.past)),
            (VerbCell::Final("ta"), format!("{stem}{}", r.past)),
            (VerbCell::Final("te"), format!("{stem}{}", r.te)),
            (VerbCell::Final("nai"), format!("{stem}{}ない", r.a)),
            (VerbCell::Final("nakatta"), format!("{stem}{}なかった", r.a)),
            (VerbCell::Final("masu"), format!("{stem}{}ます", r.i)),
            (VerbCell::Final("mashita"), format!("{stem}{}ました", r.i)),
            (VerbCell::Final("masen"), format!("{stem}{}ません", r.i)),
            (VerbCell::Final("tai"), format!("{stem}{}たい", r.i)),
            (VerbCell::ERow, format!("{stem}{}る", r.e)),
            (VerbCell::Final("e-ta"), format!("{stem}{}た", r.e)),
            (VerbCell::Final("e-ba"), format!("{stem}{}ば", r.e)),
            (VerbCell::Final("you"), format!("{stem}{}う", r.o)),
        ]);
    }
    forms
}

/// Точные написания, которые глагол с такой словарной основой принимает.
/// Сюда входят словарная форма, прошедшая, て, отрицание, прошедшее
/// отрицание, ます/ました, вежливое отрицание, たい, потенциальная,
/// волитивная и обе условные формы (ば и たら). Нет совпадения — нет схлопывания.
pub fn verb_forms(reading: &str) -> Vec<String> {
    verb_cells(reading)
        .into_iter()
        .map(|(_, form)| form)
        .collect()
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
    fn lemma_readings_takes_every_dictionary_entry_not_only_the_first() {
        // Воспроизводит прод: словарь фуриганы загружен, у 入る два чтения.
        // Если брать только первое, тест краснеет — мутация C3 ловится.
        let dict = crate::dictionary::furigana_dict::build_furigana_dict_from_text(
            "入る|いる|0:い\n入る|はいる|0:はい\n",
        )
        .unwrap();
        let store = crate::dictionary::furigana_dict::FuriganaStore::Owned(dict);
        let readings = readings_from_store(Some(&store), "入る");
        assert_eq!(readings, vec!["いる".to_string(), "はいる".to_string()]);
        assert!(forms_from_readings(&readings, true).contains(&"はいって".to_string()));
    }

    #[test]
    fn multi_reading_lemma_covers_every_spelling() {
        let readings = vec!["いる".to_string(), "はいる".to_string()];
        let forms = forms_from_readings(&readings, true);
        for form in ["いる", "はいって", "はいった", "はいります", "はいらない"]
        {
            assert!(forms.iter().any(|f| f == form), "missing {form}");
        }
        let forms = forms_from_readings(&readings, false);
        assert!(forms.contains(&"はいる".to_string()));
        assert!(forms.contains(&"いる".to_string()));
    }

    #[test]
    fn writing_list_is_whitespace_only_by_owner_decision() {
        assert!(is_writing_list("かく 書く かいた"));
        assert!(is_writing_list("かく\u{3000}書く\u{3000}かいた"));
        assert!(is_writing_list("はな 花"));
        assert!(is_writing_list("はやい 早い"));
        assert!(is_writing_list("時々 時"));
        // Вариант А: пунктуационные списки вынесены в задачу-носитель.
        assert!(!is_writing_list("かく、書く、かいた"));
        assert!(!is_writing_list("かく, 書く, かいた"));
        assert!(!is_writing_list("かく 書く かいた。"));
        assert!(!is_writing_list("本を読むのはほんとうに楽しいです。"));
        assert!(!is_writing_list("いえいえ。気をつけて行ってきて下さいね"));
    }
}
