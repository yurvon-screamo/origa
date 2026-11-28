use super::writing_forms::{lemma_reading, verb_forms};
use crate::domain::{Card, JapaneseChar, OrigaError, StudyCard, User, VocabularyCard};
use crate::traits::UserRepository;
use std::collections::HashSet;
use tracing::{debug, info, warn};

pub struct CreateVocabularyCardResult {
    pub created_cards: Vec<StudyCard>,
    pub skipped_no_translation: Vec<String>,
    pub skipped_duplicates: Vec<String>,
}

#[derive(Clone)]
pub struct CreateVocabularyCardUseCase<'a, R: UserRepository> {
    repository: &'a R,
}

/// Набран ли вручную один из написаний слова, уже лежащего в колоде?
/// Сравнение по точным формам, а не по Sudachi-лемме введённого отрезка.
fn is_known_writing_form(user: &User, text: &str) -> bool {
    let typed = text.trim();
    if typed.is_empty() || !typed.chars().all(|c| c.is_hiragana()) {
        return false;
    }
    let known_forms: HashSet<String> = user
        .knowledge_set()
        .study_cards()
        .values()
        .filter_map(|card| match card.card() {
            Card::Vocabulary(v) => Some(v.word().text()),
            _ => None,
        })
        .flat_map(|word| {
            let reading = lemma_reading(word);
            verb_forms(&reading)
        })
        .collect();
    known_forms.contains(typed)
}

impl<'a, R: UserRepository> CreateVocabularyCardUseCase<'a, R> {
    pub fn new(repository: &'a R) -> Self {
        Self { repository }
    }

    pub fn repository(&self) -> &'a R {
        self.repository
    }

    pub async fn execute(
        &self,
        question_text: String,
    ) -> Result<CreateVocabularyCardResult, OrigaError> {
        let mut user = self
            .repository
            .get_current_user()
            .await?
            .ok_or(OrigaError::CurrentUserNotExist)?;

        let result = self.create(&mut user, question_text).await?;

        self.repository.save_sync(&user).await?;

        Ok(result)
    }

    async fn create(
        &self,
        user: &mut crate::domain::User,
        question_text: String,
    ) -> Result<CreateVocabularyCardResult, OrigaError> {
        debug!(
            user_id = %user.id(),
            question_text = %question_text,
            "Creating vocabulary card"
        );

        // Ручной ввод формой хираганой слова, уже стоящего в колоде, не должен
        // заводить чужую словарную статью (読む + よんだ → не 呼ぶ). Сравниваем
        // с точными формами известных слов по чтению их лемм (uwuwu#1463).
        if is_known_writing_form(user, &question_text) {
            info!(user_id = %user.id(), word = %question_text, "Writing form of a known word, skipping");
            return Ok(CreateVocabularyCardResult {
                created_cards: Vec::new(),
                skipped_no_translation: Vec::new(),
                skipped_duplicates: vec![question_text],
            });
        }

        let result = VocabularyCard::from_text(&question_text, user.native_language());

        for word in &result.skipped_no_translation {
            warn!(user_id = %user.id(), word = %word, "Translation not found, skipping");
        }

        let mut created_cards = Vec::new();
        let mut skipped_duplicates = Vec::new();

        for vocab_card in result.cards {
            let card = Card::Vocabulary(vocab_card);
            match user.create_card(card) {
                Ok(study_card) => {
                    created_cards.push(study_card);
                },
                Err(OrigaError::DuplicateCard { question }) => {
                    warn!(user_id = %user.id(), word = %question, "Card already exists, skipping");
                    skipped_duplicates.push(question);
                },
                Err(e) => return Err(e),
            }
        }

        info!(
            user_id = %user.id(),
            created_count = created_cards.len(),
            "Vocabulary cards created"
        );

        Ok(CreateVocabularyCardResult {
            created_cards,
            skipped_no_translation: result.skipped_no_translation,
            skipped_duplicates,
        })
    }
}
