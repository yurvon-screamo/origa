use super::manual_form_decision::{
    DeckVerb, ManualFormDecision, classify_form, curated_pairs, decide,
};
use super::writing_forms::lemma_readings;
use crate::domain::{
    Card, CreateFromTextResult, OrigaError, PartOfSpeech, StudyCard, User, VocabularyCard,
    tokenize_text,
};
use crate::traits::UserRepository;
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

/// Глаголы колоды для классификатора ручного ввода: только POS `Verb`
/// («Только глаголы спрягаются»: 絹 не должен поглощать きのう, NFT-3).
/// Чтения — те же, что в проде (`lemma_readings`: словарь фуриганы,
/// иначе sudachi-фолбэк).
fn deck_verbs(user: &User) -> Vec<DeckVerb> {
    user.knowledge_set()
        .study_cards()
        .values()
        .filter_map(|card| match card.card() {
            Card::Vocabulary(v) => Some(v.word().text().to_string()),
            _ => None,
        })
        .filter(|word| {
            tokenize_text(word)
                .map(|tokens| {
                    tokens
                        .first()
                        .is_some_and(|t| t.part_of_speech() == &PartOfSpeech::Verb)
                })
                .unwrap_or(false)
        })
        .map(|lemma| DeckVerb {
            readings: lemma_readings(&lemma),
            lemma,
        })
        .collect()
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

        let result: CreateFromTextResult =
            VocabularyCard::from_text(&question_text, user.native_language());

        // Ручной ввод хираганой разводится по клетке формы (uwuwu#1795):
        // реестр по набранной кане — первым, конечная форма известного
        // глагола — всегда Skip (読む + よんだ → не 呼ぶ), потенциальная
        // форма сохраняет ветку точной статьи (ならべる при 並ぶ).
        let typed = question_text.trim();
        let deck = deck_verbs(user);
        let pairs = curated_pairs();
        let form_class = classify_form(typed, &deck);
        let mut decision = decide(typed, &result, &deck, &pairs);

        if let ManualFormDecision::CreateArticle(article) = &decision {
            match VocabularyCard::from_known_word(article, user.native_language()) {
                Ok(vocab_card) => {
                    info!(
                        user_id = %user.id(),
                        word = %question_text,
                        article = %article,
                        form_class = form_class.as_str(),
                        "Manual entry resolved by kana registry"
                    );
                    return self.create_single_card(user, Card::Vocabulary(vocab_card));
                },
                Err(e @ OrigaError::VocabularyNotFound { .. }) => {
                    warn!(user_id = %user.id(), article = %article, error = %e,
                        "Registry article not found for native language, falling back to form decision");
                    decision = decide(typed, &result, &deck, &[]);
                },
                Err(e) => return Err(e),
            }
        }

        match decision {
            ManualFormDecision::SkipAsDuplicate | ManualFormDecision::SkipAsKnownForm => {
                let reason = match decision {
                    ManualFormDecision::SkipAsDuplicate => "duplicate",
                    _ => "known-form",
                };
                info!(user_id = %user.id(), word = %question_text,
                    form_class = form_class.as_str(), reason,
                    "Writing form of a known word, skipping");
                Ok(CreateVocabularyCardResult {
                    created_cards: Vec::new(),
                    skipped_no_translation: Vec::new(),
                    skipped_duplicates: vec![question_text],
                })
            },
            ManualFormDecision::CreateArticle(_) => {
                // Достижимо только при рассинхроне проводки выше: безопасный
                // фолбэк — обычный путь анализа, без паники и ошибки наружу.
                self.create_from_analysis(user, result)
            },
            ManualFormDecision::CreateFromAnalysis => self.create_from_analysis(user, result),
        }
    }

    fn create_single_card(
        &self,
        user: &mut User,
        card: Card,
    ) -> Result<CreateVocabularyCardResult, OrigaError> {
        let mut created_cards = Vec::new();
        let mut skipped_duplicates = Vec::new();
        match user.create_card(card) {
            Ok(study_card) => created_cards.push(study_card),
            Err(OrigaError::DuplicateCard { question }) => {
                warn!(user_id = %user.id(), word = %question, "Card already exists, skipping");
                skipped_duplicates.push(question);
            },
            Err(e) => return Err(e),
        }
        info!(
            user_id = %user.id(),
            created_count = created_cards.len(),
            "Vocabulary cards created"
        );
        Ok(CreateVocabularyCardResult {
            created_cards,
            skipped_no_translation: Vec::new(),
            skipped_duplicates,
        })
    }

    fn create_from_analysis(
        &self,
        user: &mut User,
        result: CreateFromTextResult,
    ) -> Result<CreateVocabularyCardResult, OrigaError> {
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
