//! Checked word identity key for historical decks (uwuwu#1759).
//!
//! The key is a frozen alias table generated from the canonical corpus. It
//! does not tokenize at runtime: re-tokenizing a stored word is not
//! idempotent and renames independent dictionary articles (ADR-039, #1463).
//! A surface absent from the table is its own key.

pub use super::word_identity_aliases::{WORD_ALIASES, WORD_CANDIDATES};

use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::OnceLock;

static ALIAS_INDEX: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();

/// Canonical identity of a word surface. `as_str()` is the group key.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct WordKey<'a>(Cow<'a, str>);

impl<'a> WordKey<'a> {
    /// True when the surface is already the canonical spelling of this key.
    pub fn is_canonical_surface(&self, surface: &str) -> bool {
        surface == self.as_str()
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Pure O(1) table lookup. No I/O, no tokenizer, no corpus access.
/// Alias hits borrow the frozen table; unknown surfaces own their text.
pub fn word_key(text: &str) -> WordKey<'_> {
    let index = ALIAS_INDEX.get_or_init(|| WORD_ALIASES.iter().copied().collect());
    match index.get(text) {
        Some(canonical) => WordKey(Cow::Borrowed(canonical)),
        None => WordKey(Cow::Borrowed(text)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_is_idempotent_for_every_alias() {
        for (variant, canonical) in WORD_ALIASES {
            assert!(
                word_key(canonical).as_str() == *canonical,
                "canonical {canonical} must be a fixed point"
            );
            assert!(
                word_key(variant) == word_key(canonical),
                "{variant} must resolve to {canonical}"
            );
        }
    }

    #[rstest::rstest]
    #[case("祭り", "祭")]
    #[case("案ずる", "案じる")]
    #[case("たべる", "食べる")]
    #[case("たべました", "食べる")]
    #[case("ご朱印", "御朱印")]
    fn alias_pair_resolves_to_the_canonical_word(#[case] variant: &str, #[case] canonical: &str) {
        assert_eq!(word_key(variant).as_str(), canonical);
        assert!(word_key(canonical).is_canonical_surface(canonical));
    }

    #[rstest::rstest]
    #[case("見る", "見える")]
    #[case("止める", "止む")]
    #[case("する", "為る")]
    #[case("切れ", "切る")]
    #[case("喩え", "例え")]
    #[case("為る", "成る")]
    #[case("お酌", "酌")]
    fn independent_articles_keep_distinct_keys(#[case] left: &str, #[case] right: &str) {
        assert_ne!(word_key(left), word_key(right));
    }

    #[test]
    fn unknown_surface_is_its_own_key() {
        assert_eq!(
            word_key("categorized-unknown").as_str(),
            "categorized-unknown"
        );
        assert!(!WORD_CANDIDATES.is_empty());
        assert!(!WORD_ALIASES.is_empty());
    }
}
