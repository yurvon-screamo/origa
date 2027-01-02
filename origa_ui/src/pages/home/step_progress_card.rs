//! Карточка уровня на Главной (uwuwu#3164, эскиз владельца 02.01.2027):
//! штамп полосы, три дорожки третей полосы (текущая заполнена, прошлые
//! закрыты, будущие пустые), ниже три строки категорий со своей дорожкой.
//! Абсолютных чисел нет — только ступень и процент (слово владельца).
//! Макет — готовые примитивы `Card`, `Tag`, `Text`, `DisplayText`, ряды на
//! `flex`, категории на `grid`.

use crate::i18n::{td_string, use_i18n};
use crate::ui_components::{Card, DisplayText, Tag, TagVariant, Text, TextSize};
use leptos::prelude::*;
use origa::domain::{Band, ProgressCategory, Step, StepCounts, StepProgress};

/// Заполнение одной дорожки полосы: `(выучено, в работе)`, 0…100.
type Track = (f64, f64);

/// Полоса общего уровня и заполнение её третей. Текущая треть держит
/// наименьшее заполнение трёх категорий (уровень — наименьшая из них),
/// прошлые закрыты, будущие пусты.
pub fn band_tracks(progress: &StepProgress) -> (Band, Vec<Track>) {
    let step = progress.current_step();
    let band = step.band();
    let tiers: Vec<Step> = match band {
        Band::C2 => vec![Step::C2],
        _ => (1..=3)
            .filter_map(|tier| Step::from_band_tier(band, tier))
            .collect(),
    };
    let current = (step, {
        let least = ProgressCategory::ALL
            .iter()
            .map(|category| progress.counts(*category).track_percent())
            .fold(100.0, f64::min);
        let least_projected = ProgressCategory::ALL
            .iter()
            .map(|category| progress.counts(*category).track_projected_percent())
            .fold(100.0, f64::min);
        (least, least_projected)
    });
    let tracks = tiers
        .into_iter()
        .map(|tier| match tier.index().cmp(&current.0.index()) {
            std::cmp::Ordering::Less => (100.0, 100.0),
            std::cmp::Ordering::Equal => current.1,
            std::cmp::Ordering::Greater => (0.0, 0.0),
        })
        .collect();
    (band, tracks)
}

/// Дорожки полосы с номерами для списка.
fn indexed_tracks(tracks: Vec<Track>) -> Vec<(usize, Track)> {
    tracks.into_iter().enumerate().collect()
}

/// Дорожка категории: заполнение к порогу её текущей ступени и «в работе».
pub fn category_track(counts: &StepCounts) -> Track {
    (counts.track_percent(), counts.track_projected_percent())
}

#[component]
pub fn StepProgressCard(
    step_progress: Signal<StepProgress>,
    #[prop(optional, into)] test_id: Signal<String>,
) -> impl IntoView {
    let i18n = use_i18n();
    let band = Signal::derive(move || band_tracks(&step_progress.get()).0);
    let reference = Signal::derive(move || {
        step_progress
            .get()
            .current_step()
            .approx_jlpt()
            .code()
            .to_string()
    });
    let tracks = Signal::derive(move || band_tracks(&step_progress.get()).1);
    let words = Signal::derive(move || step_progress.get().counts(ProgressCategory::Words).clone());
    let kanji = Signal::derive(move || step_progress.get().counts(ProgressCategory::Kanji).clone());
    let grammar = Signal::derive(move || {
        step_progress
            .get()
            .counts(ProgressCategory::Grammar)
            .clone()
    });

    // Test ids follow the page convention `<test_id>-<part>`.
    let part = move |name: &str| {
        let val = test_id.get();
        if val.is_empty() {
            name.to_string()
        } else {
            format!("{val}-{name}")
        }
    };
    let prefix = test_id;
    let words_label =
        Signal::derive(move || td_string!(i18n.get_locale(), home.words_label).to_string());
    let kanji_label =
        Signal::derive(move || td_string!(i18n.get_locale(), home.kanji_label).to_string());
    let grammar_label =
        Signal::derive(move || td_string!(i18n.get_locale(), home.grammar_label).to_string());

    view! {
        <Card
            shadow=Signal::from(true)
            class=Signal::derive(|| "p-4 sm:p-6 lg:p-8".to_string())
            test_id=test_id
        >
            <div class="flex flex-wrap items-center gap-4 sm:gap-6" data-testid=move || part("band")>
                <div class="flex flex-col items-start gap-1">
                    <Tag
                        variant=Signal::from(TagVariant::Terracotta)
                        class=Signal::derive(|| "font-display text-2xl px-4 py-2".to_string())
                        test_id=Signal::derive(move || part("band-stamp"))
                    >
                        {move || band.get().to_string()}
                    </Tag>
                    <Text size=Signal::from(TextSize::Small) class=Signal::derive(|| "font-body text-[11px] text-[var(--fg-muted)]".to_string())>
                        {move || format!("≈ {reference}", reference = reference.get())}
                    </Text>
                </div>
                <div class="flex min-w-0 flex-1 flex-wrap gap-3">
                    <For
                        each=move || indexed_tracks(tracks.get())
                        key=|(index, _)| *index
                        children=move |(index, track)| {
                            view! { <Track learned=track.0 projected=track.1 test_id=Signal::derive(move || format!("{}-band-track-{index}", prefix.get())) /> }
                        }
                    />
                </div>
            </div>

            <div class="border-b border-[var(--border-dark)] my-5"></div>

            <div class="grid grid-cols-1 gap-x-6 gap-y-4 sm:grid-cols-3" data-testid=move || part("categories")>
                <CategoryTrack label=words_label counts=words test_id=Signal::derive(move || part("words")) />
                <CategoryTrack label=kanji_label counts=kanji test_id=Signal::derive(move || part("kanji")) />
                <CategoryTrack label=grammar_label counts=grammar test_id=Signal::derive(move || part("grammar")) />
            </div>
        </Card>
    }
}

