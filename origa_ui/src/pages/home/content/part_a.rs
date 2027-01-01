//! Part of `content.rs`, extracted without behavior change (uwuwu#3493).

use super::super::studied_today_examples::publish_studied_today;
use super::*;

#[component]
pub fn HomeContent(#[prop(optional, into)] test_id: Signal<String>) -> impl IntoView {
    let i18n = use_i18n();
    let test_id_val = move || {
        let val = test_id.get();
        if val.is_empty() { None } else { Some(val) }
    };

    let repository = expect_context::<HybridUserRepository>();

    let jlpt_progress = RwSignal::new(JlptProgress::new());
    let accuracy_series = RwSignal::new(AccuracySeries { days: Vec::new() });
    let activity_data = RwSignal::new(Vec::<ActivityDataPoint>::new());
    let native_language = RwSignal::new(NativeLanguage::English);
    let today_overview = RwSignal::new(TodayOverview::default());
    let new_cards = RwSignal::new(NewCardsHorizon::NextLesson);
    let recent_studied = RwSignal::new(Vec::<RecentlyStudiedItem>::new());
    let known_kanji: RwSignal<HashSet<char>> = RwSignal::new(HashSet::new());
    let forecast: RwSignal<CompletionForecast> = RwSignal::new(CompletionForecast::default());
    // JFT-Basic readiness (#760): None hides the card — no Irodori imports,
    // or the CDN catalog failed to load (offline paths stay quiet).
    let jft_coverage: RwSignal<Option<JftCoverage>> = RwSignal::new(None);

    let is_loading = RwSignal::new(true);
    let user_name: RwSignal<String> = RwSignal::new(String::new());
    let toasts: RwSignal<Vec<ToastData>> = RwSignal::new(Vec::new());
    let stats_painter = StoredValue::new(StatsPainter::None);
    let disposed = StoredValue::new(());

    let persist_user = move |repo: HybridUserRepository, user: origa::domain::User| {
        spawn_local(async move {
            if disposed.is_disposed() {
                return;
            }
            if let Err(e) = repo.save(&user).await {
                tracing::warn!("Failed to persist JLPT recalculation: {e}");
            }
        });
    };

    let repo_for_init = repository.clone();
    Effect::new(move |_| {
        let repo = repo_for_init.clone();
        spawn_local(async move {
            // The lesson-exit handoff wins when it is ready: its snapshot was
            // read in parallel with the navigation, so the stats paint on the
            // first render. Timeout/absent → the usual local read.
            let (read, from_handoff) = match take_handoff_bounded().await {
                Some(user) => (Ok(Some(user)), true),
                None => (repo.get_current_user().await, false),
            };

            match read {
                Ok(Some(mut user)) => {
                    if disposed.is_disposed() {
                        return;
                    }
                    let progress_before_recalc = user.jlpt_progress().clone();
                    recalculate_jlpt_progress_if_loaded(&mut user);
                    user_name.set(display_name_for(user.username(), user.email()));

                    // Diagnostics for the "stats stale until sync" report:
                    // which snapshot painted, how old it is, how many cards
                    // it carried.
                    tracing::info!(
                        source = if from_handoff { "lesson_handoff" } else { "local_read" },
                        updated_at = %user.updated_at(),
                        study_cards = user.knowledge_set().study_cards().len(),
                        "Home init stats snapshot"
                    );

                    if init_should_apply(stats_painter.get_value()) {
                        let ks = user.knowledge_set();
                        jlpt_progress.set(user.jlpt_progress().clone());
                        known_kanji.set(ks.get_known_kanji());
                        accuracy_series.set(compute_daily_accuracy(
                            ks.lesson_history(),
                            local_day::local_offset(),
                            Utc::now(),
                        ));
                        native_language.set(*user.native_language());
                        activity_data.set(compute_30day_chart_data(
                            ks.lesson_history(),
                            user.native_language(),
                        ));
                        today_overview.set(compute_today_overview(
                            ks,
                            ks.lesson_history(),
                            local_day::today_start(),
                        ));
                        new_cards.set(compute_new_cards_horizon(&user));
                        publish_studied_today(
                            recent_studied,
                            compute_studied_today(ks, user.native_language()),
                            *user.native_language(),
                            disposed,
                        );
                        forecast.set(compute_completion_forecast(
                            ks,
                            ks.lesson_history(),
                            user.native_language(),
                        ));
                        stats_painter.set_value(StatsPainter::Init);
                    } else {
                        tracing::debug!("Home init skipped stats paint: sync already painted");
                    }

                    spawn_jft_coverage_fetch(user.imported_sets().clone(), jft_coverage, disposed);

                    is_loading.set(false);

                    // Persist only when the recalc actually changed the
                    // progress: an unconditional save marks the sync state
                    // dirty on every home mount and defeats the sync
                    // short-circuit (ADR-045). The check runs BEFORE any
                    // clone — a by-value `persist_user` would otherwise
                    // deep-copy the multi-megabyte user for nothing.
                    if user.jlpt_progress() != &progress_before_recalc {
                        persist_user(repo.clone(), user);
                    }
                },
                Ok(None) | Err(_) => {
                    if disposed.is_disposed() {
                        return;
                    }
                    // Diagnostics for the "stats stale until sync" report:
                    // the init read must not degrade silently — both paths
                    // leave the defaults on screen.
                    match &read {
                        Ok(None) => tracing::error!(
                            "Home init: no local user record (stats stay defaults); \
                             expecting the post-login restore or a login redirect"
                        ),
                        Err(e) => tracing::error!("Home init: local read failed: {e:?}"),
                        Ok(Some(_)) => unreachable!("matched above"),
                    }
                    is_loading.set(false);
                },
            }
        });
    });

    let repo_sync = repository.clone();
    let i18n_sync = i18n;
    let connectivity = use_context::<ConnectivityStore>();
    let auth_store_sync = use_context::<AuthStore>();
    Effect::new(move |_| {
        let repo = repo_sync.clone();
        let auth_store = auth_store_sync.clone();
        let i18n = i18n_sync;
        let is_online = connectivity
            .as_ref()
            .map(|c| c.is_online.get())
            .unwrap_or(true);
        if !is_online {
            return;
        }
        // Freshness gate: a sync that just succeeded (lesson-complete
        // screen, a previous mount) makes this pass redundant — zero
        // requests, zero toasts. A local change inside the window defers
        // its push to the next trigger outside it (dirty flag keeps it
        // safe). The stored stamp is in seconds (see set_last_sync_time).
        let now_ms = js_sys::Date::now() as u64;
        let ms_since_last_sync =
            get_last_sync_time().map(|t| now_ms.saturating_sub(t.saturating_mul(1000)));
        if is_sync_fresh(ms_since_last_sync) {
            tracing::debug!("Home sync skipped: a sync succeeded within the freshness window");
            return;
        }
        spawn_local(async move {
            show_sync_toast(toasts, i18n);

            let save_repo = repo.clone();
            match run_sync(repo).await {
                Ok(Some(mut user)) => {
                    if disposed.is_disposed() {
                        return;
                    }
                    // Same conditional-persist contract as the init effect:
                    // only write (and deep-copy the user) when the recalc
                    // changed the progress (ADR-045).
                    let progress_before_recalc = user.jlpt_progress().clone();
                    recalculate_jlpt_progress_if_loaded(&mut user);
                    let ks = user.knowledge_set();
                    jlpt_progress.set(user.jlpt_progress().clone());
                    known_kanji.set(ks.get_known_kanji());
                    accuracy_series.set(compute_daily_accuracy(
                        ks.lesson_history(),
                        local_day::local_offset(),
                        Utc::now(),
                    ));
                    native_language.set(*user.native_language());
                    activity_data.set(compute_30day_chart_data(
                        ks.lesson_history(),
                        user.native_language(),
                    ));
                    today_overview.set(compute_today_overview(
                        ks,
                        ks.lesson_history(),
                        local_day::today_start(),
                    ));
                    new_cards.set(compute_new_cards_horizon(&user));
                    publish_studied_today(
                        recent_studied,
                        compute_studied_today(ks, user.native_language()),
                        *user.native_language(),
                        disposed,
                    );
                    forecast.set(compute_completion_forecast(
                        ks,
                        ks.lesson_history(),
                        user.native_language(),
                    ));
                    stats_painter.set_value(StatsPainter::Sync);
                    show_sync_success_toast(toasts, i18n);
                    set_last_sync_time(js_sys::Date::now() as u64 / 1000);

                    if user.jlpt_progress() != &progress_before_recalc {
                        persist_user(save_repo, user);
                    }
                },
                Ok(None) => {
                    if disposed.is_disposed() {
                        return;
                    }
                    show_sync_success_toast(toasts, i18n);
                    set_last_sync_time(js_sys::Date::now() as u64 / 1000);
                },
                Err(e) => {
                    if disposed.is_disposed() {
                        return;
                    }
                    handle_home_sync_error(toasts, i18n, auth_store.as_ref(), e).await;
                },
            }
        });
    });

    view! {
        <main class="flex-1" data-testid=test_id_val>
            <div class="py-4 sm:py-5 space-y-6 sm:space-y-8">
                <WelcomeCard
                    username=Signal::from(user_name)
                    test_id=Signal::derive(|| "home-welcome".to_string())
                />

                <Show
                    when=move || !is_loading.get()
                    fallback=move || view! { <JlptSkeleton /> }
                >
                    <JlptProgressCard
                        jlpt_progress=Signal::derive(move || jlpt_progress.get())
                        test_id=Signal::derive(|| "home-jlpt-progress".to_string())
                    />

                    <Show when=move || jft_coverage.get().is_some()>
                        {move || {
                            // The enclosing `Show` keeps the card mounted
                            // only while a coverage value exists.
                            let value = jft_coverage.get()?;
                            let coverage = RwSignal::new(value);
                            Some(view! {
                        <JftReadinessCard
                            coverage=Signal::derive(move || coverage.get())
                            test_id=Signal::derive(|| "home-jft-readiness".to_string())
                        />
                            }
                            .into_any())
                        }}
                    </Show>

                    <TodayOverviewCard
                        overview=Signal::derive(move || today_overview.get())
                        forecast=Signal::derive(move || forecast.get())
                        new_cards=Signal::derive(move || new_cards.get())
                        test_id=Signal::derive(|| "home-today-overview".to_string())
                    />

                    <StatsSection test_id=Signal::derive(|| "home-stats".to_string())>
                        <ActivityChart
                            chart_data=Signal::derive(move || activity_data.get())
                            test_id=Signal::derive(|| "home-activity-chart".to_string())
                        />

                        <AccuracyChartCard
                            series=accuracy_series.into()
                            lang=native_language.into()
                            test_id=Signal::derive(|| "home-accuracy-chart".to_string())
                        />
                    </StatsSection>

                    <StudiedTodayList
                        items=Signal::derive(move || recent_studied.get())
                        known_kanji=Signal::derive(move || known_kanji.get())
                        test_id=Signal::derive(|| "home-recent-study".to_string())
                    />
                </Show>
            </div>

            <ToastContainer
                toasts=toasts
                duration_ms=5000
                test_id=Signal::derive(|| "home-toasts".to_string())
            />
        </main>
    }
}
