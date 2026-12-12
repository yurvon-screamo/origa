//! Разведение ручного ввода хираганой: форма известного глагола против
//! самостоятельной статьи (uwuwu#1795, вариант А).
//!
//! Реестр по набранной кане проверяется первым и независимо от колоды:
//! e-row-остаток существует и на пустой колоде (`まける` → «маー, 蹴る»
//! вместо 負ける). Конечные формы глагола колоды — всегда Skip, даже когда
//! набранное само является словарной статьёй (санкция владельца; полный
//! список — в теле #1795). Потенциальная форма вне реестра сохраняет
//! прежнюю ветку `is_exact_article`.

use std::sync::OnceLock;

use super::writing_forms::{VerbCell, lemma_primary_reading, verb_cells};
use crate::domain::{CreateFromTextResult, word_key};

/// Значение `provenance`, отбирающее строки в реестр `curated_pairs()`.
pub(crate) const REGISTRY_PROVENANCE: &str =
    "erow/refused-with-deck/creates-on-empty/reading-mismatch";

const PAIRS_TSV: &str = include_str!("manual_form_pairs.tsv");

/// Глагол колоды: лемма и все её чтения из того же словаря, что прод.
#[derive(Debug, Clone)]
pub struct DeckVerb {
    pub lemma: String,
    pub readings: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormClass {
    FinalForm,
    ERowPotential,
    DictionaryReading,
    Independent,
}

impl FormClass {
    pub fn as_str(self) -> &'static str {
        match self {
            FormClass::FinalForm => "final-form",
            FormClass::ERowPotential => "e-row",
            FormClass::DictionaryReading => "dictionary-reading",
            FormClass::Independent => "independent",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ManualFormDecision {
    SkipAsDuplicate,
    SkipAsKnownForm,
    CreateFromAnalysis,
    CreateArticle(String),
}

/// Строка реестра: набранная кана → словарная статья.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CuratedPair {
    pub typed_kana: String,
    pub article: String,
    /// Колонка-признак TSV: класс нативного no-dict контура.
    pub provenance: String,
}

/// Все строки файла пар: deck-word, статья X, набранная кана, уровни, класс.
pub(crate) fn parse_manual_form_pairs(content: &str) -> Vec<(String, CuratedPair)> {
    content
        .lines()
        .filter_map(|line| {
            let cols: Vec<&str> = line.split('\t').collect();
            if cols.len() < 6 {
                return None;
            }
            Some((
                cols[0].to_string(),
                CuratedPair {
                    article: cols[1].to_string(),
                    typed_kana: cols[2].to_string(),
                    provenance: cols[5].to_string(),
                },
            ))
        })
        .collect()
}

/// Строки реестра: ровно те, чей `provenance` равен `REGISTRY_PROVENANCE`
/// (8 строк / 4 ключа по правилу среза 0).
pub fn curated_pairs() -> Vec<CuratedPair> {
    static CACHE: OnceLock<Vec<CuratedPair>> = OnceLock::new();
    CACHE
        .get_or_init(|| {
            parse_manual_form_pairs(PAIRS_TSV)
                .into_iter()
                .map(|(_, pair)| pair)
                .filter(|pair| pair.provenance == REGISTRY_PROVENANCE)
                .collect()
        })
        .clone()
}

/// Клетка набранной строки относительно чтений одного глагола.
/// Приоритет в пределах одного глагола: словарное чтение, затем e-row,
/// затем конечная клетка (та же строка бывает формой разных клеток).
pub(crate) fn cell_of(typed: &str, readings: &[String]) -> Option<VerbCell> {
    let mut found: Option<VerbCell> = None;
    for reading in readings {
        for (kind, form) in verb_cells(reading) {
            if form != typed {
                continue;
            }
            match (found, kind) {
                (_, VerbCell::Dictionary) => return Some(VerbCell::Dictionary),
                (Some(VerbCell::ERow), VerbCell::Final(_)) => {},
                (Some(VerbCell::Dictionary), _) => {},
                _ => found = Some(kind),
            }
        }
    }
    found
}

/// Класс набранной строки относительно всех глаголов колоды.
/// Приоритет между глаголами: DictionaryReading > ERowPotential >
/// FinalForm — e-row с точной статьёй обязана дойти до ветки
/// `is_exact_article`, а не утонуть в конечной клетке чужого глагола.
pub fn classify_form(typed: &str, deck: &[DeckVerb]) -> FormClass {
    let typed = typed.trim();
    if typed.is_empty() {
        return FormClass::Independent;
    }
    let mut found: Option<FormClass> = None;
    for verb in deck {
        match cell_of(typed, &verb.readings) {
            Some(VerbCell::Dictionary) => return FormClass::DictionaryReading,
            Some(VerbCell::ERow) => found = Some(FormClass::ERowPotential),
            Some(VerbCell::Final(_)) if found.is_none() => {
                found = Some(FormClass::FinalForm);
            },
            Some(VerbCell::Final(_)) | None => {},
        }
    }
    found.unwrap_or(FormClass::Independent)
}

/// Набранное само является словарной статьёй: чтение карточки анализа
/// равно набранной строке (прежняя ветка `is_exact_article`).
pub fn is_exact_article(typed: &str, analysis: &CreateFromTextResult) -> bool {
    let typed = typed.trim();
    analysis
        .cards
        .iter()
        .any(|card| lemma_primary_reading(card.word().text()) == typed)
}

fn is_duplicate(typed: &str, analysis: &CreateFromTextResult, deck: &[DeckVerb]) -> bool {
    deck.iter().any(|verb| {
        verb.lemma == typed
            || analysis
                .cards
                .iter()
                .any(|card| card.word().text() == verb.lemma)
            || analysis
                .cards
                .iter()
                .any(|card| word_key(card.word().text()) == word_key(&verb.lemma))
    })
}

/// Порядок решения (uwuwu#1795): (1) реестр по набранной кане независимо
/// от колоды и анализа; (2) дубль; (3) словарное чтение или конечная
/// форма; (4) e-row: точная статья → анализ, иначе Skip (прежнее
/// `!is_exact_article && is_known_writing_form`); (5) независимая строка.
pub fn decide(
    typed: &str,
    analysis: &CreateFromTextResult,
    deck: &[DeckVerb],
    pairs: &[CuratedPair],
) -> ManualFormDecision {
    let typed = typed.trim();

    if let Some(pair) = pairs.iter().find(|pair| pair.typed_kana == typed) {
        let article_is_deck_word = deck
            .iter()
            .any(|verb| word_key(&pair.article) == word_key(&verb.lemma));
        if !article_is_deck_word {
            return ManualFormDecision::CreateArticle(pair.article.clone());
        }
    }

    if is_duplicate(typed, analysis, deck) {
        return ManualFormDecision::SkipAsDuplicate;
    }

    match classify_form(typed, deck) {
        FormClass::DictionaryReading | FormClass::FinalForm => ManualFormDecision::SkipAsKnownForm,
        FormClass::ERowPotential => {
            if is_exact_article(typed, analysis) {
                ManualFormDecision::CreateFromAnalysis
            } else {
                ManualFormDecision::SkipAsKnownForm
            }
        },
        FormClass::Independent => ManualFormDecision::CreateFromAnalysis,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{Question, VocabularyCard};
    use crate::use_cases::writing_forms::verb_forms;

    fn analysis_of(words: &[&str]) -> CreateFromTextResult {
        CreateFromTextResult {
            cards: words
                .iter()
                .map(|word| VocabularyCard::new(Question::new((*word).to_string()).unwrap()))
                .collect(),
            skipped_no_translation: Vec::new(),
        }
    }

    #[test]
    fn verb_cells_match_verb_forms() {
        // `verb_forms` строится из размеченных клеток `verb_cells`:
        // множества форм обязаны совпадать на каждом чтении.
        for reading in [
            "かく",
            "およぐ",
            "のむ",
            "あそぶ",
            "しぬ",
            "もつ",
            "つくる",
            "かう",
            "はなす",
            "うつる",
            "かえる",
            "たべる",
            "みる",
            "おきる",
            "ねる",
            "あげる",
            "する",
            "くる",
            "ねこ",
            "あい",
        ] {
            let labeled: Vec<String> = verb_cells(reading)
                .into_iter()
                .map(|(_, form)| form)
                .collect();
            let mut expected = verb_forms(reading);
            let mut actual = labeled;
            expected.sort();
            expected.dedup();
            actual.sort();
            actual.dedup();
            assert_eq!(actual, expected, "reading: {reading}");
        }
        assert!(verb_cells("").is_empty());
    }

    #[test]
    fn registry_wins_before_deck_classes() {
        let deck = vec![DeckVerb {
            lemma: "帰る".to_string(),
            readings: vec!["かえる".to_string()],
        }];
        let pairs = vec![CuratedPair {
            typed_kana: "かえって".to_string(),
            article: "却って".to_string(),
            provenance: REGISTRY_PROVENANCE.to_string(),
        }];
        let decision = decide("かえって", &analysis_of(&["却って"]), &deck, &pairs);
        assert_eq!(
            decision,
            ManualFormDecision::CreateArticle("却って".to_string())
        );
    }

    #[test]
    fn final_form_skips_even_when_article_exists() {
        let deck = vec![DeckVerb {
            lemma: "帰る".to_string(),
            readings: vec!["かえる".to_string()],
        }];
        let decision = decide("かえって", &analysis_of(&["却って"]), &deck, &[]);
        assert_eq!(decision, ManualFormDecision::SkipAsKnownForm);
    }

    #[test]
    fn classify_form_distinguishes_cells_of_a_known_verb() {
        // Arrange
        let deck = vec![DeckVerb {
            lemma: "並ぶ".to_string(),
            readings: vec!["ならぶ".to_string()],
        }];

        // Act & Assert
        assert_eq!(
            classify_form("ならぶ", &deck),
            FormClass::DictionaryReading,
            "dictionary reading of the deck verb"
        );
        assert_eq!(
            classify_form("ならべる", &deck),
            FormClass::ERowPotential,
            "potential form of the deck verb"
        );
        assert_eq!(
            classify_form("ならんだ", &deck),
            FormClass::FinalForm,
            "past form of the deck verb"
        );
        assert_eq!(
            classify_form("ねこ", &deck),
            FormClass::Independent,
            "unrelated kana is no form of the deck verb"
        );
    }

    #[test]
    fn registry_article_already_in_deck_falls_through_to_known_form_skip() {
        // Arrange — the registry article itself is already a deck word:
        // the registry must not create it a second time (X ≠ W guard).
        let deck = vec![DeckVerb {
            lemma: "負ける".to_string(),
            readings: vec!["まける".to_string()],
        }];
        let pairs = vec![CuratedPair {
            typed_kana: "まける".to_string(),
            article: "負ける".to_string(),
            provenance: REGISTRY_PROVENANCE.to_string(),
        }];

        // Act
        let decision = decide("まける", &analysis_of(&[]), &deck, &pairs);

        // Assert
        assert_eq!(decision, ManualFormDecision::SkipAsKnownForm);
    }

    #[test]
    fn registry_kana_with_surrounding_whitespace_still_creates_article() {
        // Arrange
        let pairs = curated_pairs();

        // Act
        let decision = decide(" まける ", &analysis_of(&[]), &[], &pairs);

        // Assert
        assert_eq!(
            decision,
            ManualFormDecision::CreateArticle("負ける".to_string())
        );
    }

    // Позитивная ветка точной статьи (ERow + is_exact_article → Create)
    // пинится journey-тестом exact_article_next_to_known_word_still_creates_card
    // на реальных словарях: чистая единица зависит от установленного
    // словаря фуриганы (lemma_primary_reading) и потому хрупка (tester).

    #[test]
    fn erow_typed_without_exact_article_skips_as_known_form() {
        // Arrange
        let deck = vec![DeckVerb {
            lemma: "並ぶ".to_string(),
            readings: vec!["ならぶ".to_string()],
        }];

        // Act
        let decision = decide("ならべる", &analysis_of(&["争う"]), &deck, &[]);

        // Assert
        assert_eq!(decision, ManualFormDecision::SkipAsKnownForm);
    }

    #[test]
    fn curated_pairs_selects_exactly_the_registry_rows() {
        let pairs = curated_pairs();
        let keys: Vec<&str> = pairs.iter().map(|pair| pair.typed_kana.as_str()).collect();
        assert_eq!(pairs.len(), 8, "keys: {keys:?}");
        for (kana, article) in [
            ("おれる", "折れる"),
            ("しける", "湿気る"),
            ("まける", "負ける"),
            ("いれる", "入れる"),
        ] {
            assert!(
                pairs
                    .iter()
                    .any(|pair| pair.typed_kana == kana && pair.article == article),
                "missing {kana} -> {article}"
            );
        }
    }
}