#[component]
fn Track(
    learned: f64,
    projected: f64,
    #[prop(optional, into)] test_id: Signal<String>,
) -> impl IntoView {
    view! {
        <div class="progress-track min-w-24 flex-1" data-testid=test_id>
            <div class="progress-fill progress-fill-projected" style=format!("width: {:.0}%", projected.min(100.0))></div>
            <div class="progress-fill progress-fill-layered" style=format!("width: {:.0}%", learned.min(100.0))></div>
        </div>
    }
}

#[component]
fn CategoryTrack(
    #[prop(into)] label: Signal<String>,
    counts: Signal<StepCounts>,
    #[prop(optional, into)] test_id: Signal<String>,
) -> impl IntoView {
    let track = Signal::derive(move || category_track(&counts.get()));
    let percent = Signal::derive(move || format!("{:.0}%", track.get().0.min(100.0)));
    view! {
        <div class="flex flex-col gap-2" data-testid=test_id>
            <Text size=Signal::from(TextSize::Small) class=Signal::derive(|| "font-body text-[11px] uppercase leading-snug tracking-[0.15em] text-[var(--fg-muted)]".to_string())>
                {move || label.get()}
            </Text>
            <div class="flex items-center gap-3">
                <div class="progress-track flex-1">
                    <div class="progress-fill progress-fill-projected" style=move || format!("width: {:.0}%", track.get().1.min(100.0))></div>
                    <div class="progress-fill progress-fill-layered" style=move || format!("width: {:.0}%", track.get().0.min(100.0))></div>
                </div>
                <DisplayText class=Signal::derive(|| "text-sm shrink-0".to_string())>
                    {move || percent.get()}
                </DisplayText>
            </div>
        </div>
    }
}

#[cfg(all(target_arch = "wasm32", test))]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    fn progress(learned: &[u32], total: u32) -> StepProgress {
        let mut words = StepCounts::zeros();
        words.total = vec![total; Step::N];
        for (index, &value) in learned.iter().enumerate() {
            words.learned[index] = value;
        }
        StepProgress::from_counts(words.clone(), words.clone(), words)
    }

    #[test]
    fn band_tracks_close_past_tiers_and_fill_the_current_one() {
        // A1-1 fully learned: p(A1-2) = 50 % passes, p(A1-3) = 33 % < 50 % → A1-3.
        let progress = progress(&[10], 10);
        let (band, tracks) = band_tracks(&progress);
        assert_eq!(band, Band::A1);
        assert_eq!(tracks[0], (100.0, 100.0));
        assert_eq!(tracks[1], (100.0, 100.0));
        assert!(
            (tracks[2].0 - 200.0 / 3.0).abs() < 0.01,
            "33 % of a 50 % threshold"
        );
        assert_eq!(tracks[2].1, tracks[2].0);
    }

    #[test]
    fn c2_band_has_a_single_track() {
        let progress = progress(&[10; 9], 10);
        let (band, tracks) = band_tracks(&progress);
        assert_eq!(band, Band::C2);
        assert_eq!(tracks.len(), 1);
        assert_eq!(tracks[0], (60.0, 60.0), "90 of 150 against 100 %");
        assert!(category_track(progress.counts(ProgressCategory::Words)).0 >= 59.9);
    }
}
