use crate::repository::HybridUserRepository;
use leptos::prelude::*;
use leptos::task::spawn_local;
use origa::use_cases::{
    AnalyzeTextForCardsUseCase, AnalyzedWord, CreateCardsFromAnalysisResult,
    CreateCardsFromAnalysisUseCase, WordToCreate,
};
use std::collections::HashSet;
use tracing::{error, info};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum InputMode {
    #[default]
    Text,
    Anki,
    Image,
    Audio,
}

/// Pure view-stage decision extracted from the component for unit testing.
/// Determines which content the add-words modal renders, without needing
/// reactive signals or DOM.
///
/// Precedence: analyzing > preview (has words) > input (initial/reset/empty).
///
/// The former `NoResults` variant was removed: when analysis finds 0 words the
/// modal falls back to `Input` so the user can try a different file or method
/// instead of being stuck on a dead-end screen. The informational notice is
/// driven separately by `has_analyzed && analyzed_words.is_empty()` in the view.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnalysisStage {
    /// No analysis performed yet, reset, or analysis completed with 0 words —
    /// show input tabs (optionally with a "no words found" notice).
    Input,
    /// Analysis in progress — spinner / disabled state.
    Analyzing,
    /// Analysis completed with results — show preview list.
    Preview,
}

pub fn analysis_stage(words_count: usize, is_analyzing: bool) -> AnalysisStage {
    if is_analyzing {
        AnalysisStage::Analyzing
    } else if words_count > 0 {
        AnalysisStage::Preview
    } else {
        AnalysisStage::Input
    }
}

/// Base forms that may be selected for creation: the domain rule
/// (`origa::use_cases::addable_base_forms`, uwuwu#3102).
pub fn addable_base_forms(words: &[AnalyzedWord]) -> HashSet<String> {
    origa::use_cases::addable_base_forms(words)
}

/// Цифры превью (uwuwu#3461, срез 2): сколько можно завести и сколько
/// «новых» недоступно без словарной статьи. Раньше превью показывало
/// `!is_known` по всем строкам, а заводился только `is_addable` поднабор.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PreviewCounts {
    /// Все различные слова (дубли одной семьи в вводе вычтены).
    pub total: usize,
    /// Можно завести сейчас: `is_addable()` по доменному правилу.
    pub addable: usize,
    /// Новые без словарной статьи: не заведутся ни одним повтором.
    pub unavailable: usize,
}

pub fn preview_counts(words: &[AnalyzedWord]) -> PreviewCounts {
    let distinct: Vec<&AnalyzedWord> = words
        .iter()
        .filter(|word| !word.duplicate_in_selection)
        .collect();
    PreviewCounts {
        total: distinct.len(),
        addable: words.iter().filter(|word| word.is_addable()).count(),
        unavailable: distinct
            .iter()
            .filter(|word| !word.is_known && word.meaning.is_none())
            .count(),
    }
}

/// Применяет исход создания к превью при частичном успехе (срез 1):
/// заведённые строки становятся известными и снимаются с отбора,
/// провалившиеся остаются отмеченными для повторной попытки.
pub fn apply_create_outcome(
    words: &[AnalyzedWord],
    selected: &HashSet<String>,
    created_bases: &HashSet<String>,
    failed_bases: &HashSet<String>,
) -> (Vec<AnalyzedWord>, HashSet<String>) {
    let words: Vec<AnalyzedWord> = words
        .iter()
        .map(|word| {
            let mut word = word.clone();
            if created_bases.contains(&word.base_form) {
                word.is_known = true;
            }
            word
        })
        .collect();
    let selected = selected
        .iter()
        .filter(|base| failed_bases.contains(*base))
        .cloned()
        .collect();
    (words, selected)
}

/// Текст честного итога создания (срез 1): шаблоны из локалей, подстановка
/// чисел здесь, чтобы правило «ни одного молча потерянного слова» было
/// проверяемо без DOM.
pub fn format_create_outcome(
    result_template: &str,
    not_synced_suffix: &str,
    created: usize,
    skipped: usize,
    failed: usize,
    sync_failed: bool,
) -> String {
    let message = result_template
        .replace("{created}", &created.to_string())
        .replace("{skipped}", &skipped.to_string())
        .replace("{failed}", &failed.to_string());
    if sync_failed {
        format!("{message}. {not_synced_suffix}")
    } else {
        message
    }
}

