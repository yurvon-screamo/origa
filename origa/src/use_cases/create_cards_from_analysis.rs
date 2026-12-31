use crate::domain::keeps_in_batch;
use crate::domain::{Card, OrigaError, StudyCard, VocabularyCard};
use crate::traits::UserRepository;
use std::collections::HashSet;
use tracing::{debug, info, warn};

#[derive(Debug, Clone)]
pub struct WordToCreate {
    pub base_form: String,
    /// POS из анализа текста: `Suffix` + суффикс в реестре счётчиков →
    /// создаётся counter-карта, а не словарная (issue #415). `None` —
    /// пути без анализа (импорт сетов): прежнее поведение.
    pub part_of_speech: Option<crate::domain::PartOfSpeech>,
    /// Значение, найденное анализом текста для точной основы (uwuwu#3461,
    /// срез 3). `Some` — анализ доказал, что перевод есть: создание берёт
    /// основу как есть и не переименовывает карту повторной токенизацией.
    /// `None` — пути без анализа (импорт сетов): прежнее поведение.
    pub meaning: Option<String>,
}

impl WordToCreate {
    pub fn word(base_form: impl Into<String>) -> Self {
        Self {
            base_form: base_form.into(),
            part_of_speech: None,
            meaning: None,
        }
    }

    /// Слово из анализа текста: основа, POS и значение — как нашёл анализ.
    pub fn analyzed(
        base_form: impl Into<String>,
        part_of_speech: Option<crate::domain::PartOfSpeech>,
        meaning: Option<String>,
    ) -> Self {
        Self {
            base_form: base_form.into(),
            part_of_speech,
            meaning,
        }
    }
}

pub struct CreateCardsFromAnalysisResult {
    pub created_cards: Vec<StudyCard>,
    pub skipped_words: Vec<String>,
    pub failed_words: Vec<(String, String)>,
    /// Исходная ошибка отправки на сервер, когда локальная запись уже
    /// сохранена (uwuwu#3461, срез 1): карты заведены на устройстве, но
    /// сервер их не получил. `None` — отправка прошла или путь без сети.
    pub sync_error: Option<String>,
}

pub struct CreateCardsFromAnalysisUseCase<'a, R: UserRepository> {
    repository: &'a R,
}

impl<'a, R: UserRepository> CreateCardsFromAnalysisUseCase<'a, R> {
    pub fn new(repository: &'a R) -> Self {
        Self { repository }
    }

    /// Creates cards from a list of words with optional set import marking.
    ///
    /// - `words` — list of words to create cards from
    /// - `set_ids` — IDs of sets to mark as imported (None = no marking)
    pub async fn execute(
        &self,
        words: Vec<WordToCreate>,
        set_ids: Option<Vec<String>>,
    ) -> Result<CreateCardsFromAnalysisResult, OrigaError> {
        debug!(word_count = words.len(), set_ids = ?set_ids, "Creating cards from analysis");

        let mut user = self
            .repository
            .get_current_user()
            .await?
            .ok_or(OrigaError::CurrentUserNotExist)?;

        let mut created_cards = Vec::new();
        let mut skipped_words = Vec::new();
        let mut failed_words = Vec::new();

        // Batch-level identity collapse: when the same family arrives as
        // both the base and the い-form, only the canonical spelling is
        // created. A lone base form keeps its typed spelling.
        let batch: HashSet<String> = words
            .iter()
            .filter(|word| !is_counter_word(word))
            .map(|word| word.base_form.clone())
            .collect();

        for word in words {
            if !is_counter_word(&word) && !keeps_in_batch(&word.base_form, &batch) {
                skipped_words.push(word.base_form);
                continue;
            }
            match self.create_card(&mut user, &word).await {
                Ok(card) => created_cards.push(card),
                Err(OrigaError::DuplicateCard { .. }) => {
                    skipped_words.push(word.base_form);
                },
                Err(e) => {
                    failed_words.push((word.base_form, e.to_string()));
                },
            }
        }

        if let Some(ids) = set_ids {
            user.mark_sets_as_imported(ids);
        }

        // Локальная запись обязана лечь до ответа: при ошибке отправки
        // повторяем локальный `save`, и только его успех превращает ошибку
        // синка в `sync_error` результата вместо потери созданного.
        let sync_error = match self.repository.save_sync(&user).await {
            Ok(()) => None,
            Err(e) => {
                self.repository.save(&user).await?;
                Some(e.to_string())
            },
        };

        info!(
            created_count = created_cards.len(),
            skipped_count = skipped_words.len(),
            failed_count = failed_words.len(),
            "Cards from analysis created"
        );

        Ok(CreateCardsFromAnalysisResult {
            created_cards,
            skipped_words,
            failed_words,
            sync_error,
        })
    }

