use std::collections::HashMap;
use std::collections::HashSet;
use std::hash::{Hash, Hasher};

use tracing::info;
use ulid::Ulid;

use crate::dictionary::grammar::{get_all_rule_ids, is_grammar_loaded};
use crate::dictionary::phrase::{
    get_all_index_ids, get_index_entry, get_phrases_by_token, is_phrases_loaded,
};
use crate::domain::{Card, OrigaError, PhraseCard, StudyCard};
use crate::traits::UserRepository;
#[allow(unused_imports, wildcard_imports)]
use self::part_a::*;
#[allow(unused_imports, wildcard_imports)]
pub use self::part_b::*;
#[allow(unused_imports, wildcard_imports)]
pub use self::part_c::*;
#[allow(unused_imports)]
mod part_c;

#[allow(unused_imports)]
mod part_b;

#[allow(unused_imports)]
mod part_a;


#[derive(Clone)]
pub struct SeedReadyPhrasesUseCase<'a, R: UserRepository> {
    repository: &'a R,
}


fn compute_combined_hash(known_words: &HashSet<String>, known_grammar: &HashSet<Ulid>) -> u32 {
    use std::collections::hash_map::DefaultHasher;

    let mut hasher = DefaultHasher::new();

    let mut words: Vec<&String> = known_words.iter().collect();
    words.sort();
    for word in &words {
        word.hash(&mut hasher);
    }

    let mut rules: Vec<&Ulid> = known_grammar.iter().collect();
    rules.sort();
    for rule in &rules {
        rule.hash(&mut hasher);
    }

    hasher.finish() as u32
}

fn collect_existing_phrase_ids(study_cards: &HashMap<Ulid, StudyCard>) -> HashSet<Ulid> {
    study_cards
        .values()
        .filter_map(|sc| {
            if let Card::Phrase(phrase_card) = sc.card() {
                Some(*phrase_card.phrase_id())
            } else {
                None
            }
        })
        .collect()
}



#[cfg(test)]
mod tests {
    use super::*;
    use crate::dictionary::grammar::{GrammarData, init_grammar};
    use crate::dictionary::phrase::init_phrase_index;
    use crate::domain::{GrammarRuleCard, NativeLanguage, PhraseCard, User, VocabularyCard};
    use std::sync::{Once, OnceLock};

    static INIT: Once = Once::new();

    fn ensure_grammar_loaded() {
        INIT.call_once(|| {
            if is_grammar_loaded() {
                return;
            }

            let grammar_path = crate::corpus::cdn_dir()
                .join("grammar")
                .join("grammar_v3.json");
            if crate::corpus::corpus_absent(&grammar_path, "grammar rules") {
                return;
            }

            let grammar_json = std::fs::read_to_string(&grammar_path)
                .expect("grammar_v3.json exists (probed above)");

            let grammar_data = GrammarData { grammar_json };
            init_grammar(grammar_data).expect("Failed to init grammar rules");
        });
    }

    // Phrase index is a process-wide `OnceLock`; it can only be initialized once.
    // To remain compatible with `journeys/phrase.rs` (which may have already
    // initialized it under the same test binary), we reuse the exact same test
    // fixture (same ULIDs) so the assertions hold regardless of who wins the
    // initialization race.
    static PHRASE_INIT: OnceLock<()> = OnceLock::new();

    // Phrase without grammar rules — `g` field absent.
    fn phrase_id_without_grammar() -> Ulid {
        Ulid::from_string("01KPJ5S3N1DRFFD236Z4EZ03HJ").expect("valid ULID")
    }

    // Phrase referencing a single grammar rule. Eligibility depends on the
    // user's known set — same fixture is reused for "removed when unknown"
    // and "kept when known" tests, so the name describes the data shape only.
    fn phrase_id_with_single_grammar_rule() -> Ulid {
        Ulid::from_string("01KPJ5S3N1DRFFD236Z4EZ03HK").expect("valid ULID")
    }

