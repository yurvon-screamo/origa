//! Import an Anki deck (.apkg) into vocabulary cards.
//!
//! Pipeline: anki_db pulls the collection database out of the zip,
//! field_detection locates the word/translation fields in a model,
//! card_parsing turns note rows into cards (cleaning the HTML Anki
//! wraps fields in). This root owns the vocabulary types and the
//! import use case that persists the parsed cards.

mod anki_db;
mod card_parsing;
mod field_detection;

pub use anki_db::{extract_anki_db_bytes, read_anki_database};
pub use card_parsing::{extract_cards, parse_cards};

use tracing::{debug, info, warn};

use crate::domain::{Card, OrigaError, VocabularyCard};
use crate::traits::UserRepository;
use crate::use_cases::anki_identity::collapse_pending_cards;

#[derive(Debug, Clone)]
pub struct AnkiCard {
    pub word: String,
    pub translation: Option<String>,
}

#[derive(Debug, Clone)]
pub struct AnkiFieldInfo {
    pub name: String,
    pub index: usize,
}

#[derive(Debug, Clone)]
pub struct AnkiDeckInfo {
    pub detected_fields: Vec<AnkiFieldInfo>,
}

pub struct ImportAnkiPackResult {
    pub total_created_count: usize,
    pub skipped_words: Vec<String>,
}

pub struct ImportAnkiPackUseCase<'a, R: UserRepository> {
    repository: &'a R,
}

impl<'a, R: UserRepository> ImportAnkiPackUseCase<'a, R> {
    pub fn new(repository: &'a R) -> Self {
        Self { repository }
    }

    pub async fn execute(&self, cards: Vec<AnkiCard>) -> Result<ImportAnkiPackResult, OrigaError> {
        let mut user = self
            .repository
            .get_current_user()
            .await?
            .ok_or(OrigaError::CurrentUserNotExist)?;

        let mut total_created = 0;
        let mut skipped = Vec::new();

        // Bulk bracket: an Anki pack can contain thousands of cards; the
        // index-backed uniqueness check + deferred stats recalc keep the
        // import linear (an early `return Err` below discards the unsaved
        // local user, so the unclosed bracket has no effect).
        user.begin_bulk_import();

        let mut pending: Vec<VocabularyCard> = Vec::new();
        for anki_card in cards {
            let question = anki_card.word.clone();
            let result = VocabularyCard::from_text(&question, user.native_language());
            pending.extend(result.cards);
            for s in &result.skipped_no_translation {
                warn!(word = %s, "Translation not found, skipping");
                skipped.push(s.clone());
            }
        }

        // Whole-pack identity collapse: a pack that carries both the base
        // and the い-form of one word yields one canonical card.
        let (pending, dropped) = collapse_pending_cards(pending);
        skipped.extend(dropped);
        for vocab_card in pending {
            match user.create_card(Card::Vocabulary(vocab_card)) {
                Ok(_) => total_created += 1,
                Err(OrigaError::DuplicateCard { question: q }) => {
                    debug!(word = %q, "Duplicate card, skipping");
                    skipped.push(q);
                },
                Err(e) => return Err(e),
            }
        }

        user.end_bulk_import();

        self.repository.save_sync(&user).await?;

        info!(
            created = total_created,
            skipped = skipped.len(),
            "Anki import completed"
        );

        Ok(ImportAnkiPackResult {
            total_created_count: total_created,
            skipped_words: skipped,
        })
    }
}
