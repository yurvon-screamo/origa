//! Checked word identity key for historical decks (uwuwu#1759).
//!
//! The key is a frozen alias table generated from the canonical corpus. It
//! does not tokenize at runtime: re-tokenizing a stored word is not
//! idempotent and renames independent dictionary articles (ADR-039, #1463).
//! A surface absent from the table is its own key.

pub use super::word_identity_aliases::{WORD_ALIASES, WORD_CANDIDATES};

use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

static ALIAS_INDEX: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
/// Canonical spelling → its variants. Built once from the frozen table:
/// the progress pass asks this per vocabulary card, and a linear scan of
/// 240 rows on every card does not fit the startup budget on WASM.
static VARIANT_INDEX: OnceLock<HashMap<&'static str, Vec<&'static str>>> = OnceLock::new();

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

/// Canonical spelling of `text`, borrowed either from the frozen table or
/// from the input. Same lookup as [`word_key`], without the wrapper.
pub fn canonical_surface(text: &str) -> &str {
    let index = ALIAS_INDEX.get_or_init(|| WORD_ALIASES.iter().copied().collect());
    index.get(text).copied().unwrap_or(text)
}

/// Variants that resolve to `canonical` in the frozen table. The canonical
/// spelling itself is not repeated. Reverse index over the frozen table, no
/// I/O; built once.
pub fn variants_of(canonical: &str) -> impl Iterator<Item = &'static str> {
    let index = VARIANT_INDEX.get_or_init(|| {
        let mut map: HashMap<&'static str, Vec<&'static str>> = HashMap::new();
        for (variant, target) in WORD_ALIASES {
            if variant != target {
                map.entry(*target).or_default().push(*variant);
            }
        }
        map
    });
    index.get(canonical).into_iter().flatten().copied()
}

/// Batch-level collapse straight from the frozen table: a surface stays
/// only when the canonical spelling of its family is not part of the same
/// batch. A lone base form is kept as typed — nothing to collapse into.
pub fn keeps_in_batch(surface: &str, batch: &HashSet<String>) -> bool {
    let key = canonical_surface(surface);
    key == surface || !batch.contains(key)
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

    #[test]
    fn variants_of_lists_the_family_members_of_a_canonical() {
        let variants: Vec<&str> = variants_of("青い").collect();
        assert!(variants.contains(&"青"), "base form of the い-form canon");
        assert!(!variants.contains(&"青い"), "canonical is not repeated");
        assert!(variants_of("categorized-unknown").next().is_none());
    }

    #[test]
    fn batch_keeps_only_the_canonical_when_both_forms_are_present() {
        let batch: HashSet<String> = ["青", "青い"].into_iter().map(str::to_string).collect();
        assert!(
            !keeps_in_batch("青", &batch),
            "base yields to the canonical"
        );
        assert!(keeps_in_batch("青い", &batch));
    }

    #[test]
    fn batch_keeps_a_lone_base_form_as_typed() {
        let batch: HashSet<String> = ["青"].into_iter().map(str::to_string).collect();
        assert!(keeps_in_batch("青", &batch));
        assert!(keeps_in_batch("高", &batch));
    }
}
