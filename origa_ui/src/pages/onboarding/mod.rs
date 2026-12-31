mod onboarding_actions;
pub(crate) mod onboarding_state;

pub(crate) mod apps_step;
pub(crate) mod intro_step;
pub(crate) mod jlpt_step;
pub(crate) mod load_step;
#[cfg(all(target_arch = "wasm32", test))]
#[allow(clippy::unwrap_used, clippy::expect_used)]
// WASM test module: its helpers sit outside `#[test]` bodies, which clippy.toml exempts
mod onboarding_wasm_tests;
mod progress;
mod scoring_card_view;
mod scoring_finish_button;
mod scoring_helpers;
mod scoring_mark_all;
mod scoring_progress;
mod scoring_step;
mod summary_step;
mod telemetry;

use crate::i18n::{
    I18nContext, Locale, locale_code, locale_to_native_language, native_language_to_locale, t,
    td_string, use_i18n,
};
use crate::loaders::WellKnownSetLoaderImpl;
use crate::repository::HybridUserRepository;
use crate::ui_components::{
    Button, ButtonVariant, CardLayout, CardLayoutSize, Modal, PageLayout, PageLayoutVariant,
    Spinner, Stepper, StepperStep, Text, TextSize, ToastContainer, ToastData, TypographyVariant,
};
use crate::utils::display_name::editable_username_for;
use apps_step::AppsStep;
use intro_step::IntroStep;
use jlpt_step::JlptStep;
use leptos::prelude::*;
use leptos::task::spawn_local;
use leptos_router::hooks::use_navigate;
use load_step::LoadStep;
use onboarding_actions::{
    create_on_finish_callback, create_on_skip_callback, create_on_start_import_callback,
    create_save_intro_username_callback,
};
use onboarding_state::{OnboardingState, OnboardingStep};
use origa::domain::NativeLanguage;
use origa::domain::User;
use origa::traits::UserRepository;
use origa::use_cases::{ImportPhase, ImportProgressEvent, UpdateUserProfileUseCase};
use progress::ProgressStep;
use scoring_finish_button::ScoringFinishButton;
use scoring_mark_all::KnowAllButton;
use scoring_step::ScoringStep;
use summary_step::SummaryStep;
use telemetry::{track_step_complete, track_step_start};

/// Which destructive action is awaiting confirmation in the modal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PendingAction {
    KnowAll,
    Skip,
    IntroSkip,
}

/// Renders one import progress tick as a localized status line, e.g.
/// "Загрузка наборов 24/184…". Counting phases interpolate `{done}`/`{total}`;
/// if a locale drifted from the placeholder contract, the raw counters are
/// appended instead of rendering the untouched braces. Indeterminate phases
/// (Saving) use a bare label.
fn import_progress_line(i18n: I18nContext<Locale>, event: ImportProgressEvent) -> String {
    let progress = i18n.get_keys_untracked().onboarding().import_progress();
    let template = match event.phase {
        ImportPhase::FetchSets => progress.fetch_sets().inner().to_string(),
        ImportPhase::Vocabulary => progress.vocabulary().inner().to_string(),
        ImportPhase::Grammar => progress.grammar().inner().to_string(),
        ImportPhase::Kanji => progress.kanji().inner().to_string(),
        ImportPhase::Saving => progress.saving().inner().to_string(),
    };
    let counted = event.phase != ImportPhase::Saving;
    if counted && !(template.contains("{done}") && template.contains("{total}")) {
        // Locale lost its placeholders — degrade to appended raw counters
        // rather than rendering "{done}/{total}" verbatim.
        return format!("{template} {}/{}", event.done, event.total);
    }
    template
        .replace("{done}", &event.done.to_string())
        .replace("{total}", &event.total.to_string())
}

/// Visual state of the import progress bar under the import button. The bar
/// renders from the importing flag (not from event presence): the tokenizer
/// warmup before the first tick can last minutes, and the bar must already
/// be visible — indeterminate — in that window. The `Saving` phase and a
/// zero-total tick have no countable value either.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ImportProgressBarState {
    Hidden,
    Indeterminate,
    Counted {
        done: usize,
        total: usize,
        percent: usize,
    },
}

fn import_progress_bar_state(
    is_importing: bool,
    event: Option<ImportProgressEvent>,
) -> ImportProgressBarState {
    if !is_importing {
        return ImportProgressBarState::Hidden;
    }
    match event {
        Some(event) if event.phase != ImportPhase::Saving && event.total > 0 => {
            let percent = (event.done * 100 / event.total).min(100);
            ImportProgressBarState::Counted {
                done: event.done,
                total: event.total,
                percent,
            }
        },
        _ => ImportProgressBarState::Indeterminate,
    }
}