    async fn create_card(
        &self,
        user: &mut crate::domain::User,
        word: &WordToCreate,
    ) -> Result<StudyCard, OrigaError> {
        // Счётный суффикс из текста (POS Suffix из анализа + реестр):
        // словарная карта не нужна — контент живёт в реестре.
        if is_counter_word(word) {
            let mut counter = crate::domain::CounterCard::new(&word.base_form);
            counter.ensure_registry_bindings();
            return user.create_card(Card::Counter(counter));
        }

        // Срез 3: слово из анализа создаётся по точной основе и POS
        // анализа, а не по первой токен-основе повторной токенизации.
        if word
            .meaning
            .as_deref()
            .is_some_and(|meaning| !meaning.trim().is_empty())
        {
            let vocab_card = VocabularyCard::from_known_word_with_pos(
                &word.base_form,
                word.part_of_speech.clone(),
                user.native_language(),
            )?;
            return user.create_card(Card::Vocabulary(vocab_card));
        }

        let result = VocabularyCard::from_text(&word.base_form, user.native_language());

        for skipped in &result.skipped_no_translation {
            warn!(word = %skipped, "Translation not found");
        }

        let vocab_card =
            result
                .cards
                .into_iter()
                .next()
                .ok_or_else(|| OrigaError::VocabularyNotFound {
                    word: word.base_form.clone(),
                })?;

        let card = Card::Vocabulary(vocab_card);
        user.create_card(card)
    }
}

/// Счётный суффикс из текста: POS Suffix и запись в реестре счётчиков.
fn is_counter_word(word: &WordToCreate) -> bool {
    word.part_of_speech == Some(crate::domain::PartOfSpeech::Suffix)
        && crate::dictionary::counters::get_counter(&word.base_form).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{Card, NativeLanguage, PartOfSpeech};
    use crate::use_cases::tests::fixtures::InMemoryUserRepository;

    fn user() -> crate::domain::User {
        crate::domain::User::new("t@e.st".to_string(), NativeLanguage::Russian, None)
    }

    /// POS Suffix из анализа + суффикс в реестре → counter-карта
    /// (контент из реестра, все связки на месте).
    #[tokio::test]
    async fn suffix_word_creates_a_counter_card() {
        crate::dictionary::counters::tests::init_test_counters();
        let repo = InMemoryUserRepository::with_user(user());
        let result = CreateCardsFromAnalysisUseCase::new(&repo)
            .execute(
                vec![WordToCreate {
                    base_form: "本".to_string(),
                    meaning: None,
                    part_of_speech: Some(PartOfSpeech::Suffix),
                }],
                None,
            )
            .await
            .unwrap();
        assert_eq!(result.created_cards.len(), 1);
        match result.created_cards[0].card() {
            Card::Counter(counter) => {
                assert_eq!(counter.suffix(), "本");
                assert!(!counter.bindings().is_empty());
            },
            other => panic!("expected a counter card, got {other:?}"),
        }
    }

    /// POS Noun (standalone 本 — «книга») → обычная словарная карта:
    /// омонимы не превращаются в счётчики без контекста из текста.
    #[tokio::test]
    async fn noun_homonym_stays_a_vocabulary_card() {
        crate::corpus::real_dictionaries_or_skip!();
        crate::dictionary::counters::tests::init_test_counters();
        let repo = InMemoryUserRepository::with_user(user());
        let result = CreateCardsFromAnalysisUseCase::new(&repo)
            .execute(
                vec![WordToCreate {
                    base_form: "本".to_string(),
                    meaning: None,
                    part_of_speech: Some(PartOfSpeech::Noun),
                }],
                None,
            )
            .await
            .unwrap();
        assert!(matches!(
            result.created_cards[0].card(),
            Card::Vocabulary(_)
        ));
    }
}
