mod acquaintance;
mod error;
mod furigana;
mod furigana_annotator;
pub mod furigana_context;
mod furigana_tokens;
pub(crate) mod grammar;
pub(crate) mod import_preview;
pub mod insights;
mod japanese;
mod jft_cando;
mod jlpt_content;
pub(crate) mod jlpt_content_index;
mod jlpt_content_store;
mod knowledge;
pub mod local_day;
pub(crate) mod ready_phrases;
pub use local_day::whole_days_until;
mod memory;
mod onboarding_level;
pub(crate) mod onboarding_scoring;
mod score_content;
mod serde_utils;
mod srs;
mod stats;
mod step;
mod step_content;
mod step_content_store;
mod step_progress;
mod step_sets;
pub(crate) mod tokenizer;
mod user;
mod user_wire;
pub(crate) mod value_objects;
mod well_known_set;

pub use acquaintance::{
    AcquaintanceEntry, AcquaintanceHand, AcquaintanceSubphase, AnswerOutcome, CRITERION_SUCCESSSES,
    HAND_MAX_SIZE, seed_first_review,
};
pub use error::{ErrorCategory, OrigaError};
pub use furigana::{
    FuriganaSegment, furiganize_segments, furiganize_segments_kanji_reading, furiganize_text,
    furiganize_text_html, furiganize_text_precomputed,
};
pub use furigana_annotator::{AnnotatedSpan, annotate_text};
pub use furigana_tokens::furiganize_segments_from_precomputed_tokens;
pub use grammar::apply_format_actions;
pub use grammar::quiz_generation::{
    GrammarPracticeQuestion, find_known_vocab_words_for_pos, generate_grammar_distractors,
    generate_grammar_practice_questions,
};
pub use grammar::{detect_format_map_rules, detect_grammar_rules_in_text, detect_keyword_rules};
pub use import_preview::{
    WordImportClassifier, WordImportOutcome, WordImportPreview, resolve_selection_outcomes,
};
pub use japanese::{JapaneseChar, JapaneseText};
pub use japanese::{hiragana_to_katakana, katakana_to_hiragana, split_japanese_sentences};
pub use jft_cando::{
    BandCoverage, CandoEntry, JftBand, JftCandoCatalog, JftCandoLevel, JftCoverage,
};
pub use jlpt_content::{JlptContent, JlptContentError};
pub use jlpt_content_store::{jlpt_content_or_default, loaded_jlpt_content, set_jlpt_content};
pub use knowledge::NewCardPolicy;
/// Kanji component rules (uwuwu #3481): look-alikes and the parts that
/// tell them apart.
pub use knowledge::kanji_structure::{
    ComponentKey, distinguishing, neighbours, shared_ratio, similarity, similarity_of,
    weighted_components,
};
pub use knowledge::knowledge_set_codec;
pub use knowledge::{
    Card, CardStatus, CardType, ConstructorZone, ContrastOption, CounterBindingItem,
    CounterBindingMemory, CounterCard, DailyHistoryItem, ExampleCard, ExampleKanjiWord,
    GrammarInfo, GrammarQuizCard, GrammarRuleCard, InsightsLog, KanjiCard, KanjiMeaningCard,
    KanjiWordReadingCard, KanjiWritingCard, KnowledgeSet, LessonCard, LessonCardView, LessonData,
    LessonEmptyDiagnosis, LessonRandomizer, LessonViewGenerator, MAX_LESSON_SIZE, NewCardsHorizon,
    PhraseCard, QuizCard, QuizMode, QuizOption, StudyCard, StudyTotals, VocabularyCard,
    WORD_ALIASES, WORD_CANDIDATES, WordIdentityCleanupReport, WordIdentityScanGroup,
    WordIdentityScanReport, WordKey, YesNoCard, canonical_surface, diagnose_empty_lesson,
    estimate_completion_date, find_vocabulary_card_by_word, install_precompute_for_cards,
    keeps_in_batch, refresh_phrase_views, scan_duplicate_cards, variants_of, word_key,
};
pub(crate) use knowledge::{CreateFromTextResult, distribute_new_cards, step_sort_key};
pub use knowledge::{
    ExampleCandidate, count_unknown_words, deck_vocabulary_words, due_debt_count,
    hand_fits_due_queue, is_due_debt, new_cards_horizon, pick_easiest_example,
};
pub use onboarding_level::{
    cumulative_jlpt_levels, jlpt_set_id, jlpt_set_level, onboarding_target_level,
};
pub use onboarding_scoring::scoring_queue;
pub use ready_phrases::ready_phrases_for_word;
pub use stats::{RatingRatio, TodayOverview, compute_rating_ratio, compute_today_overview};
pub use step::{Band, Step, Tier};
pub use step_content::{StepCategory, StepContent, issue_priority};
pub use step_content_store::{
    loaded_step_content, recalculate_step_progress, recalculate_step_progress_if_loaded,
    set_step_content, step_content_or_default,
};
pub use step_progress::{
    CategoryProgress, ProgressCategory, STEP_PROGRESS_VERSION, StepCounts, StepProgress,
    StepProgressData,
};
pub use step_sets::{
    STEP_SET_MAX_WORDS, STEP_SET_TYPE, StepSet, merge_step_set_meta, parts_for_words,
    split_step_sets, step_set_id, step_set_ids, step_set_json, step_set_meta, with_step_type,
};
pub use user_wire::{
    UserRow, canonical_id_from_trailbase_id, redact as redact_id, user_to_json, uuid_to_ulid,
};

/// Re-exported so the UI can stay layering-clean: presentation code reaches
/// the rare-reading threshold through the domain, not by reaching into the
/// dictionary module directly. The constant itself lives next to
/// [`KanjiInfo`](crate::dictionary::kanji::KanjiInfo) because it describes
/// dictionary data semantics.
pub use crate::dictionary::kanji::RARE_READING_MAX_FREQ;

pub(crate) use knowledge::collect_known_vocabulary_words;
pub use memory::{
    CardState, Difficulty, GhostRung, GhostState, MemoryHistory, MemoryState, Rating, Stability,
};
pub use score_content::{ScoreContentResult, score_content};
pub use srs::{RateMode, RatingContext};
pub use tokenizer::{
    DictionaryData, PartOfSpeech, PrecomputedEntry, PrecomputedToken, SUDACHIDICT_DIR, TokenInfo,
    TokenTranslation, VERIFIED_COMMON_WORD_SURFACES, VERIFIED_PARTICLE_SURFACES, init_dictionary,
    install_precomputed_entries, install_precomputed_entry, is_dictionary_loaded,
    lookup_precomputed, lookup_tokens_translations, owned_precomputed_entries_len,
    reset_precomputed_store, token_has_popup, tokenize_call_count, tokenize_text,
};
pub use user::{ONBOARDING_COMPLETED_KEY, ONBOARDING_SKIPPED_KEY, User, WordKnowledge};
pub use value_objects::{
    CardAnswer, DailyBudget, DailyLoad, JapaneseLevel, NativeLanguage, Question,
};
pub use well_known_set::{
    SetType, TypeMeta, TypesMeta, WellKnownSet, WellKnownSetMeta, get_types_meta, id_to_set_type,
    resolve_set_path, set_types_meta,
};
