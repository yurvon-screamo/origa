//! Part of `content.rs`, extracted without behavior change (uwuwu#3493).

use super::*;

#[component]
pub fn LessonContent() -> impl IntoView {
    let i18n = use_i18n();
    let repository = expect_context::<HybridUserRepository>();
    let auth_store = expect_context::<AuthStore>();

    #[cfg(feature = "grammar_practice_lesson_mode")]
    let resolved_mode: LessonMode = {
        let raw_query = web_sys::window()
            .and_then(|w| w.location().search().ok())
            .unwrap_or_default();
        parse_grammar_practice_query(&raw_query).unwrap_or_default()
    };
    #[cfg(not(feature = "grammar_practice_lesson_mode"))]
    let resolved_mode: LessonMode = LessonMode::default();

    let resolved_mode = StoredValue::new(resolved_mode);

    let lesson_query = StoredValue::new(super::super::lesson_seed::lesson_query());

    let lesson_state = RwSignal::new(LessonState::default());
    let is_loading = RwSignal::new(true);
    let is_completed = RwSignal::new(false);
    let error_message = RwSignal::new(None::<String>);
    let empty_diagnosis = RwSignal::new(None::<LessonEmptyDiagnosis>);
    // Диагноз пустого ревью при активной руке: показывается, когда рука
    // закроется и обычный урок остаётся пустым.
    let pending_empty_diagnosis = RwSignal::new(None::<LessonEmptyDiagnosis>);
    let reload_trigger = RwSignal::new(0u32);
    let is_muted = RwSignal::new(false);
    let is_syncing_cards = RwSignal::new(false);
    let known_kanji = RwSignal::new(HashSet::<char>::new());
    // get_locale_untracked: инициализация один раз при монтировании,
    // подписка не нужна (локаль меняется перезагрузкой) — иначе
    // console-warning о доступе вне реактивного контекста.
    let native_language = RwSignal::new(crate::i18n::locale_to_native_language(
        &i18n.get_locale_untracked(),
    ));

    let is_disposed = StoredValue::new(());
    provide_context(is_disposed);

    // uwuwu#3486: while a lesson is open the card pre-cache queue runs one
    // background request at a time instead of two. Direct calls, not an
    // Effect on a signal: an effect scheduled from `on_cleanup` is dropped
    // with its owner before it can restore the default (review round 1).
    crate::loaders::card_precache_queue::set_global_permits(
        crate::loaders::card_precache_queue::PERMITS_IN_LESSON,
    );
    on_cleanup(|| {
        crate::loaders::card_precache_queue::set_global_permits(
            crate::loaders::card_precache_queue::PERMITS_DEFAULT,
        )
    });

    Effect::new(move |_| {
        native_language.set(crate::i18n::locale_to_native_language(&i18n.get_locale()));
    });

    // Audio-driven mode of the CURRENT showing (AudioRecall with playable
    // audio, or an un-muted PhraseListen quiz), sampled once per card (see
    // LessonContext::audio_mode_active for the freeze rationale).
    let audio_mode_active = super::super::lesson_state::create_audio_mode_active(
        lesson_state,
        reload_trigger,
        is_muted,
        auth_store.is_pitch_audio_loaded,
        native_language,
    );

    let lesson_ctx = LessonContext {
        repository: repository.clone(),
        lesson_state,
        is_completed,
        reload_trigger,
        is_muted,
        known_kanji,
        native_language,
        audio_mode_active,
    };
    provide_context(lesson_ctx);

    {
        let acquaintance_state = RwSignal::new(AcquaintanceState::default());
        let acquaintance_slides = RwSignal::new(Vec::<AcquaintanceSlideData>::new());
        provide_context(AcquaintanceContext {
            repository: repository.clone(),
            state: acquaintance_state,
            slides: acquaintance_slides,
            known_kanji,
            native_language,
            current_card: RwSignal::new(None),
            showing_answer: RwSignal::new(false),
            audio_front: RwSignal::new(false),
            acquaintance_randomizer: std::sync::Arc::new(std::sync::Mutex::new(
                lesson_query.with_value(|query| {
                    super::super::lesson_seed::lesson_acquaintance_randomizer(query)
                }),
            )),
            coin_randomizer: std::sync::Arc::new(std::sync::Mutex::new(
                lesson_query
                    .with_value(|query| super::super::lesson_seed::lesson_coin_randomizer(query)),
            )),
        });
    }

    // Активна ли сейчас префаза руки — производное от стадии в домене.
    let acq_ctx = expect_context::<AcquaintanceContext>();
    let acq_state_signal = acq_ctx.state;
    let acq_slides_signal = acq_ctx.slides;
    let acq_hand_active = move || {
        acq_state_signal
            .with(|state| state.stage != AcquaintanceStage::Inactive && state.hand.is_some())
    };

    // Закрытие руки открывает обычный урок. Если ревью пусто, юзер
    // раньше получал два бесполезных слайда подряд — переходный экран
    // руки, затем полу-пустой empty-state урока (юзер-репорт): теперь
    // закрытие руки при пустом ревью завершает урок сразу — экран
    // завершения с «Следующий урок» / «На главную».
    {
        let pending = pending_empty_diagnosis;
        let diagnosis = empty_diagnosis;
        let completed = is_completed;
        Effect::new(move |_| {
            let stage_completed =
                acq_state_signal.with(|state| state.stage == AcquaintanceStage::Completed);
            if stage_completed && pending.get_untracked().is_some() {
                pending.set(None);
                completed.set(true);
                return;
            }
            // Fallback: рука ушла в Inactive с живым отложенным
            // диагнозом (прерывание) — штатный empty-state урока.
            if !acq_hand_active() && pending.get_untracked().is_some() {
                diagnosis.set(pending.get_untracked());
                pending.set(None);
            }
        });
    }

    let repo_for_user_data = repository.clone();
    Effect::new(move |_| {
        let repo = repo_for_user_data.clone();
        spawn_local(async move {
            if let Ok(Some(user)) = repo.get_current_user().await {
                if is_disposed.is_disposed() {
                    return;
                }
                known_kanji.set(user.knowledge_set().get_known_kanji());
            }
        });
    });

    Effect::new(move |_| {
        if !is_loading.get_untracked() {
            is_syncing_cards.set(true);
        }

        reload_trigger.set(reload_trigger.get_untracked() + 1);
    });

    super::part_c::spawn_lesson_load_effect(
        reload_trigger,
        auth_store,
        repository,
        acq_ctx,
        i18n,
        is_disposed,
        is_loading,
        is_completed,
        is_syncing_cards,
        error_message,
        empty_diagnosis,
        pending_empty_diagnosis,
        acq_state_signal,
        acq_slides_signal,
        acq_hand_active,
        lesson_state,
        lesson_query,
        resolved_mode,
        native_language,
    );

    // Мемоизированный гейт: Memo<bool> не уведомляет подписчиков при
    // true→true, поэтому Show не пересоздаёт AcquaintanceView на каждом
    // ответе тренировки (record_answer обновляет state, а с ним и условия).
    // Пересоздание сбрасывало локальные rotation_index/showing_answer
    // тренировки — порядок «хаотился» и смена стороны была недостижима.
    let show_acquaintance = Memo::new(move |_| {
        acq_hand_active()
            && !is_loading.get()
            && !is_completed.get()
            && error_message.get().is_none()
    });

    let show_lesson_content = move || {
        !acq_hand_active()
            && !is_loading.get()
            && !is_completed.get()
            && error_message.get().is_none()
            && empty_diagnosis.get().is_none()
    };

    view! {
        <LessonHeader />

        <Show when=move || is_loading.get()>
            <div data-testid="lesson-loading" class="flex-1 flex flex-col justify-center items-center py-8 gap-4">
                <Spinner test_id="lesson-spinner" />
                <Text size=TextSize::Default variant=TypographyVariant::Muted test_id="lesson-loading-text">
                    {t!(i18n, lesson.loading)}
                </Text>
            </div>
        </Show>

        <Show when=move || error_message.get().is_some() && !is_loading.get()>
            <div data-testid="lesson-error" class="flex-1 flex flex-col justify-center text-center py-8">
                <Text size=TextSize::Default variant=TypographyVariant::Muted>
                    {move || error_message.get().unwrap_or_default()}
                </Text>
            </div>
        </Show>

        <LessonEmptyState diagnosis=empty_diagnosis />

        <Show when=move || is_completed.get()>
            <LessonCompleteScreen
                is_completed
                review_count=lesson_state.get().review_count
            />
        </Show>

        <Show when=move || show_acquaintance.get()>
            <AcquaintanceView />
        </Show>

        <Show when=show_lesson_content>
            <div data-testid="lesson-content" class="relative px-0.5 sm:px-1 py-1 sm:py-2">
                <Show when=move || is_syncing_cards.get()>
                    <div data-testid="lesson-sync-indicator" class="absolute top-0 right-0 flex items-center gap-1 text-sm text-muted-foreground p-2">
                        <Spinner test_id="lesson-sync-spinner" class=Signal::derive(|| "".to_string()) size=Signal::derive(|| "sm".to_string()) />
                        {t!(i18n, lesson.syncing)}
                    </div>
                </Show>

                <LessonCardContainer />
            </div>
        </Show>
    }
}
