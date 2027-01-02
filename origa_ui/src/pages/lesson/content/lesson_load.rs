//! The lesson load effect: on every reload trigger, build the
//! acquaintance hand (when the mode allows one) and the lesson
//! itself, publishing both into the context signals. Unscoped with
//! disposed guards after every await (see the effect body).

use leptos::prelude::*;
use leptos::task::spawn_local;
use origa::domain::{LessonEmptyDiagnosis, NativeLanguage, diagnose_empty_lesson};

use super::super::acquaintance_state::{
    AcquaintanceContext, AcquaintanceSlideData, AcquaintanceStage, AcquaintanceState,
};
use super::super::lesson_state::{LessonMode, LessonState};
use super::hand_selection::{publish_built_hand, select_acquaintance_hand};
use crate::repository::HybridUserRepository;
use crate::repository::lesson_content::LoaderLessonContentSource;
use crate::store::auth_store::AuthStore;
use origa::traits::UserRepository;
use origa::use_cases::BuildLessonUseCase;

/// Signals the load effect reads and writes, bundled at the call site.
pub(super) struct LessonLoadSignals {
    pub reload_trigger: RwSignal<u32>,
    pub is_loading: RwSignal<bool>,
    pub is_syncing_cards: RwSignal<bool>,
    pub error_message: RwSignal<Option<String>>,
    pub empty_diagnosis: RwSignal<Option<LessonEmptyDiagnosis>>,
    pub pending_empty_diagnosis: RwSignal<Option<LessonEmptyDiagnosis>>,
    pub acq_state_signal: RwSignal<AcquaintanceState>,
    pub acq_slides_signal: RwSignal<Vec<AcquaintanceSlideData>>,
    pub lesson_state: RwSignal<LessonState>,
    pub lesson_query: StoredValue<String>,
    pub resolved_mode: StoredValue<LessonMode>,
    pub native_language: RwSignal<NativeLanguage>,
    pub is_disposed: StoredValue<()>,
}

