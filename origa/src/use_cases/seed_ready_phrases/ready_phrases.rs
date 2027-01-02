//! Ready-phrase search: phrases whose tokens and grammar rules are
//! all known and that are not seeded yet.

use std::collections::HashSet;

use ulid::Ulid;

use crate::dictionary::phrase::get_phrases_by_token;

pub(super) fn find_ready_phrases(
    known_words: &HashSet<String>,
    known_grammar: &HashSet<Ulid>,
    existing_phrase_ids: &HashSet<Ulid>,
) -> Vec<Ulid> {
    let mut seen_phrase_ids: HashSet<Ulid> = HashSet::new();
    let mut result: Vec<Ulid> = Vec::new();

    for word in known_words {
        for entry in get_phrases_by_token(word) {
            let phrase_id = entry.id();
            if seen_phrase_ids.contains(phrase_id) || existing_phrase_ids.contains(phrase_id) {
                continue;
            }
            seen_phrase_ids.insert(*phrase_id);

            let all_tokens_known = entry
                .tokens()
                .iter()
                .all(|token| known_words.contains(token));

            if !all_tokens_known {
                continue;
            }

            let grammar_ready = entry
                .grammar_rules()
                .iter()
                .all(|rule_id| known_grammar.contains(rule_id));

            if !grammar_ready {
                continue;
            }

            result.push(*phrase_id);
        }
    }

    result
}
