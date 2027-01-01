//! Part of `seed_ready_phrases.rs`, extracted without behavior change (uwuwu#3493).

use super::*;

impl<'a, R: UserRepository> SeedReadyPhrasesUseCase<'a, R> {
    pub fn new(repository: &'a R) -> Self {
        Self { repository }
    }

    pub async fn execute(&self) -> Result<usize, OrigaError> {
        let mut user = self
            .repository
            .get_current_user()
            .await?
            .ok_or(OrigaError::CurrentUserNotExist)?;

        let grammar_orphaned_removed = remove_orphaned_grammar_cards(&mut user);

        if !is_phrases_loaded() {
            if grammar_orphaned_removed > 0 {
                self.repository.save(&user).await?;
            }
            return Ok(0);
        }

        let orphaned_removed = remove_orphaned_phrase_cards(&mut user);

        let (known_words, known_grammar) = {
            let study_cards = user.knowledge_set().study_cards();
            (
                crate::domain::collect_known_vocabulary_words(study_cards.values(), true),
                collect_known_grammar_rules(study_cards),
            )
        };

        if known_words.is_empty() {
            if orphaned_removed > 0 || grammar_orphaned_removed > 0 {
                self.repository.save(&user).await?;
            }
            return Ok(0);
        }

        let current_hash = compute_combined_hash(&known_words, &known_grammar);
        if current_hash == user.known_vocab_hash() {
            if orphaned_removed > 0 || grammar_orphaned_removed > 0 {
                user.set_known_vocab_hash(current_hash);
                self.repository.save(&user).await?;
            }
            return Ok(0);
        }

        let study_cards = user.knowledge_set().study_cards();
        let existing_phrase_ids = collect_existing_phrase_ids(study_cards);
        let ready_phrase_ids =
            find_ready_phrases(&known_words, &known_grammar, &existing_phrase_ids);

        let mut created_count = 0;
        for phrase_id in &ready_phrase_ids {
            let phrase_card = PhraseCard::new(*phrase_id);
            if user.create_card(Card::Phrase(phrase_card)).is_ok() {
                created_count += 1;
            }
        }

        user.set_known_vocab_hash(current_hash);
        self.repository.save(&user).await?;

        info!(
            created = created_count,
            orphaned_removed = orphaned_removed,
            grammar_orphaned_removed = grammar_orphaned_removed,
            known_vocab_count = known_words.len(),
            "Seeded ready phrase cards"
        );

        Ok(created_count)
    }
}
pub(crate) fn remove_orphaned_phrase_cards(user: &mut crate::domain::User) -> usize {
    if !is_phrases_loaded() {
        return 0;
    }

    let valid_ids = get_all_index_ids();

    // Collect known grammar rules BEFORE borrowing `user` for the iteration below.
    // The helper returns an owned `HashSet`, so the immutable borrow of `user`
    // ends here and the loop can subsequently borrow it again (NLL).
    let known_grammar = collect_known_grammar_rules(user.knowledge_set().study_cards());

    let orphaned_card_ids: Vec<Ulid> = user
        .knowledge_set()
        .study_cards()
        .iter()
        .filter_map(|(card_id, sc)| {
            if let Card::Phrase(phrase_card) = sc.card() {
                let phrase_id = phrase_card.phrase_id();

                // Check 1: stale — phrase_id is no longer present in the index.
                if !valid_ids.contains(phrase_id) {
                    return Some(*card_id);
                }

                // Check 2: grammar-ineligible — the phrase references grammar
                // rules the user has not learned yet. Such cards may have been
                // created under an older phrase_index where N3/N2 grammar was
                // not detected (g: []); once the index is re-enriched they must
                // be cleaned up.
                if let Some(entry) = get_index_entry(phrase_id) {
                    let grammar_eligible = entry
                        .grammar_rules()
                        .iter()
                        .all(|rule_id| known_grammar.contains(rule_id));
                    if !grammar_eligible {
                        return Some(*card_id);
                    }
                }
                // If the entry is somehow not loadable (defensive — should not
                // happen when `valid_ids` contains the id), keep the card.
            }
            None
        })
        .collect();

    let count = orphaned_card_ids.len();
    if count > 0 {
        info!(count, "Removing orphaned/grammar-ineligible phrase cards");
        for card_id in &orphaned_card_ids {
            if user.delete_card(*card_id).is_err() {
                tracing::warn!(%card_id, "Failed to delete orphaned phrase card");
            }
        }
    }
    count
}
pub(crate) fn find_ready_phrases(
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
