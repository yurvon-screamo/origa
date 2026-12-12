//! Two-phase identity collapse of an analyzed selection (uwuwu#1865).
//!
//! The analyzer yields one row per typed surface; the preview must mark the
//! second member of a checked family as a selection duplicate. The decision
//! needs the whole selection, so it runs after the rows are collected, not
//! while streaming tokens. The function lives in its own file: the analyzer
//! module already sits over the qlty budget, and the merge module set the
//! same precedent (`word_identity_merge.rs`).

use std::collections::HashMap;

use crate::domain::canonical_surface;
use crate::use_cases::AnalyzedWord;

/// Marks every row of a family except its representative as a duplicate.
///
/// The representative is the canonical surface when it is part of the
/// input, otherwise the first typed row of the family. A lone surface is
/// its own representative, so nothing is marked. Counter rows take no
/// part: the suffix 人 and the word 人 are different cards.
pub(crate) fn mark_selection_duplicates(words: &mut [AnalyzedWord]) {
    let mut first_index: HashMap<String, usize> = HashMap::new();
    let mut canonical_index: HashMap<String, usize> = HashMap::new();
    for (index, word) in words.iter().enumerate() {
        if word.is_counter {
            continue;
        }
        let key = canonical_surface(&word.base_form).to_string();
        first_index.entry(key.clone()).or_insert(index);
        if key == word.base_form {
            canonical_index.insert(key, index);
        }
    }
    for (index, word) in words.iter_mut().enumerate() {
        if word.is_counter {
            continue;
        }
        let key = canonical_surface(&word.base_form).to_string();
        let representative = canonical_index
            .get(&key)
            .copied()
            .or_else(|| first_index.get(&key).copied());
        word.duplicate_in_selection = representative != Some(index);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::PartOfSpeech;

    fn analyzed_word(base: &str, is_counter: bool) -> AnalyzedWord {
        AnalyzedWord {
            base_form: base.to_string(),
            reading: String::new(),
            part_of_speech: PartOfSpeech::Noun,
            is_known: false,
            meaning: None,
            is_counter,
            duplicate_in_selection: false,
        }
    }

    /// Пара «основа + い-форма» в одном вводе: представитель — канон, даже
    /// когда основа набрана первой.
    #[test]
    fn selection_marks_the_base_form_as_a_duplicate_of_its_iform() {
        let mut words = vec![analyzed_word("青", false), analyzed_word("青い", false)];
        mark_selection_duplicates(&mut words);
        assert!(words[0].duplicate_in_selection, "base yields to 青い");
        assert!(!words[1].duplicate_in_selection);
    }

    /// Одиночная основа остаётся собой: схлопывать некуда.
    #[test]
    fn selection_keeps_a_lone_base_form() {
        let mut words = vec![analyzed_word("高", false)];
        mark_selection_duplicates(&mut words);
        assert!(!words[0].duplicate_in_selection);
    }

    /// Два варианта без канона в вводе: представитель — первая по вводу
    /// строка семьи (たべました и 食べました — оба варианты 食べる).
    #[test]
    fn selection_keeps_the_first_typed_variant_when_the_canonical_is_absent() {
        let mut words = vec![
            analyzed_word("たべました", false),
            analyzed_word("食べました", false),
        ];
        mark_selection_duplicates(&mut words);
        assert!(!words[0].duplicate_in_selection, "the first typed row wins");
        assert!(words[1].duplicate_in_selection);
    }

    /// Счётная строка суффикса не входит в проход: суффикс 人 и слово 人
    /// живут разными картами.
    #[test]
    fn selection_does_not_mark_a_counter_row_from_a_vocabulary_family() {
        let mut words = vec![analyzed_word("人", false), analyzed_word("人", true)];
        mark_selection_duplicates(&mut words);
        assert!(!words[0].duplicate_in_selection);
        assert!(!words[1].duplicate_in_selection, "counter rows stay out");
    }
}