#[component]
pub fn Onboarding() -> impl IntoView {
    let i18n = use_i18n();
    let current_locale: RwSignal<Locale> = RwSignal::new(i18n.get_locale_untracked());
    let selected_language: RwSignal<NativeLanguage> =
        RwSignal::new(locale_to_native_language(&i18n.get_locale_untracked()));

    let repository = expect_context::<HybridUserRepository>();
    let navigate = use_navigate();
    let navigate_for_init = navigate.clone();
    let navigate_for_skip = navigate.clone();
    let navigate_for_finish = navigate.clone();

    let state = RwSignal::new(OnboardingState::new());
    // Level chosen on the JLPT step, for the `jlpt` event property of the
    // telemetry (uwuwu#3140). Untracked reads happen in callbacks that run
    // outside the reactive owner.
    let event_jlpt = Memo::new(move |_| state.get().selected_level);
    let current_user: RwSignal<Option<User>> = RwSignal::new(None);
    // Display name typed on the intro step; prefilled from the profile once
    // the user loads. Stays empty for Apple relay emails (no usable default)
    // — the input's placeholder asks the question instead.
    let intro_username: RwSignal<String> = RwSignal::new(String::new());
    let sets_loaded = RwSignal::new(false);
    let is_loading = RwSignal::new(true);
    let is_importing = RwSignal::new(false);
    // Current tick of the import pipeline (phase + counters), rendered as a
    // live progress line under the import button while `is_importing` holds.
    let import_progress: RwSignal<Option<ImportProgressEvent>> = RwSignal::new(None);
    let is_finishing = RwSignal::new(false);
    // True while the skip save_sync checkpoint is in flight: disables both
    // skip buttons (intro + scoring) to block double submits, un-sticks on
    // failure so the user can retry (pattern: is_importing).
    let is_skipping = RwSignal::new(false);
    // Error toasts for failed checkpoints (skip / import). Rendered by the
    // page-local ToastContainer below.
    let toasts: RwSignal<Vec<ToastData>> = RwSignal::new(Vec::new());
    let disposed = StoredValue::new(());
    let mark_all_trigger: RwSignal<u32> = RwSignal::new(0);
    let scoring_completed: RwSignal<bool> = RwSignal::new(false);
    let lang_initialized = RwSignal::new(false);

    // Confirm-modal open state. When `true`, the modal shows the confirmation
    // for whichever action was last requested.
    let confirm_modal_open: RwSignal<bool> = RwSignal::new(false);
    let pending_scoring_action: RwSignal<Option<PendingAction>> = RwSignal::new(None);

    provide_context(state);

    let i18n_for_lang = i18n;
    let locale_for_sync = current_locale;
    Effect::new(move |_| {
        let lang = selected_language.get();
        let locale = native_language_to_locale(&lang);
        i18n_for_lang.set_locale(locale);
        locale_for_sync.set(locale);
    });

    let lang_for_init = selected_language;
    let current_user_for_lang = current_user;
    let lang_init_flag = lang_initialized;
    Effect::new(move |_| {
        if let Some(user) = current_user_for_lang.get() {
            lang_for_init.set(*user.native_language());
            lang_init_flag.set(true);
        }
    });

    let disposed_for_lang = disposed;
    let repo_for_lang = repository.clone();
    let lang_signal_for_save = selected_language;
    let current_user_for_save = current_user;
    let lang_init_flag_for_save = lang_initialized;
    Effect::new(move |_| {
        let lang = lang_signal_for_save.get();
        if !lang_init_flag_for_save.get() {
            return;
        }
        let disposed = disposed_for_lang;
        let repo = repo_for_lang.clone();
        let current_user = current_user_for_save;
        spawn_local(async move {
            if disposed.is_disposed() {
                return;
            }
            if let Some(user) = current_user.get_untracked() {
                let use_case = UpdateUserProfileUseCase::new(&repo);
                let daily_load = *user.daily_load();
                let telegram_id = user.telegram_user_id().copied();
                if let Err(e) = use_case.execute(lang, daily_load, telegram_id, None).await {
                    tracing::error!("Failed to save language on onboarding: {:?}", e);
                }
            }
        });
    });

    let steps: Signal<Vec<StepperStep>> = Signal::derive(move || {
        let locale = current_locale.get();
        vec![
            StepperStep {
                number: 1,
                label: td_string!(locale, onboarding.steps.greeting).to_string(),
            },
            StepperStep {
                number: 2,
                label: td_string!(locale, onboarding.steps.pace).to_string(),
            },
            StepperStep {
                number: 3,
                label: td_string!(locale, onboarding.steps.level).to_string(),
            },
            StepperStep {
                number: 4,
                label: td_string!(locale, onboarding.steps.apps).to_string(),
            },
            StepperStep {
                number: 5,
                label: td_string!(locale, onboarding.steps.progress).to_string(),
            },
            StepperStep {
                number: 6,
                label: td_string!(locale, onboarding.steps.import).to_string(),
            },
            StepperStep {
                number: 7,
                label: td_string!(locale, onboarding.steps.scoring).to_string(),
            },
        ]
    });

    let active_step: RwSignal<usize> = RwSignal::new(0);

    Effect::new(move |_| {
        let step = state.get().current_step;
        active_step.set(step.as_usize());

        // Scroll to top on every step change so the user always sees the
        // beginning of the step content — especially important for the
        // Summary step whose accordion can leave the page scrolled far
        // down from the previous step.
        if let Some(window) = web_sys::window() {
            window.scroll_to_with_x_and_y(0.0, 0.0);
        }
    });

    // Step telemetry (issue #774): every entry into a step emits
    // `onboarding_<step>_start` — mount, forward/back navigation and the
    // resume jump all included (attempt semantics, ADR-054 §5.1). The Memo
    // gates the effect on the step VALUE: a plain-struct signal notifies on
    // every intra-step mutation (daily-load pick, JLPT choice, app toggles),
    // and those must not re-fire the start event. Locale is read untracked,
    // so flipping the language on the intro step never re-fires it either.
    let current_step = Memo::new(move |_| state.get().current_step);
    let i18n_for_step_start = i18n;
    Effect::new(move |_| {
        let step = current_step.get();
        let locale = locale_code(&i18n_for_step_start.get_locale_untracked());
        track_step_start(step, locale, event_jlpt.get_untracked());
    });

    let repo_for_init = repository.clone();
    let loader = WellKnownSetLoaderImpl::new();
    let initialized = RwSignal::new(false);

    Effect::new(move |_| {
        if initialized.get() {
            return;
        }
        initialized.set(true);

        let repo = repo_for_init.clone();
        let loader = loader.clone();
        let nav = navigate_for_init.clone();
        spawn_local(async move {
            match repo.get_current_user().await {
                Ok(Some(user)) => {
                    if disposed.is_disposed() {
                        return;
                    }
                    intro_username.set(editable_username_for(user.username(), user.email()));
                    current_user.set(Some(user.clone()));
                    if user.is_onboarding_completed() {
                        nav("/home", Default::default());
                        return;
                    }
                    // Resume mid-flight onboarding (after app restart): if
                    // sets have already been imported, jump straight to the
                    // scoring step instead of forcing the user to walk through
                    // the intro/jlpt/apps flow again.
                    if !user.imported_sets().is_empty() {
                        state.update(|s| {
                            s.current_step = OnboardingStep::Scoring;
                        });
                    }
                },
                Ok(None) => {
                    tracing::warn!("Onboarding: user not found");
                    nav("/login", Default::default());
                    return;
                },
                Err(e) => {
                    tracing::error!("Onboarding: get_current_user error: {:?}", e);
                    nav("/login", Default::default());
                    return;
                },
            };

            match loader.load_meta_list().await {
                Ok(meta_list) => {
                    if disposed.is_disposed() {
                        return;
                    }
                    state.update(|s| {
                        s.set_available_sets(meta_list);
                        sets_loaded.set(true);
                    });
                },
                Err(e) => {
                    tracing::error!("Onboarding: load_meta_list error: {:?}", e);
                },
            }
            is_loading.set(false);
        });
    });

    let save_intro_username =
        create_save_intro_username_callback(repository.clone(), intro_username);

    let on_next = Callback::new(move |_: ()| {
        // Leaving the intro step commits the display name (fire-and-forget:
        // the name is optional, failures are logged inside the callback).
        if matches!(state.get_untracked().current_step, OnboardingStep::Intro) {
            save_intro_username.run(());
        }
        // The step being left is the one whose Next was clicked. Scoring
        // has no Next button; its completion is the programmatic
        // `onboarding_complete` at the finish callback entry (ADR-054
        // §5.1), so it is excluded here.
        let completed_step = state.get_untracked().current_step;
        if !matches!(completed_step, OnboardingStep::Scoring) {
            let locale = locale_code(&i18n.get_locale_untracked());
            track_step_complete(completed_step, locale, event_jlpt.get_untracked());
        }
        state.update(|s| {
            s.go_to_next_step();
        });
    });

    let on_prev = Callback::new(move |_: ()| {
        state.update(|s| {
            s.go_to_prev_step();
        });
    });

    let on_skip = create_on_skip_callback(
        repository.clone(),
        state,
        is_skipping,
        toasts,
        i18n,
        disposed,
        navigate_for_skip,
    );

    let on_finish = create_on_finish_callback(
        repository.clone(),
        is_finishing,
        i18n,
        event_jlpt,
        disposed,
        navigate_for_finish,
    );

    let on_start_import = create_on_start_import_callback(
        repository,
        state,
        is_importing,
        import_progress,
        toasts,
        i18n,
        disposed,
    );

    let can_proceed = Memo::new(move |_| state.get().can_proceed());

    view! {
        <PageLayout variant=PageLayoutVariant::Full test_id="onboarding-page">
            <CardLayout size=CardLayoutSize::Adaptive class="py-6" test_id="onboarding-card">
                <Show when=move || is_loading.get()>
                    <div class="flex-1 flex flex-col items-center justify-center py-8 gap-4">
                        <Spinner test_id="onboarding-spinner" />
                        <Text size=TextSize::Small variant=TypographyVariant::Muted test_id=Signal::derive(|| "onboarding-loading-text".to_string())>
                            {t!(i18n, onboarding.loading)}
                        </Text>
                    </div>
                </Show>

                <Show when=move || !is_loading.get()>
                    <div class="onboarding-container">
                        <Stepper steps=steps active=active_step test_id="onboarding-stepper" />

                        <div class="onboarding-content mt-8">
                            <Show when=move || matches!(state.get().current_step, OnboardingStep::Intro)>
                                <IntroStep selected_language=selected_language username=intro_username test_id=Signal::derive(|| "onboarding-intro-step".to_string()) />
                            </Show>

                            <Show when=move || matches!(state.get().current_step, OnboardingStep::Load)>
                                <LoadStep test_id=Signal::derive(|| "onboarding-load-step".to_string()) />
                            </Show>

                            <Show when=move || matches!(state.get().current_step, OnboardingStep::Jlpt)>
                                <JlptStep test_id=Signal::derive(|| "onboarding-jlpt-step".to_string()) />
                            </Show>

                            <Show when=move || matches!(state.get().current_step, OnboardingStep::Apps)>
                                <AppsStep test_id=Signal::derive(|| "onboarding-apps-step".to_string()) />
                            </Show>

                            <Show when=move || matches!(state.get().current_step, OnboardingStep::Progress)>
                                <ProgressStep test_id=Signal::derive(|| "onboarding-progress-step".to_string()) />
                            </Show>

                            <Show when=move || matches!(state.get().current_step, OnboardingStep::Summary)>
                                <SummaryStep is_importing test_id=Signal::derive(|| "onboarding-summary-step".to_string()) />
                            </Show>

                            <Show when=move || matches!(state.get().current_step, OnboardingStep::Scoring)>
                                <ScoringStep test_id=Signal::derive(|| "onboarding-scoring-step".to_string()) mark_all_trigger=mark_all_trigger scoring_completed=scoring_completed />
                            </Show>
                        </div>

                        <div
                            class=move || {
                                let mut class = "onboarding-actions mt-8 flex justify-between".to_string();
                                if matches!(state.get().current_step, OnboardingStep::Scoring) {
                                    class.push_str(" onboarding-actions--idle");
                                }
                                class
                            }
                            data-testid="onboarding-actions"
                        >
                            <div>
                                <Show when=move || state.get().is_first_step()>
                                    <Button
                                        variant=ButtonVariant::Ghost
                                        on_click=Callback::new(move |_: leptos::ev::MouseEvent| {
                                            pending_scoring_action.set(Some(PendingAction::IntroSkip));
                                            confirm_modal_open.set(true);
                                        })
                                        disabled=Signal::derive(move || is_skipping.get())
                                        attr:data-loading=Signal::derive(move || is_skipping.get().to_string())
                                        test_id="onboarding-skip"
                                    >
                                        {t!(i18n, onboarding.skip)}
                                    </Button>
                                </Show>

                                <Show when=move || !state.get().is_first_step()
                                    && !matches!(state.get().current_step, OnboardingStep::Scoring)
                                >
                                    <Button
                                        variant=ButtonVariant::Ghost
                                        on_click=Callback::new(move |_: leptos::ev::MouseEvent| {
                                            on_prev.run(());
                                        })
                                        test_id="onboarding-prev"
                                    >
                                        {t!(i18n, onboarding.back)}
                                    </Button>
                                </Show>
                            </div>

                            <div class="flex flex-col items-end gap-2">
                                <Show when=move || !matches!(state.get().current_step, OnboardingStep::Summary)
                                    && !matches!(state.get().current_step, OnboardingStep::Scoring)
                                >
                                    <Button
                                        variant=ButtonVariant::Olive
                                        on_click=Callback::new(move |_: leptos::ev::MouseEvent| {
                                            on_next.run(());
                                        })
                                        disabled=Signal::derive(move || !can_proceed.get())
                                        test_id="onboarding-next"
                                    >
                                        {t!(i18n, onboarding.next)}
                                    </Button>
                                </Show>

                                <Show when=move || matches!(state.get().current_step, OnboardingStep::Summary)>
                                    <Button
                                        variant=ButtonVariant::Olive
                                        on_click=Callback::new(move |_: leptos::ev::MouseEvent| {
                                            on_start_import.run(());
                                        })
                                        disabled=Signal::derive(move || is_importing.get() || !can_proceed.get())
                                        class="onboarding-import-btn"
                                        test_id="onboarding-import"
                                        attr:data-loading=Signal::derive(move || is_importing.get().to_string())
                                    >
                                        {move || if is_importing.get() { t!(i18n, onboarding.importing).into_any() } else { t!(i18n, onboarding.start_import).into_any() }}
                                    </Button>

                                    <Show when=move || is_importing.get()>
                                        {move || {
                                            match import_progress_bar_state(is_importing.get(), import_progress.get()) {
                                                ImportProgressBarState::Hidden => ().into_any(),
                                                ImportProgressBarState::Indeterminate => view! {
                                                    <div
                                                        class="onboarding-import-progress"
                                                        data-testid="onboarding-import-progress-bar"
                                                        role="progressbar"
                                                    >
                                                        <div class="progress-track">
                                                            <div class="progress-fill progress-fill--indeterminate"></div>
                                                        </div>
                                                    </div>
                                                }.into_any(),
                                                ImportProgressBarState::Counted { done, total, percent } => view! {
                                                    <div
                                                        class="onboarding-import-progress"
                                                        data-testid="onboarding-import-progress-bar"
                                                        role="progressbar"
                                                        aria-valuemin="0"
                                                        aria-valuemax=total.to_string()
                                                        aria-valuenow=done.min(total).to_string()
                                                    >
                                                        <div class="progress-track">
                                                            <div
                                                                class="progress-fill"
                                                                style=format!("--progress-width: {percent}%")
                                                            ></div>
                                                        </div>
                                                    </div>
                                                }.into_any(),
                                            }
                                        }}
                                    </Show>

                                    <Show when=move || is_importing.get() && import_progress.get().is_some()>
                                        <Text size=TextSize::Small variant=TypographyVariant::Muted test_id=Signal::derive(|| "onboarding-import-progress".to_string())>
                                            {move || {
                                                import_progress
                                                    .get()
                                                    .map(|event| import_progress_line(i18n, event))
                                                    .unwrap_or_default()
                                            }}
                                        </Text>
                                    </Show>
                                </Show>
                            </div>
                        </div>

                        // Scoring step actions are on a separate row below
                        // the card so they don't sit adjacent to the Know /
                        // Don't-Know buttons — reducing accidental taps on
                        // Skip / Know-All.
                        <Show when=move || matches!(state.get().current_step, OnboardingStep::Scoring)>
                            <div class=move || format!("mt-4 flex items-center {}", if scoring_completed.get() { "justify-end" } else { "justify-between" })>
                                <Show when=move || !scoring_completed.get()>
                                    <Button
                                        variant=ButtonVariant::Ghost
                                        on_click=Callback::new(move |_: leptos::ev::MouseEvent| {
                                            pending_scoring_action.set(Some(PendingAction::Skip));
                                            confirm_modal_open.set(true);
                                        })
                                        disabled=Signal::derive(move || is_skipping.get())
                                        attr:data-loading=Signal::derive(move || is_skipping.get().to_string())
                                        test_id="onboarding-skip-scoring"
                                    >
                                        {t!(i18n, onboarding.skip)}
                                    </Button>
                                </Show>

                                <div>
                                    <Show when=move || !scoring_completed.get()>
                                        <KnowAllButton
                                            on_mark_all=Callback::new(move |()| {
                                                pending_scoring_action.set(Some(PendingAction::KnowAll));
                                                confirm_modal_open.set(true);
                                            })
                                        />
                                    </Show>

                                    <Show when=move || scoring_completed.get()>
                                        <ScoringFinishButton
                                            is_finishing
                                            on_finish
                                            test_id="onboarding-finish"
                                        />
                                    </Show>
                                </div>
                            </div>

                        </Show>

                        // Confirmation modal for destructive actions (skip
                        // onboarding, skip scoring, mark-all-known). Available
                        // on all steps so the Intro skip and scoring actions
                        // share one modal component.
                        <Modal
                                is_open=confirm_modal_open
                                title=Signal::derive(move || {
                                    let locale = i18n.get_locale();
                                    match pending_scoring_action.get() {
                                        Some(PendingAction::KnowAll) => {
                                            td_string!(locale, onboarding.scoring.know_all_confirm_title).to_string()
                                        },
                                        Some(PendingAction::Skip) => {
                                            td_string!(locale, onboarding.scoring.skip_confirm_title).to_string()
                                        },
                                        Some(PendingAction::IntroSkip) => {
                                            td_string!(locale, onboarding.intro.skip_confirm_title).to_string()
                                        },
                                        None => String::new(),
                                    }
                                })
                                test_id=Signal::derive(|| "onboarding-confirm".to_string())
                                class=Signal::derive(|| "onboarding-confirm-modal".to_string())
                                footer=std::sync::Arc::new(move || {
                                    view! {
                                    <div class="flex justify-end gap-3 onboarding-confirm-actions">
                                        <Button
                                            variant=ButtonVariant::Default
                                            on_click=Callback::new(move |_: leptos::ev::MouseEvent| {
                                                pending_scoring_action.set(None);
                                                confirm_modal_open.set(false);
                                            })
                                            test_id="onboarding-confirm-cancel"
                                        >
                                            {move || {
                                                let locale = i18n.get_locale();
                                                td_string!(locale, onboarding.scoring.cancel).to_string().into_any()
                                            }}
                                        </Button>
                                        <Button
                                            variant=ButtonVariant::Olive
                                            on_click=Callback::new(move |_: leptos::ev::MouseEvent| {
                                                // The modal closes synchronously on the first
                                                // click, but a double-click can still land here
                                                // before unmount: gate on the in-flight flag so
                                                // only one skip checkpoint can be started.
                                                if is_skipping.get() {
                                                    return;
                                                }
                                                let action = pending_scoring_action.get();
                                                pending_scoring_action.set(None);
                                                confirm_modal_open.set(false);
                                                match action {
                                                    Some(PendingAction::KnowAll) => {
                                                        mark_all_trigger.update(|n| *n += 1);
                                                    },
                                                    Some(PendingAction::Skip) => {
                                                        on_skip.run(());
                                                    },
                                                    Some(PendingAction::IntroSkip) => {
                                                        on_skip.run(());
                                                    },
                                                    None => {},
                                                }
                                            })
                                            test_id="onboarding-confirm-ok"
                                        >
                                            {move || {
                                                let locale = i18n.get_locale();
                                                td_string!(locale, onboarding.scoring.confirm).to_string().into_any()
                                            }}
                                        </Button>
                                    </div>
                                    }
                                    .into_any()
                                })
                            >
                                <div class="flex flex-col gap-4">
                                    <Text size=TextSize::Small variant=TypographyVariant::Muted>
                                        {move || {
                                            let locale = i18n.get_locale();
                                            match pending_scoring_action.get() {
                                                Some(PendingAction::KnowAll) => {
                                                    td_string!(locale, onboarding.scoring.know_all_confirm_body).to_string()
                                                },
                                                Some(PendingAction::Skip) => {
                                                    td_string!(locale, onboarding.scoring.skip_confirm_body).to_string()
                                                },
                                                Some(PendingAction::IntroSkip) => {
                                                    td_string!(locale, onboarding.intro.skip_confirm_body).to_string()
                                                },
                                                None => String::new(),
                                            }
                                        }}
                                    </Text>
                                </div>
                            </Modal>

                        <ToastContainer toasts=toasts duration_ms=5000 test_id="onboarding-toasts" />
                    </div>
                </Show>
            </CardLayout>
        </PageLayout>
    }
}