/// Строка превью (срез 2): вторая половина печатается только когда есть
/// слова без словарной статьи, иначе «можно завести N» без шума о нуле.
pub fn format_preview_summary(
    found_template: &str,
    found_all_template: &str,
    words: &str,
    addable: usize,
    unavailable: usize,
) -> String {
    let template = if unavailable == 0 {
        found_all_template
    } else {
        found_template
    };
    template
        .replace("{words}", words)
        .replace("{addable}", &addable.to_string())
        .replace("{unavailable}", &unavailable.to_string())
}

/// Итог «Завести», готовый к показу и применению (срез 1): тост плюс базы
/// созданных и провалившихся слов. Считается без DOM, рядом с правилами
/// `apply_create_outcome` и `format_create_outcome`.
pub struct CreateOutcome {
    pub toast: crate::ui_components::ToastData,
    pub created_bases: HashSet<String>,
    pub failed_bases: HashSet<String>,
}

pub fn create_outcome(
    result: &origa::use_cases::CreateCardsFromAnalysisResult,
    i18n: crate::i18n::I18nContext<crate::i18n::Locale>,
    toast_id: usize,
) -> CreateOutcome {
    let created_bases: HashSet<String> = result
        .created_cards
        .iter()
        .filter_map(|study_card| match study_card.card() {
            origa::domain::Card::Vocabulary(vocab) => Some(vocab.word().text().to_string()),
            origa::domain::Card::Counter(counter) => Some(counter.suffix().to_string()),
            _ => None,
        })
        .collect();
    let failed_bases: HashSet<String> = result
        .failed_words
        .iter()
        .map(|(word, _)| word.clone())
        .collect();
    let failed_count = result.failed_words.len();
    let sync_failed = result.sync_error.is_some();
    let keys = i18n.get_keys_untracked();
    let message = format_create_outcome(
        keys.words().create_result().inner(),
        keys.words().not_synced().inner(),
        result.created_cards.len(),
        result.skipped_words.len(),
        failed_count,
        sync_failed,
    );
    CreateOutcome {
        toast: crate::ui_components::ToastData {
            id: toast_id,
            toast_type: if failed_count > 0 || sync_failed {
                crate::ui_components::ToastType::Warning
            } else {
                crate::ui_components::ToastType::Success
            },
            title: keys.words().create_result_title().inner().to_string(),
            message,
            duration_ms: None,
            closable: true,
        },
        created_bases,
        failed_bases,
    }
}

#[derive(Clone)]
pub struct PreviewModalState {
    pub input_mode: RwSignal<InputMode>,
    pub active_tab: RwSignal<String>,
    pub input_text: RwSignal<String>,
    pub analyzed_words: RwSignal<Vec<AnalyzedWord>>,
    pub selected_words: RwSignal<HashSet<String>>,
    pub is_analyzing: RwSignal<bool>,
    pub is_creating: RwSignal<bool>,
    /// True once an analysis has finished (success with 0+ words, or the user
    /// has run at least one `analyze_text`). Reset to false on `reset()`.
    /// Drives the "no words found" notice in the Input stage.
    pub has_analyzed: RwSignal<bool>,
    pub error_message: RwSignal<Option<String>>,
    pub repository: HybridUserRepository,
    pub refresh_trigger: RwSignal<u32>,
    pub disposed: StoredValue<()>,
}

impl PreviewModalState {
    pub fn new(is_open: RwSignal<bool>, refresh_trigger: RwSignal<u32>) -> Self {
        let repository = expect_context::<HybridUserRepository>();

        let selected_words = RwSignal::new(HashSet::new());
        let disposed = StoredValue::new(());

        Effect::new({
            let selected_words_clone = selected_words;
            move |_| {
                if is_open.get() {
                    selected_words_clone.set(HashSet::new());
                }
            }
        });

        Self {
            input_mode: RwSignal::new(InputMode::Text),
            active_tab: RwSignal::new("text".to_string()),
            input_text: RwSignal::new(String::new()),
            analyzed_words: RwSignal::new(Vec::new()),
            selected_words,
            is_analyzing: RwSignal::new(false),
            is_creating: RwSignal::new(false),
            has_analyzed: RwSignal::new(false),
            error_message: RwSignal::new(None),
            repository,
            refresh_trigger,
            disposed,
        }
    }

