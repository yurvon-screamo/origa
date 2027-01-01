//! Part of `part_a.rs`, extracted without behavior change (uwuwu#3493).

use super::*;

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
pub(crate) fn try_parse_html_entity(chars: &[char]) -> Option<(String, usize)> {

    if chars.len() >= 6 && chars[0..6] == ['&', 'n', 'b', 's', 'p', ';'] {

        return Some((" ".to_string(), 6));

    }

    if chars.len() >= 5 && chars[0..5] == ['&', 'a', 'm', 'p', ';'] {

        return Some(("&".to_string(), 5));

    }

    if chars.len() >= 4 && chars[0..4] == ['&', 'l', 't', ';'] {

        return Some(("<".to_string(), 4));

    }

    if chars.len() >= 4 && chars[0..4] == ['&', 'g', 't', ';'] {

        return Some((">".to_string(), 4));

    }

    if chars.len() >= 6 && chars[0..6] == ['&', 'q', 'u', 'o', 't', ';'] {

        return Some(("\"".to_string(), 6));

    }

    if chars.len() >= 6 && chars[0..6] == ['&', 'a', 'p', 'o', 's', ';'] {

        return Some(("'".to_string(), 6));

    }

    if chars.len() >= 4 && chars[0] == '&' && chars[1] == '#' {

        let mut num_str = String::new();

        let mut j = 2;

        while j < chars.len() && chars[j].is_ascii_digit() {

            num_str.push(chars[j]);

            j += 1;

        }

        if j < chars.len() && chars[j] == ';' && !num_str.is_empty() {

            if let Ok(code_point) = num_str.parse::<u32>() {

                if let Some(ch) = char::from_u32(code_point) {

                    return Some((ch.to_string(), j + 1));

                }

            }

        }

    }

    None

}
