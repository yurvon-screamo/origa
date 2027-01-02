//! Bulk-import dedup index: exact surface keys plus word-family
//! keys, maintained only while a bulk import batch is active
//! (uwuwu#1865).

use std::collections::HashSet;

use super::{Card, ImportDedupKey, word_key};

/// Dedup index maintained while a bulk import is active. Exact keys reject
/// identical surfaces; word keys reject any member of a family whose card is
/// already indexed, canonical spelling included (uwuwu#1865). One checked
/// family is one card on every creation path.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(super) struct ImportDedupIndex {
    pub(super) exact: HashSet<ImportDedupKey>,
    pub(super) word_keys: HashSet<String>,
}

impl ImportDedupIndex {
    pub(super) fn from_cards<'a>(cards: impl Iterator<Item = &'a Card>) -> Self {
        let mut index = Self::default();
        for card in cards {
            index.insert(card);
        }
        index
    }

    pub(super) fn insert(&mut self, card: &Card) {
        self.exact.insert(ImportDedupKey::new(card));
        if let Card::Vocabulary(vocab) = card {
            self.word_keys
                .insert(word_key(vocab.word().text()).as_str().to_string());
        }
    }

    pub(super) fn remove(&mut self, card: &Card) {
        self.exact.remove(&ImportDedupKey::new(card));
        if let Card::Vocabulary(vocab) = card {
            self.word_keys
                .remove(word_key(vocab.word().text()).as_str());
        }
    }

    /// One checked family is one card: a member is rejected when any card
    /// of the same key is already indexed, whichever spelling it carries.
    pub(super) fn rejects(&self, card: &Card) -> bool {
        if self.exact.contains(&ImportDedupKey::new(card)) {
            return true;
        }
        if let Card::Vocabulary(vocab) = card {
            let key = word_key(vocab.word().text());
            if self.word_keys.contains(key.as_str()) {
                return true;
            }
        }
        false
    }
}