    pub fn analyze_text(&self) {
        let text = self.input_text.get_untracked();
        let repository = self.repository.clone();
        let analyzed_words = self.analyzed_words;
        let selected_words = self.selected_words;
        let is_analyzing = self.is_analyzing;
        let has_analyzed = self.has_analyzed;
        let error = self.error_message;
        let disposed = self.disposed;

        is_analyzing.set(true);
        error.set(None);

        info!(text_length = text.len(), "Starting text analysis");

        spawn_local(async move {
            // Analysis tokenizes user text (#521): the tokenizer left the
            // startup overlay, so gate on its readiness here.
            if let Err(e) = crate::loaders::dictionary::ensure_tokenizer_loaded().await {
                tracing::warn!("tokenizer unavailable for analysis: {e:?}");
                if !disposed.is_disposed() {
                    error.set(Some(e.to_string()));
                }
                return;
            }
            let use_case = AnalyzeTextForCardsUseCase::new(&repository);
            match use_case.execute(text).await {
                Ok(result) => {
                    info!(word_count = result.words.len(), "Text analysis completed");
                    if disposed.is_disposed() {
                        return;
                    }
                    let words_to_select = addable_base_forms(&result.words);
                    analyzed_words.set(result.words);
                    selected_words.set(words_to_select);
                    is_analyzing.set(false);
                    has_analyzed.set(true);
                },
                Err(e) => {
                    error!(error = %e, "Text analysis failed");
                    if disposed.is_disposed() {
                        return;
                    }
                    error.set(Some(e.to_string()));
                    is_analyzing.set(false);
                },
            }
        });
    }

    pub fn set_extracted_text(&self, text: String) {
        self.input_text.set(text);
        self.analyze_text();
    }

    pub fn reset(&self) {
        self.input_mode.set(InputMode::Text);
        self.active_tab.set("text".to_string());
        self.input_text.set(String::new());
        self.analyzed_words.set(Vec::new());
        self.selected_words.set(HashSet::new());
        self.has_analyzed.set(false);
        self.error_message.set(None);
    }

    pub fn toggle_word(&self, word: String) {
        self.selected_words.update(|selected| {
            if selected.contains(&word) {
                selected.remove(&word);
            } else {
                selected.insert(word);
            }
        });
    }

    /// Входы читаются синхронно, пока владелец жив: возвращённый future
    /// поллится из `spawn_local`, и первый poll может лечь после dispose
    /// (P1: dispose after the list refresh, uwuwu#3461).
    pub fn create_cards(
        &self,
    ) -> impl Future<Output = Result<CreateCardsFromAnalysisResult, String>> + use<> {
        let inputs = self.creation_inputs();
        let repository = self.repository.clone();
        let disposed = self.disposed;

        async move {
            let (words_to_create, is_creating, error) = inputs;
            is_creating.set(true);
            error.set(None);
            // После каждого await: владелец мог быть размонтирован, запись
            // в disposed-сигнал падает (uwuwu#3461).
            let settle = |message: Option<String>| {
                if !disposed.is_disposed() {
                    error.set(message);
                    is_creating.set(false);
                }
            };

            // Creation tokenizes the previewed words (#521).
            if let Err(e) = crate::loaders::dictionary::ensure_tokenizer_loaded().await {
                tracing::warn!("tokenizer unavailable for creation: {e:?}");
                settle(Some(e.to_string()));
                return Err(e.to_string());
            }

            let use_case = CreateCardsFromAnalysisUseCase::new(&repository);
            match use_case.execute(words_to_create, None).await {
                Ok(result) => {
                    settle(None);
                    Ok(result)
                },
                Err(e) => {
                    error!(error = %e, "OCR preview card creation failed");
                    settle(Some(e.to_string()));
                    Err(e.to_string())
                },
            }
        }
    }

