//! Prediction of per-word import outcomes for the set-import preview.
//!
//! `CreateCardsFromAnalysisUseCase` classifies words through
//! [`VocabularyCard::from_text`] (tokenize → dictionary lemma → dictionary
//! entry) and then rejects duplicates by lemma. The preview must classify
//! through the same path: an earlier version compared raw set strings
//! against existing cards ([`User::is_word_known`]), which mispredicted
//! inflected forms and words without dictionary entries, so the summary
//! line never matched the import toast. The journey test in
//! `use_cases::tests::journeys/import_preview.rs` pins prediction ==
//! actual import outcome.
//!
//! Convergence guarantee: for the CURRENT selection, `New` predicts the
//! created bucket and `AlreadyExists` + `DuplicateInSelection` predict the
//! skipped bucket exactly. The collapse depends on the checked rows, so the
//! UI re-runs [`resolve_selection_duplicates`] on every toggle: unchecking
//! the canonical occurrence makes the remaining form the family's slot and
//! clears its `DuplicateInSelection` label.

use std::collections::{HashMap, HashSet};

use crate::dictionary::vocabulary::get_translation;
use crate::domain::{User, VocabularyCard, canonical_surface};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WordImportOutcome {
    /// The import would create a card for this word's dictionary lemma.
    New,
    /// A card with this word's dictionary lemma already exists in the
    /// user's collection.
    AlreadyExists,
    /// Another form of the same lemma appeared earlier in this selection;
    /// the import would create the lemma card from the earlier word and
    /// skip this one as a duplicate.
    DuplicateInSelection,
    /// `from_text` produced no card — the word is not a dictionary word or
    /// has no dictionary entry. The import would fail this word.
    NoDictionaryEntry,
}

#[derive(Debug, Clone)]
pub struct WordImportPreview {
    pub word: String,
    /// Outcome for the current selection: [`Self::base_outcome`] unless a
    /// checked relative of the same family takes the family's single slot.
    pub outcome: WordImportOutcome,
    /// Outcome of the word on its own: what the import would do if no other
    /// surface of its family were checked.
    pub base_outcome: WordImportOutcome,
    pub meaning: Option<String>,
    /// Dictionary lemma the word resolves to (`from_text`); `None` when the
    /// word has no card. Used by the second phase of the preview collapse.
    pub lemma: Option<String>,
}

/// Incremental variant of [`User::preview_word_imports`] for callers that
/// must yield to the browser between words (the WASM preview loop): the
/// seen-words / seen-lemmas state lives here and survives across slices.
pub struct WordImportClassifier<'a> {
    user: &'a User,
    seen_words: HashMap<String, WordImportPreview>,
}

impl<'a> WordImportClassifier<'a> {
    pub fn classify(&mut self, word: &str) -> WordImportPreview {
        let lang = self.user.native_language();

        if let Some(preview) = self.seen_words.get(word) {
            return preview.clone();
        }

        // The single source of truth for "can this word become a card":
        // the same from_text the import use case calls.
        let created = VocabularyCard::from_text(word, lang);
        let (outcome, lemma) = match created.cards.first() {
            None => (WordImportOutcome::NoDictionaryEntry, None),
            Some(card) => {
                let lemma = card.word().text().to_string();
                let outcome = if self.user.is_word_known(&lemma).is_known {
                    WordImportOutcome::AlreadyExists
                } else {
                    WordImportOutcome::New
                };
                (outcome, Some(lemma))
            },
        };
        let meaning = get_translation(word, lang)
            .or_else(|| lemma.as_deref().and_then(|l| get_translation(l, lang)));
        let preview = WordImportPreview {
            word: word.to_string(),
            outcome,
            base_outcome: outcome,
            meaning,
            lemma,
        };
        self.seen_words.insert(word.to_string(), preview.clone());
        preview
    }
}

impl User {
    pub fn word_import_classifier(&self) -> WordImportClassifier<'_> {
        WordImportClassifier {
            user: self,
            seen_words: HashMap::new(),
        }
    }

    /// Classifies `words` the same way [`crate::use_cases::
    /// CreateCardsFromAnalysisUseCase`] will process them, so the preview
    /// summary can converge with the import result toast.
    ///
    /// The import receives a `HashSet` of selected words: an exact word
    /// repeated in the input is ONE selection entry processed once (its
    /// repeat gets the first occurrence's outcome, never a duplicate
    /// label), while two DIFFERENT forms of one lemma are two entries —
    /// the first is created, the second skipped as a duplicate.
    pub fn preview_word_imports(&self, words: &[String]) -> Vec<WordImportPreview> {
        let mut classifier = self.word_import_classifier();
        let mut previews: Vec<WordImportPreview> =
            words.iter().map(|word| classifier.classify(word)).collect();
        let selected: HashSet<String> = words.iter().cloned().collect();
        resolve_selection_duplicates(&mut previews, &selected);
        previews
    }
}

