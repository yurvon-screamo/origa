//! Painting home stats from a user snapshot into the home signals.
//!
//! One paint path for both the init read and the sync pass: the
//! caller picks the painter tag (init paints only when sync has not,
//! checked by the caller via init_should_apply).

use std::collections::HashSet;

use chrono::Utc;
use leptos::prelude::*;
use origa::domain::insights::{AccuracySeries, compute_daily_accuracy};
use origa::domain::local_day;
use origa::domain::{JlptProgress, NativeLanguage, NewCardsHorizon, User};

use super::home_sync_state::StatsPainter;
use super::{
    ActivityDataPoint, CompletionForecast, RecentlyStudiedItem, TodayOverview,
    compute_30day_chart_data, compute_completion_forecast, compute_new_cards_horizon,
    compute_studied_today, compute_today_overview, studied_today_examples::publish_studied_today,
};

/// The home stats signals one paint writes to.
#[derive(Clone, Copy)]
pub(super) struct HomeStatsSignals {
    pub jlpt_progress: RwSignal<JlptProgress>,
    pub known_kanji: RwSignal<HashSet<char>>,
    pub accuracy_series: RwSignal<AccuracySeries>,
    pub native_language: RwSignal<NativeLanguage>,
    pub activity_data: RwSignal<Vec<ActivityDataPoint>>,
    pub today_overview: RwSignal<TodayOverview>,
    pub new_cards: RwSignal<NewCardsHorizon>,
    pub recent_studied: RwSignal<Vec<RecentlyStudiedItem>>,
    pub forecast: RwSignal<CompletionForecast>,
}

/// Paint every home stat from `user`'s snapshot and tag the painter.
pub(super) fn paint_stats(
    user: &User,
    signals: &HomeStatsSignals,
    disposed: StoredValue<()>,
    painter: StatsPainter,
    stats_painter: StoredValue<StatsPainter>,
) {
    let ks = user.knowledge_set();
    signals.jlpt_progress.set(user.jlpt_progress().clone());
    signals.known_kanji.set(ks.get_known_kanji());
    signals.accuracy_series.set(compute_daily_accuracy(
        ks.lesson_history(),
        local_day::local_offset(),
        Utc::now(),
    ));
    signals.native_language.set(*user.native_language());
    signals.activity_data.set(compute_30day_chart_data(
        ks.lesson_history(),
        user.native_language(),
    ));
    signals.today_overview.set(compute_today_overview(
        ks,
        ks.lesson_history(),
        local_day::today_start(),
    ));
    signals.new_cards.set(compute_new_cards_horizon(user));
    publish_studied_today(
        signals.recent_studied,
        compute_studied_today(ks, user.native_language()),
        *user.native_language(),
        disposed,
    );
    signals.forecast.set(compute_completion_forecast(
        ks,
        ks.lesson_history(),
        user.native_language(),
    ));
    stats_painter.set_value(painter);
}
