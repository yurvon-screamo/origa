//! Part of `analyze_text_for_cards.rs`, extracted without behavior change (uwuwu#3493).

use super::*;

impl AnalyzedWord {
    /// Может ли кандидат стать новой картой (uwuwu#3102, пункт 8 аудита):
    /// слово неизвестно, у него есть значение, и строка не является дублем
    /// другой формы того же слова в вводе.
    pub fn is_addable(&self) -> bool {
        !self.is_known && self.meaning.is_some() && !self.duplicate_in_selection
    }
}
pub(crate) fn variant_indices(tokens: &[TokenInfo], anchors: &[WritingAnchor]) -> Vec<usize> {
    let mut covered = std::collections::HashSet::new();
    for anchor in anchors {
        for start in 0..tokens.len() {
            if let Some(end) = matched_run_end(tokens, start, &anchor.forms) {
                covered.extend(start..=end);
            }
        }
    }
    let mut indices: Vec<usize> = covered.into_iter().collect();
    indices.sort_unstable();
    indices
}
