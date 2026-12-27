mod add_counter_cards;
mod analyze_text_for_cards;
mod anki_identity;
mod build_lesson;
mod cleanup_word_identity;
mod complete_acquaintance_hand;
mod complete_onboarding_scoring;
mod create_cards_from_analysis;
mod create_grammar_card;
mod create_kanji_card;
mod create_phrase_card;
mod create_vocabulary_card;
mod delete_card;
mod extract_text_from_image;
mod import_anki_pack;
mod import_onboarding_progress;
mod import_onboarding_sets;
mod import_onboarding_steps;
mod manual_form_decision;
mod mark_card_as_known;
mod mark_cards_as_known;
mod migrate_counters;
mod migrate_grammar_cards;
mod onboarding_load;
mod rate_card;
mod rate_card_with_phrase_seeding;
mod rate_card_with_side_effects;
mod rate_counter_binding;
mod rate_example;
mod scan_word_identity;
mod seed_counters;
mod seed_ready_phrases;
mod select_acquaintance_hand;
mod select_cards_to_lesson;
mod selection_duplicates;
mod skip_onboarding;
mod sync;
mod take_acquaintance_replacement;
mod toggle_favorite;
mod transcribe_audio;
mod update_user_profile;
mod writing_forms;
mod writing_list;

pub use writing_forms::lemma_forms;

#[cfg(test)]
mod tests;

pub use crate::domain::ready_phrases_for_word;
pub use add_counter_cards::AddCounterCardsUseCase;
pub use analyze_text_for_cards::{
    AnalyzeTextForCardsUseCase, AnalyzeTextResult, AnalyzedWord, addable_base_forms,
};
pub use build_lesson::{BuildLessonUseCase, BuiltLesson};
pub use cleanup_word_identity::CleanupWordIdentityUseCase;
pub use complete_acquaintance_hand::CompleteAcquaintanceHandUseCase;
pub use complete_onboarding_scoring::CompleteOnboardingScoringUseCase;
pub use create_cards_from_analysis::{
    CreateCardsFromAnalysisResult, CreateCardsFromAnalysisUseCase, WordToCreate,
};
pub use create_grammar_card::CreateGrammarCardUseCase;
pub use create_kanji_card::CreateKanjiCardUseCase;
pub use create_phrase_card::CreatePhraseCardUseCase;
pub use create_vocabulary_card::{CreateVocabularyCardResult, CreateVocabularyCardUseCase};
pub use delete_card::DeleteCardUseCase;
pub use extract_text_from_image::ExtractTextFromImageUseCase;
pub use import_anki_pack::{
    AnkiCard, AnkiDeckInfo, AnkiFieldInfo, ImportAnkiPackResult, ImportAnkiPackUseCase,
    extract_anki_db_bytes, extract_cards, parse_cards, read_anki_database,
};
pub use import_onboarding_progress::{ImportPhase, ImportProgressEvent};
pub use import_onboarding_sets::{ImportOnboardingResult, ImportOnboardingSetsUseCase};
pub use mark_card_as_known::MarkCardAsKnownUseCase;
pub use mark_cards_as_known::MarkCardsAsKnownUseCase;
pub use migrate_counters::MigrateCountersForExistingUsersUseCase;
pub use migrate_grammar_cards::{MigrateGrammarCardsUseCase, MigrationReport, migrate_user_cards};
pub use onboarding_load::SaveOnboardingLoadUseCase;
pub use rate_card::RateCardUseCase;
pub use rate_card_with_phrase_seeding::RateCardWithPhraseSeedingUseCase;
pub use rate_card_with_side_effects::RateCardWithSideEffectsUseCase;
pub use rate_counter_binding::RateCounterBindingUseCase;
pub use rate_example::RateExampleUseCase;
pub use scan_word_identity::ScanWordIdentityUseCase;
pub use seed_counters::{SeedCountersUseCase, seed_counters_into_user};
pub use seed_ready_phrases::SeedReadyPhrasesUseCase;
pub use seed_ready_phrases::collect_known_grammar_rules;
pub use seed_ready_phrases::{classify_orphaned_phrases, delete_phrase_cards_by_phrase_ids};
pub use select_acquaintance_hand::SelectAcquaintanceHandUseCase;
pub use select_cards_to_lesson::SelectCardsToLessonUseCase;
pub use skip_onboarding::SkipOnboardingUseCase;
pub use sync::{PROBE_SKIP_FULL_CHECK_INTERVAL, SyncMeta};
pub use take_acquaintance_replacement::TakeAcquaintanceReplacementUseCase;
pub use toggle_favorite::ToggleFavoriteUseCase;
pub use transcribe_audio::TranscribeAudioUseCase;
pub use update_user_profile::{USERNAME_MAX_CHARS, UpdateUserProfileUseCase};
