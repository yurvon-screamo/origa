use crate::i18n::{Locale, use_i18n};
use crate::ui_components::{Tag, TagVariant};
use leptos::prelude::*;
use leptos_i18n::I18nContext;
use origa::domain::Step;

/// Orthogonal axis to [`super::Filter`]: filters cards by their Origa step
/// (uwuwu#3164). Composes with status filter and search through AND in
/// `card_list_view`. Excluded and stepless cards fall into `Other`.
#[derive(Clone, Copy, PartialEq, Default, Debug)]
pub enum StepFilter {
    #[default]
    All,
    Step(Step),
    Other,
}

impl StepFilter {
    /// `None` (no step) matches only `Other` and `All`.
    pub fn matches(self, step: Option<Step>) -> bool {
        match self {
            StepFilter::All => true,
            StepFilter::Step(target) => step == Some(target),
            StepFilter::Other => step.is_none(),
        }
    }

    pub fn label(self, i18n: &I18nContext<Locale>) -> String {
        match self {
            StepFilter::All => i18n.get_keys().shared().filter_all().inner().to_string(),
            StepFilter::Step(step) => step.to_string(),
            StepFilter::Other => i18n
                .get_keys()
                .shared()
                .group_other_label()
                .inner()
                .to_string(),
        }
    }
}

/// Sibling of [`super::CardCounts`] — mirrors its `#[derive(Clone, Copy,
/// PartialEq, Default)]` so it can flow through `Memo::get()` cheaply. The
/// `by_step` layout matches [`super::group_rank`]: index = step index,
/// 16 = Other.
#[derive(Clone, Copy, PartialEq, Default)]
pub struct StepCounts {
    pub total: usize,
    pub by_step: [usize; Step::N],
    pub other: usize,
}

impl StepCounts {
    pub fn step_count(self, step: Step) -> usize {
        self.by_step[step.index()]
    }
}

/// Rank of a card's step in the group order: A1-1 first, Other last.
pub const OTHER_RANK: usize = Step::N;

/// Filter chip for the step axis. Visual twin of [`super::FilterBtn`] (same
/// `Tag` / `TagVariant` styling, same `format!("{} ({})", ...)` label); kept
/// as a separate component because `StepFilter` and `Filter` are independent
/// domain concepts that evolve separately (status axis vs step axis).
#[component]
pub fn StepFilterBtn<F: Fn() -> usize + Send + 'static>(
    filter: StepFilter,
    count: F,
    active: RwSignal<StepFilter>,
    #[prop(optional, into)] test_id: Signal<String>,
) -> impl IntoView {
    let i18n = use_i18n();
    let is_active = Memo::new(move |_| active.get() == filter);
    let filter_for_click = filter;

    view! {
        <Tag
            variant=Signal::derive(move || if is_active.get() { TagVariant::Filled } else { TagVariant::Default })
            test_id=test_id
            on_click=Callback::new(move |_: leptos::ev::MouseEvent| {
                active.set(filter_for_click);
            })
        >
            {move || format!("{} ({})", filter.label(&i18n), count())}
        </Tag>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_all_accepts_any_step() {
        assert!(StepFilter::All.matches(Some(Step::A1_1)));
        assert!(StepFilter::All.matches(Some(Step::C2)));
        assert!(StepFilter::All.matches(None));
    }

    #[test]
    fn matches_step_only_accepts_exact() {
        assert!(StepFilter::Step(Step::A2_1).matches(Some(Step::A2_1)));
        assert!(!StepFilter::Step(Step::A2_1).matches(Some(Step::A1_1)));
        assert!(!StepFilter::Step(Step::A2_1).matches(None));
    }

    #[test]
    fn matches_other_only_accepts_none() {
        assert!(StepFilter::Other.matches(None));
        assert!(!StepFilter::Other.matches(Some(Step::A1_1)));
    }

    #[test]
    fn counts_step_count_reads_its_own_slot() {
        let mut counts = StepCounts::default();
        counts.by_step[Step::B1_2.index()] = 7;
        counts.by_step[Step::C2.index()] = 1;
        assert_eq!(counts.step_count(Step::B1_2), 7);
        assert_eq!(counts.step_count(Step::C2), 1);
        assert_eq!(counts.step_count(Step::A1_1), 0);
    }
}