/// Second phase of the preview collapse for the CURRENT selection: within one
/// checked word family the selected canonical surface is the representative
/// (a `New` or `AlreadyExists` outcome), otherwise the first checked word;
/// every other checked distinct surface of the family becomes
/// `DuplicateInSelection`, whatever the input order. Unchecked rows keep
/// their base outcome, and identical words keep one outcome — the import
/// processes one `HashSet` entry for a repeated word.
pub fn resolve_selection_duplicates(
    previews: &mut [WordImportPreview],
    selected: &HashSet<String>,
) {
    let rows: Vec<(&str, WordImportOutcome, Option<&str>)> = previews
        .iter()
        .map(|preview| {
            (
                preview.word.as_str(),
                preview.base_outcome,
                preview.lemma.as_deref(),
            )
        })
        .collect();
    let outcomes = resolve_selection_outcomes(&rows, selected);
    for (preview, outcome) in previews.iter_mut().zip(outcomes) {
        preview.outcome = outcome;
    }
}

/// Outcomes of the preview rows under `selected`, in input order.
///
/// One checked family gives one slot: the representative keeps its base
/// outcome, the other checked surfaces become `DuplicateInSelection`.
/// Unchecked rows and rows without a lemma keep their base outcome.
pub fn resolve_selection_outcomes(
    rows: &[(&str, WordImportOutcome, Option<&str>)],
    selected: &HashSet<String>,
) -> Vec<WordImportOutcome> {
    let mut family_of: Vec<Option<String>> = Vec::with_capacity(rows.len());
    let mut first_selected: HashMap<String, String> = HashMap::new();
    let mut canonical_selected: HashMap<String, String> = HashMap::new();
    for (word, _, lemma) in rows {
        let key = lemma.map(|lemma| canonical_surface(lemma).to_string());
        if let Some(key) = &key {
            if selected.contains(*word) {
                first_selected
                    .entry(key.clone())
                    .or_insert_with(|| (*word).to_string());
                // A row whose lemma is already canonical keeps the family's
                // slot: the typed canonical surface is what the batch pass
                // keeps for a table family (青い over 青). Same-lemma forms
                // (読みます/読む) have no table entry, so the first typed row
                // owns the slot — the import creates the lemma from it.
                if *lemma == Some(key.as_str()) {
                    canonical_selected
                        .entry(key.clone())
                        .or_insert_with(|| (*word).to_string());
                }
            }
        }
        family_of.push(key);
    }
    rows.iter()
        .enumerate()
        .map(|(index, (word, base, _))| {
            if !selected.contains(*word) {
                return *base;
            }
            match &family_of[index] {
                Some(key) => {
                    let chosen = canonical_selected
                        .get(key)
                        .or_else(|| first_selected.get(key));
                    match chosen {
                        Some(chosen) if chosen.as_str() != *word => {
                            WordImportOutcome::DuplicateInSelection
                        },
                        _ => *base,
                    }
                },
                None => *base,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{Card, NativeLanguage};

    fn user_with_card_for(word: &str) -> User {
        crate::test_support::init_real_dictionaries();
        let mut user = User::new(
            "tester@example.com".to_string(),
            NativeLanguage::Russian,
            None,
        );
        let card = Card::Vocabulary(
            VocabularyCard::from_known_word(word, &NativeLanguage::Russian)
                .expect("test word must have a dictionary entry"),
        );
        user.create_card(card).expect("card creation must succeed");
        user
    }

    fn user_without_cards() -> User {
        crate::test_support::init_real_dictionaries();
        User::new(
            "tester@example.com".to_string(),
            NativeLanguage::Russian,
            None,
        )
    }

    #[test]
    fn inflected_form_with_existing_lemma_card_is_already_exists() {
        crate::corpus::real_dictionaries_or_skip!();
        let user = user_with_card_for("食べる");

        let previews = user.preview_word_imports(&["食べました".to_string()]);

        assert_eq!(previews[0].outcome, WordImportOutcome::AlreadyExists);
    }

    #[test]
    fn dictionary_word_without_existing_card_is_new() {
        crate::corpus::real_dictionaries_or_skip!();
        let user = user_without_cards();

        let previews = user.preview_word_imports(&["ねこ".to_string()]);

        assert_eq!(previews[0].outcome, WordImportOutcome::New);
    }

    #[test]
    fn non_vocabulary_word_is_no_dictionary_entry() {
        crate::corpus::real_dictionaries_or_skip!();
        let user = user_without_cards();

        let previews = user.preview_word_imports(&["は".to_string()]);

        assert_eq!(previews[0].outcome, WordImportOutcome::NoDictionaryEntry);
    }

    #[test]
    fn second_form_of_same_new_lemma_is_duplicate_in_selection() {
        crate::corpus::real_dictionaries_or_skip!();
        let user = user_without_cards();

        let previews = user.preview_word_imports(&["読みます".to_string(), "読む".to_string()]);

        assert_eq!(previews[0].outcome, WordImportOutcome::New);
        assert_eq!(previews[1].outcome, WordImportOutcome::DuplicateInSelection);
    }

    #[test]
    fn iform_pair_in_reverse_order_labels_the_canonical_as_representative() {
        crate::corpus::real_dictionaries_or_skip!();
        let user = user_without_cards();
        let previews = user.preview_word_imports(&["青い".to_string(), "青".to_string()]);
        assert_eq!(previews[0].outcome, WordImportOutcome::New);
        assert_eq!(previews[1].outcome, WordImportOutcome::DuplicateInSelection);
    }

    #[test]
    fn existing_family_keeps_the_canonical_as_already_exists() {
        crate::corpus::real_dictionaries_or_skip!();
        let user = user_with_card_for("青い");
        let previews = user.preview_word_imports(&["青".to_string(), "青い".to_string()]);
        assert_eq!(previews[0].outcome, WordImportOutcome::DuplicateInSelection);
        assert_eq!(previews[1].outcome, WordImportOutcome::AlreadyExists);
    }

    /// The collapse follows the selection: unchecking the い-form frees the
    /// base — it will be imported as typed, so it is `New`, not a duplicate.
    #[test]
    fn unchecking_the_iform_makes_the_base_new() {
        crate::corpus::real_dictionaries_or_skip!();
        let user = user_without_cards();
        let mut previews = user.preview_word_imports(&["青".to_string(), "青い".to_string()]);
        let selected: HashSet<String> = ["青".to_string()].into_iter().collect();

        resolve_selection_duplicates(&mut previews, &selected);

        assert_eq!(previews[0].outcome, WordImportOutcome::New);
        assert_eq!(previews[0].base_outcome, WordImportOutcome::New);
    }

    /// The mirror case: unchecking the canonical spelling leaves the い-form
    /// as the family's slot and clears its duplicate label.
    #[test]
    fn unchecking_the_canonical_keeps_the_variant_as_its_slot() {
        crate::corpus::real_dictionaries_or_skip!();
        let user = user_without_cards();
        let mut previews = user.preview_word_imports(&["青".to_string(), "青い".to_string()]);
        assert_eq!(previews[0].outcome, WordImportOutcome::DuplicateInSelection);
        let selected: HashSet<String> = ["青い".to_string()].into_iter().collect();

        resolve_selection_duplicates(&mut previews, &selected);

        assert_eq!(previews[1].outcome, WordImportOutcome::New);
    }

    /// `DuplicateInSelection` is a selection fact, not a word fact: the base
    /// outcome of every row stays the standalone classification.
    #[test]
    fn collapsed_rows_keep_their_base_outcome() {
        crate::corpus::real_dictionaries_or_skip!();
        let user = user_without_cards();
        let previews = user.preview_word_imports(&["青".to_string(), "青い".to_string()]);

        assert_eq!(previews[0].outcome, WordImportOutcome::DuplicateInSelection);
        assert_eq!(previews[0].base_outcome, WordImportOutcome::New);
        assert_eq!(previews[1].base_outcome, WordImportOutcome::New);
    }

    #[test]
    fn exact_word_repeat_repeats_the_first_outcome_instead_of_duplicate() {
        crate::corpus::real_dictionaries_or_skip!();
        let user = user_without_cards();

        let previews = user.preview_word_imports(&["ねこ".to_string(), "ねこ".to_string()]);

        assert_eq!(previews[0].outcome, WordImportOutcome::New);
        assert_eq!(
            previews[1].outcome,
            WordImportOutcome::New,
            "the import processes one HashSet entry for the repeated word"
        );
    }

    #[test]
    fn repeated_word_keeps_the_lemma_meaning_fallback() {
        crate::corpus::real_dictionaries_or_skip!();
        let user = user_without_cards();

        let previews = user.preview_word_imports(&["読みます".to_string(), "読みます".to_string()]);

        assert!(previews[1].meaning.is_some());
        assert_eq!(
            previews[0].meaning, previews[1].meaning,
            "a repeat must return the same cached preview, not lose the meaning"
        );
    }

    #[test]
    fn multi_token_word_is_classified_by_its_first_card_like_the_import() {
        crate::corpus::real_dictionaries_or_skip!();
        let user = user_without_cards();

        let previews = user.preview_word_imports(&["本を読む".to_string()]);

        assert_eq!(previews[0].outcome, WordImportOutcome::New);
    }

    #[test]
    fn meaning_falls_back_to_the_lemma_translation_for_inflected_forms() {
        crate::corpus::real_dictionaries_or_skip!();
        let user = user_without_cards();

        let previews = user.preview_word_imports(&["読みます".to_string()]);

        assert!(
            previews[0].meaning.is_some(),
            "an inflected form must still show a meaning via its lemma"
        );
    }
}