pub(super) fn spawn_lesson_load_effect(
    auth_store: AuthStore,
    repository: HybridUserRepository,
    acq_ctx: AcquaintanceContext,
    i18n: leptos_i18n::I18nContext<crate::i18n::Locale>,
    signals: LessonLoadSignals,
) {
    let LessonLoadSignals {
        reload_trigger,
        is_loading,
        is_syncing_cards,
        error_message,
        empty_diagnosis,
        pending_empty_diagnosis,
        acq_state_signal,
        acq_slides_signal,
        lesson_state,
        lesson_query,
        resolved_mode,
        native_language,
        is_disposed,
    } = signals;
    let acq_hand_active = move || {
        acq_state_signal
            .with(|state| state.stage != AcquaintanceStage::Inactive && state.hand.is_some())
    };

    Effect::new(move |_| {
        reload_trigger.get();

        if !auth_store.is_all_data_loaded().get() {
            return;
        }

        let repo = repository.clone();
        let acq_ctx_for_build = acq_ctx.clone();
        // Unscoped with disposed guards (NOT scoped): the ambient owner
        // here is the effect's RUN owner — scoping would cancel an
        // in-flight reload whenever the effect reruns (dictionary-loading
        // flips), stalling the lesson. The task must span effect runs, so
        // it stays unscoped and every post-await signal read is fenced by
        // the is_disposed sentinel instead (disposed-signal fix: reads of
        // disposed signals panic; writes are silent no-ops).
        spawn_local(async move {
            if is_disposed.is_disposed() {
                return;
            }
            is_loading.set(true);
            error_message.set(None);
            empty_diagnosis.set(None);
            pending_empty_diagnosis.set(None);
            acq_state_signal.update(|state| *state = Default::default());
            // A new session starts with an empty lesson state: the previous
            // session's review_count must not leak into the next completion
            // screen (stale counts would misrender the stats and falsely
            // satisfy the store-review card-count guard, ADR-062). Safe
            // because every reload trigger has already set is_completed=false
            // — the complete screen is unmounted and no one reads
            // review_count while is_loading=true.
            lesson_state.set(LessonState::default());

            let (hand_randomizer, hand_order, hand_user_snapshot, jlpt_content) =
                select_acquaintance_hand(&repo, &lesson_query, &resolved_mode).await;

            // Продвинутый поток знакомства и свежий монетный — в контекст
            // одной установкой до показа руки (см. select_acquaintance_hand).
            // The hand selection awaits above: fence the disposed window
            // before the first read past them (rule 3, uwuwu#3273).
            if is_disposed.is_disposed() {
                return;
            }
            acq_ctx_for_build.set_randomizers(
                hand_randomizer,
                lesson_query
                    .with_value(|query| super::super::lesson_seed::lesson_coin_randomizer(query)),
            );

            if !publish_built_hand(
                &hand_order,
                &hand_user_snapshot,
                native_language,
                &i18n,
                acq_state_signal,
                acq_slides_signal,
                is_disposed,
            ) {
                return;
            }

            let new_card_policy = origa::domain::NewCardPolicy::Exclude;
            // One randomizer for the whole build: the use case and the
            // phrase view refresh inside it draw from the same stream.
            let mut lesson_randomizer = lesson_query
                .with_value(|query| super::super::lesson_seed::lesson_randomizer(query));
            // Selection, easiest examples, phrase cleanup and phrase view
            // refresh run in one use case (uwuwu#3104, UC-3104-4). Only a
            // selection failure is an error; the other steps degrade with
            // a log and the lesson is still published.
            let built_lesson = BuildLessonUseCase::new(&repo, &LoaderLessonContentSource)
                .execute(
                    new_card_policy,
                    jlpt_content,
                    &mut lesson_randomizer,
                    native_language.get_untracked(),
                )
                .await;

            if is_disposed.is_disposed() {
                return;
            }

            match built_lesson {
                Ok(built) => {
                    let lesson_data = built.lesson;
                    // The lesson's resources go to the head of the background
                    // pre-cache queue (uwuwu#3486).
                    crate::loaders::card_precache_loader::prioritize_lesson_cards(
                        &lesson_data
                            .cards
                            .iter()
                            .map(|(_, lesson_card)| lesson_card.card().clone())
                            .collect::<Vec<_>>(),
                    );
                    // Warm the sentence cache for every example slot —
                    // card renders never wait on the network mid-lesson.
                    super::super::example_selection::prefetch_example_sentences(&lesson_data.cards);

                    let card_ids = lesson_data.card_ids();
                    let cards = lesson_data.cards_map();
                    let core_count = lesson_data.core_count;
                    if cards.is_empty() {
                        // `lesson.no_cards` remains the fallback ONLY for
                        // feature-gated modes (grammar practice): their
                        // emptiness has different causes the Normal-mode
                        // diagnosis does not model.
                        #[cfg(feature = "grammar_practice_lesson_mode")]
                        let is_gated_mode = matches!(
                            resolved_mode.get_value(),
                            LessonMode::GrammarPractice { .. }
                        );
                        #[cfg(not(feature = "grammar_practice_lesson_mode"))]
                        let is_gated_mode = false;

                        if is_gated_mode {
                            error_message.set(Some(
                                i18n.get_keys_untracked()
                                    .lesson()
                                    .no_cards()
                                    .inner()
                                    .to_string(),
                            ));
                        } else {
                            // Single extra fetch, only on the (rare) empty
                            // path: the diagnosis needs the user's daily
                            // load, which the lesson selection did not carry.
                            let diagnosis = match repo.get_current_user().await {
                                Ok(Some(user)) => Some(diagnose_empty_lesson(
                                    user.knowledge_set(),
                                    *user.daily_load(),
                                )),
                                Ok(None) => {
                                    tracing::warn!(
                                        "Empty lesson diagnosis degraded: no current user"
                                    );
                                    Some(LessonEmptyDiagnosis::default())
                                },
                                Err(e) => {
                                    tracing::warn!("Empty lesson diagnosis degraded: {e}");
                                    Some(LessonEmptyDiagnosis::default())
                                },
                            };
                            if is_disposed.is_disposed() {
                                return;
                            }
                            if acq_hand_active() {
                                // Рука активна: пустое ревью не прячут её —
                                // диагноз откладывается до закрытия руки.
                                pending_empty_diagnosis.set(diagnosis);
                            } else {
                                empty_diagnosis.set(diagnosis);
                            }
                        }
                    } else {
                        lesson_state.set(LessonState {
                            mode: resolved_mode.get_value().clone(),
                            cards,
                            card_ids,
                            current_index: 0,
                            showing_answer: false,
                            review_count: 0,
                            selected_quiz_option: None,
                            selected_yesno_answer: None,
                            dont_know_selected: false,
                            core_count,
                            waiting_for_next: false,
                            pending_rating: None,
                            triad_outcomes: Vec::new(),
                        });
                    }
                },
                Err(e) => {
                    error_message.set(Some(
                        i18n.get_keys_untracked()
                            .lesson()
                            .load_error()
                            .inner()
                            .replace("{}", &e.to_string()),
                    ));
                },
            }

            is_loading.set(false);
            is_syncing_cards.set(false);
        });
    });
}
