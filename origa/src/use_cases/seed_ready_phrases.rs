//! Seed phrase cards whose words and grammar the user knows:
//! orphan cleanup first, then the hash-gated seeding pass. The known
//! set, orphan cleanup and ready-phrase search live in submodules;
//! the tests are a child module beside them.

mod known_set;
mod orphan_cleanup;
mod ready_phrases;

#[cfg(test)]
mod tests;

use tracing::info;

use crate::dictionary::phrase::is_phrases_loaded;
use crate::domain::{Card, OrigaError, PhraseCard};
use crate::traits::UserRepository;

pub use known_set::collect_known_grammar_rules;
pub use orphan_cleanup::{classify_orphaned_phrases, delete_phrase_cards_by_phrase_ids};

use known_set::{collect_existing_phrase_ids, compute_combined_hash};
use orphan_cleanup::{remove_orphaned_grammar_cards, remove_orphaned_phrase_cards};
use ready_phrases::find_ready_phrases;

#[derive(Clone)]
pub struct SeedReadyPhrasesUseCase<'a, R: UserRepository> {
    repository: &'a R,
}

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