    fn grammar_rule_id_for_bye() -> Ulid {
        Ulid::from_string("01KJ9AVWBGC2BT0DMFPDYYFEWB").expect("valid ULID")
    }

    fn ensure_phrases_loaded() {
        PHRASE_INIT.get_or_init(|| {
            if is_phrases_loaded() {
                return;
            }
            let index_json = r#"{"v":1,"h":"test","total":8,"phrases":[
                {"i":"01KPJ5S3N1DRFFD236Z4EZ03HJ","t":["test","hello"],"c":0},
                {"i":"01KPJ5S3N1DRFFD236Z4EZ03HK","t":["test","bye"],"c":0,"g":["01KJ9AVWBGC2BT0DMFPDYYFEWB"]},
                {"i":"01KPJ5S3N1DRFFD236Z4EZ03HN","t":["test","morning"],"c":0,"g":["01KJ9AVWBGC2BT0DMFPDYYFEWB","01G00000000000000024000000"]},
                {"i":"01KPJ5S3N1DRFFD236Z4EZ03HM","t":["test","thanks"],"c":0},
                {"i":"01KPJ5S3N1DRFFD236Z4EZ03HP","t":["test","は"],"c":0},
                {"i":"01KPJ5S3N1DRFFD236Z4EZ03HQ","t":["hello","extra1"],"c":0},
                {"i":"01KPJ5S3N1DRFFD236Z4EZ03HR","t":["hello","extra2"],"c":0},
                {"i":"01KPJ5S3N1DRFFD236Z4EZ03HS","t":["alpha","beta"],"c":0}
            ]}"#;
            init_phrase_index(index_json).expect("Failed to init phrase index");
        });
    }

    fn create_test_user() -> User {
        User::new(
            "test@example.com".to_string(),
            NativeLanguage::Russian,
            None,
        )
    }

    fn get_first_rule_id() -> Ulid {
        Ulid::from_string("01KJ9AVWBGC2BT0DMFPDYYFEWB").expect("Invalid ULID")
    }

    #[test]
    fn remove_orphaned_grammar_cards_returns_zero_when_no_orphaned_cards() {
        ensure_grammar_loaded();
        if !is_grammar_loaded() {
            return; // corpus absent (marker emitted) — grammar asserts need it
        }
        let mut user = create_test_user();
        let valid_rule_id = get_first_rule_id();
        user.create_card(Card::Grammar(GrammarRuleCard::new_test_with_id(
            valid_rule_id,
        )))
        .unwrap();

        let removed = remove_orphaned_grammar_cards(&mut user);

        assert_eq!(removed, 0);
        assert_eq!(user.knowledge_set().study_cards().len(), 1);
    }

    #[test]
    fn remove_orphaned_grammar_cards_removes_cards_with_nonexistent_rule_ids() {
        ensure_grammar_loaded();
        if !is_grammar_loaded() {
            return; // corpus absent (marker emitted) — grammar asserts need it
        }
        let mut user = create_test_user();

        let valid_rule_id = get_first_rule_id();
        let orphan_rule_id = Ulid::new();

        user.create_card(Card::Grammar(GrammarRuleCard::new_test_with_id(
            valid_rule_id,
        )))
        .unwrap();
        user.create_card(Card::Grammar(GrammarRuleCard::new_test_with_id(
            orphan_rule_id,
        )))
        .unwrap();

        assert_eq!(user.knowledge_set().study_cards().len(), 2);

        let removed = remove_orphaned_grammar_cards(&mut user);

        assert_eq!(removed, 1);
        assert_eq!(user.knowledge_set().study_cards().len(), 1);

        let remaining_card = user.knowledge_set().study_cards().values().next().unwrap();
        if let Card::Grammar(grammar_card) = remaining_card.card() {
            assert_eq!(*grammar_card.rule_id(), valid_rule_id);
        } else {
            panic!("Expected grammar card");
        }
    }

    #[test]
    fn remove_orphaned_grammar_cards_returns_zero_when_grammar_not_loaded() {
        let mut user = create_test_user();
        let orphan_rule_id = Ulid::new();
        user.create_card(Card::Grammar(GrammarRuleCard::new_test_with_id(
            orphan_rule_id,
        )))
        .unwrap();

        // This test may run before or after grammar is loaded.
        // If grammar is already loaded, the card would be orphaned.
        // The key behavior being tested: function does not panic.
        let removed = remove_orphaned_grammar_cards(&mut user);

        if !is_grammar_loaded() {
            assert_eq!(removed, 0);
            assert_eq!(user.knowledge_set().study_cards().len(), 1);
        }
        // If grammar IS loaded (from another test), the card would be orphaned.
        // We don't assert in that case since it's environment-dependent.
    }

    #[test]
    fn remove_orphaned_grammar_cards_ignores_non_grammar_cards() {
        ensure_grammar_loaded();
        if !is_grammar_loaded() {
            return; // corpus absent (marker emitted) — grammar asserts need it
        }
        let mut user = create_test_user();
        let orphan_rule_id = Ulid::new();

        user.create_card(Card::Grammar(GrammarRuleCard::new_test_with_id(
            orphan_rule_id,
        )))
        .unwrap();
        user.create_card(Card::Phrase(PhraseCard::new(Ulid::new())))
            .unwrap();

        let removed = remove_orphaned_grammar_cards(&mut user);

        assert_eq!(removed, 1);

        let remaining = user.knowledge_set().study_cards();
        assert_eq!(remaining.len(), 1);
        assert!(
            remaining
                .values()
                .any(|sc| matches!(sc.card(), Card::Phrase(_)))
        );
    }

    fn add_known_grammar_card(user: &mut User, rule_id: Ulid) {
        let study_card = user
            .create_card(Card::Grammar(GrammarRuleCard::new_test_with_id(rule_id)))
            .expect("Failed to create grammar card");
        user.knowledge_set_mut()
            .mark_card_as_known(*study_card.card_id())
            .expect("Failed to mark grammar card as known");
    }

    fn study_cards_contains_phrase(user: &User, phrase_id: Ulid) -> bool {
        user.knowledge_set()
            .study_cards()
            .values()
            .any(|sc| matches!(sc.card(), Card::Phrase(p) if *p.phrase_id() == phrase_id))
    }

    #[test]
    fn remove_orphaned_phrase_cards_removes_grammar_ineligible() {
        ensure_phrases_loaded();

        let mut user = create_test_user();
        // User has NO grammar cards — the rule referenced by this phrase is unknown.
        user.create_card(Card::Phrase(PhraseCard::new(
            phrase_id_with_single_grammar_rule(),
        )))
        .unwrap();

        let removed = remove_orphaned_phrase_cards(&mut user);

        assert_eq!(
            removed, 1,
            "Phrase card with unknown grammar rule must be removed"
        );
        assert!(
            !study_cards_contains_phrase(&user, phrase_id_with_single_grammar_rule()),
            "Grammar-ineligible phrase card must no longer be present"
        );
    }

    #[test]
    fn remove_orphaned_phrase_cards_keeps_grammar_eligible() {
        ensure_phrases_loaded();

        let mut user = create_test_user();
        // User knows the grammar rule referenced by the phrase.
        add_known_grammar_card(&mut user, grammar_rule_id_for_bye());
        user.create_card(Card::Phrase(PhraseCard::new(
            phrase_id_with_single_grammar_rule(),
        )))
        .unwrap();

        let removed = remove_orphaned_phrase_cards(&mut user);

        assert_eq!(removed, 0, "Grammar-eligible phrase card must be kept");
        assert!(
            study_cards_contains_phrase(&user, phrase_id_with_single_grammar_rule()),
            "Phrase card with all-known grammar must remain"
        );
    }

    #[test]
    fn remove_orphaned_phrase_cards_keeps_phrases_without_grammar_rules() {
        ensure_phrases_loaded();

        let mut user = create_test_user();
        // Phrase has `g: []` (absent) — vacuously grammar-eligible.
        user.create_card(Card::Phrase(PhraseCard::new(phrase_id_without_grammar())))
            .unwrap();

        let removed = remove_orphaned_phrase_cards(&mut user);

        assert_eq!(removed, 0, "Phrase with no grammar rules must be kept");
        assert!(
            study_cards_contains_phrase(&user, phrase_id_without_grammar()),
            "Phrase card without grammar rules must remain"
        );
    }

    #[test]
    fn remove_orphaned_phrase_cards_removes_stale_phrase_id() {
        ensure_phrases_loaded();

        let mut user = create_test_user();
        let stale_phrase_id = Ulid::new();
        user.create_card(Card::Phrase(PhraseCard::new(stale_phrase_id)))
            .unwrap();

        let removed = remove_orphaned_phrase_cards(&mut user);

        assert_eq!(
            removed, 1,
            "Phrase card with unknown phrase_id must be removed"
        );
        assert!(
            !study_cards_contains_phrase(&user, stale_phrase_id),
            "Stale phrase card must no longer be present"
        );
    }

    #[test]
    fn remove_orphaned_phrase_cards_returns_zero_when_phrases_not_loaded() {
        // The phrase index is a process-wide `OnceLock`; other tests in the
        // same binary (e.g. `journeys::phrase`) may initialize it concurrently.
        // The only behavior we can deterministically verify without serializing
        // is that the function does not panic. State-dependent assertions only
        // apply when the index is still unloaded AFTER the call — mirroring
        // the contract of `remove_orphaned_grammar_cards_returns_zero_when_grammar_not_loaded`.
        let mut user = create_test_user();
        user.create_card(Card::Phrase(PhraseCard::new(Ulid::new())))
            .unwrap();

        let removed = remove_orphaned_phrase_cards(&mut user);

        if !is_phrases_loaded() {
            assert_eq!(removed, 0);
            assert_eq!(user.knowledge_set().study_cards().len(), 1);
        }
    }

    #[test]
    fn collect_known_grammar_rules_returns_empty_for_no_grammar_cards() {
        let mut user = create_test_user();
        user.create_card(Card::Vocabulary(crate::domain::VocabularyCard::new(
            crate::domain::value_objects::Question::new("test".to_string()).unwrap(),
        )))
        .unwrap();

        let study_cards = user.knowledge_set().study_cards();
        let result = collect_known_grammar_rules(study_cards);

        assert!(result.is_empty());
    }

    #[test]
    fn collect_known_grammar_rules_returns_ids_for_known_grammar_cards() {
        let mut user = create_test_user();
        let rule_id = Ulid::new();
        let study_card = user
            .create_card(Card::Grammar(GrammarRuleCard::new_test_with_id(rule_id)))
            .unwrap();
        user.knowledge_set_mut()
            .mark_card_as_known(*study_card.card_id())
            .unwrap();

        let study_cards = user.knowledge_set().study_cards();
        let result = collect_known_grammar_rules(study_cards);

        assert_eq!(result.len(), 1);
        assert!(result.contains(&rule_id));
    }

    #[test]
    fn collect_known_grammar_rules_excludes_unknown_grammar_cards() {
        let mut user = create_test_user();
        let rule_id = Ulid::new();
        user.create_card(Card::Grammar(GrammarRuleCard::new_test_with_id(rule_id)))
            .unwrap();

        let study_cards = user.knowledge_set().study_cards();
        let result = collect_known_grammar_rules(study_cards);

        assert!(
            result.is_empty(),
            "New (not-yet-known) grammar cards should be excluded"
        );
    }

    #[test]
    fn compute_combined_hash_differs_when_grammar_changes() {
        let words: HashSet<String> = ["hello".to_string(), "test".to_string()]
            .into_iter()
            .collect();

        let grammar_empty: HashSet<Ulid> = HashSet::new();
        let grammar_with_rule: HashSet<Ulid> = [Ulid::new()].into_iter().collect();

        let hash_empty = compute_combined_hash(&words, &grammar_empty);
        let hash_with_rule = compute_combined_hash(&words, &grammar_with_rule);

        assert_ne!(
            hash_empty, hash_with_rule,
            "Hash should change when grammar rules are added"
        );
    }

    #[test]
    fn compute_combined_hash_same_for_identical_inputs() {
        let words: HashSet<String> = ["hello".to_string()].into_iter().collect();
        let rules: HashSet<Ulid> = [Ulid::from_string("01KPG000000000000000000001").unwrap()]
            .into_iter()
            .collect();

        let hash1 = compute_combined_hash(&words, &rules);
        let hash2 = compute_combined_hash(&words, &rules);

        assert_eq!(hash1, hash2);
    }

    #[test]
    fn compute_combined_hash_differs_from_words_only_hash() {
        let words: HashSet<String> = ["hello".to_string()].into_iter().collect();
        let rules: HashSet<Ulid> = [Ulid::new()].into_iter().collect();

        let hash_words_only = compute_combined_hash(&words, &HashSet::new());
        let hash_with_grammar = compute_combined_hash(&words, &rules);

        assert_ne!(
            hash_words_only, hash_with_grammar,
            "Combined hash should differ from words-only hash"
        );
    }

    #[test]
    fn classify_orphaned_phrases_not_in_index_is_permanent() {
        let unknown_id = Ulid::new();
        let (permanent, transient) = classify_orphaned_phrases(&[unknown_id]);
        assert!(permanent.contains(&unknown_id));
        assert!(transient.is_empty());
    }

    #[test]
    fn classify_orphaned_phrases_empty_input() {
        let (permanent, transient) = classify_orphaned_phrases(&[]);
        assert!(permanent.is_empty());
        assert!(transient.is_empty());
    }

    #[test]
    fn delete_phrase_cards_by_phrase_ids_removes_matching() {
        let mut user = create_test_user();
        let phrase_id_1 = Ulid::new();
        let phrase_id_2 = Ulid::new();

        user.create_card(Card::Phrase(PhraseCard::new(phrase_id_1)))
            .unwrap();
        user.create_card(Card::Phrase(PhraseCard::new(phrase_id_2)))
            .unwrap();
        user.create_card(Card::Vocabulary(VocabularyCard::new(
            crate::domain::value_objects::Question::new("test".to_string()).unwrap(),
        )))
        .unwrap();

        let to_delete: HashSet<Ulid> = [phrase_id_1].into_iter().collect();
        let deleted = delete_phrase_cards_by_phrase_ids(&mut user, &to_delete);

        assert_eq!(deleted, 1);
        assert_eq!(user.knowledge_set().study_cards().len(), 2);
        assert!(
            user.knowledge_set().study_cards().values().any(|sc| {
                matches!(sc.card(), Card::Phrase(pc) if *pc.phrase_id() == phrase_id_2)
            })
        );
    }

    #[test]
    fn delete_phrase_cards_by_phrase_ids_no_match() {
        let mut user = create_test_user();
        let phrase_id = Ulid::new();
        user.create_card(Card::Phrase(PhraseCard::new(phrase_id)))
            .unwrap();

        let to_delete: HashSet<Ulid> = [Ulid::new()].into_iter().collect();
        let deleted = delete_phrase_cards_by_phrase_ids(&mut user, &to_delete);

        assert_eq!(deleted, 0);
        assert_eq!(user.knowledge_set().study_cards().len(), 1);
    }

    #[test]
    fn delete_phrase_cards_by_phrase_ids_ignores_non_phrase_cards() {
        let mut user = create_test_user();
        user.create_card(Card::Vocabulary(VocabularyCard::new(
            crate::domain::value_objects::Question::new("test".to_string()).unwrap(),
        )))
        .unwrap();

        let to_delete: HashSet<Ulid> = [Ulid::new()].into_iter().collect();
        let deleted = delete_phrase_cards_by_phrase_ids(&mut user, &to_delete);

        assert_eq!(deleted, 0);
        assert_eq!(user.knowledge_set().study_cards().len(), 1);
    }
}