    /// Отобранные слова, сигналы состояния и флаг dispose, снятые сразу.
    fn creation_inputs(&self) -> (Vec<WordToCreate>, RwSignal<bool>, RwSignal<Option<String>>) {
        let selected_words = self.selected_words.get_untracked();
        // Слово из анализа целиком (срез 3): POS суффикс-кандидата едет в
        // create как counter, значение доказывает переводимость точной
        // основы, создание не переименовывает карту повторной токенизацией.
        let analyzed_by_base: std::collections::HashMap<String, AnalyzedWord> = self
            .analyzed_words
            .get_untracked()
            .into_iter()
            .map(|w| (w.base_form.clone(), w))
            .collect();
        let words_to_create: Vec<WordToCreate> = selected_words
            .into_iter()
            .map(|base_form| match analyzed_by_base.get(&base_form) {
                Some(word) => WordToCreate::analyzed(
                    base_form,
                    Some(word.part_of_speech.clone()),
                    word.meaning.clone(),
                ),
                None => WordToCreate::word(base_form),
            })
            .collect();
        (words_to_create, self.is_creating, self.error_message)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use rstest::rstest;

    #[test]
    fn ui_addable_base_forms_follow_the_domain_rule() {
        let word = |base: &str, known: bool, meaning: Option<&str>| AnalyzedWord {
            base_form: base.to_string(),
            reading: String::new(),
            part_of_speech: origa::domain::PartOfSpeech::Noun,
            is_known: known,
            meaning: meaning.map(str::to_string),
            is_counter: false,
            duplicate_in_selection: false,
        };
        let words = vec![
            word("手", true, Some("hand")),
            word("入れる", false, None),
            word("食べる", false, Some("eat")),
        ];
        assert_eq!(
            addable_base_forms(&words),
            HashSet::from(["食べる".to_string()]),
            "the preview selects what the domain rule admits"
        );
    }

    fn word_with(base: &str, known: bool, meaning: Option<&str>, duplicate: bool) -> AnalyzedWord {
        AnalyzedWord {
            base_form: base.to_string(),
            reading: String::new(),
            part_of_speech: origa::domain::PartOfSpeech::Noun,
            is_known: known,
            meaning: meaning.map(str::to_string),
            is_counter: false,
            duplicate_in_selection: duplicate,
        }
    }

    #[test]
    fn preview_counts_separate_addable_from_unavailable() {
        // Arrange
        let words = vec![
            word_with("手", true, Some("hand"), false),
            word_with("入れる", false, None, false),
            word_with("食べる", false, Some("eat"), false),
            // Дубли семейства не считаются ни в total, ни в unavailable.
            word_with("青", false, None, true),
        ];

        // Act
        let counts = preview_counts(&words);

        // Assert
        assert_eq!(
            counts,
            PreviewCounts {
                total: 3,
                addable: 1,
                unavailable: 1
            }
        );
    }

    #[test]
    fn apply_create_outcome_keeps_only_failed_selected() {
        // Arrange
        let words = vec![
            word_with("食べる", false, Some("eat"), false),
            word_with("飲む", false, Some("drink"), false),
        ];
        let selected = HashSet::from(["食べる".to_string(), "飲む".to_string()]);

        // Act
        let (words, selected) = apply_create_outcome(
            &words,
            &selected,
            &HashSet::from(["食べる".to_string()]),
            &HashSet::from(["飲む".to_string()]),
        );

        // Assert
        assert!(
            words[0].is_known,
            "created word becomes known in the preview"
        );
        assert!(!words[1].is_known, "failed word stays new");
        assert_eq!(selected, HashSet::from(["飲む".to_string()]));
    }

    #[test]
    fn format_preview_summary_omits_the_zero_unavailable_part() {
        // Arrange
        let found = "Found {words}: can add {addable}, {unavailable} without a dictionary entry";
        let found_all = "Found {words}: can add {addable}";

        // Act + Assert
        assert_eq!(
            format_preview_summary(found, found_all, "80 words", 80, 0),
            "Found 80 words: can add 80"
        );
        assert_eq!(
            format_preview_summary(found, found_all, "80 words", 70, 10),
            "Found 80 words: can add 70, 10 without a dictionary entry"
        );
    }

    #[test]
    fn format_create_outcome_reports_every_word_and_sync_state() {
        // Arrange
        let template = "Created {created}, skipped {skipped}, failed {failed}";

        // Act + Assert
        assert_eq!(
            format_create_outcome(template, "not synced", 24, 2, 0, false),
            "Created 24, skipped 2, failed 0"
        );
        assert_eq!(
            format_create_outcome(template, "not synced", 24, 2, 1, true),
            "Created 24, skipped 2, failed 1. not synced"
        );
    }

    #[rstest]
    #[case::initial_input(0, false, AnalysisStage::Input)]
    #[case::analyzing(0, true, AnalysisStage::Analyzing)]
    #[case::analyzing_with_prior_words(2, true, AnalysisStage::Analyzing)]
    #[case::empty_results_fall_back_to_input(0, false, AnalysisStage::Input)]
    #[case::preview_with_words(3, false, AnalysisStage::Preview)]
    fn analysis_stage_decision(
        #[case] words_count: usize,
        #[case] is_analyzing: bool,
        #[case] expected: AnalysisStage,
    ) {
        assert_eq!(analysis_stage(words_count, is_analyzing), expected);
    }
}
