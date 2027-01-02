use std::collections::HashMap;

use crate::i18n::{I18nContext, Locale, use_i18n};
use crate::ui_components::{Heading, HeadingLevel};
use leptos::prelude::*;
use origa::domain::{Step, StudyCard};

use super::OTHER_RANK;
use super::grouping::{StepIndex, group_rank};

/// Renders a list of study cards split into step groups (A1-1 first,
/// "Other" last; uwuwu#3164). Each group has a `Heading` followed by a grid of cards.
///
/// Takes `cards` and `level_index` as `Memo`s so a favorite-toggle + reload
/// cycle that produces a new `cards` snapshot re-runs `bucket_by_group` and
/// updates every group's `<For>` via keyed diff. The previous version took
/// owned snapshots, which Leptos diffs in place without re-running setup —
/// leaving `buckets` stale after the parent's reactive closure re-evaluates.
///
/// Lives in the lib crate (which has `recursion_limit = 512`) so adding the
/// nested `<For>` over groups does not tip the bin crate over its 128-query
/// depth limit — see `origa_ui/AGENTS.md` (recursion_limit landmine) and
/// ADR-027 §B3 for the bin-vs-lib trade-off.
#[component]
pub fn GroupedGrid<F>(
    cards: Memo<Vec<StudyCard>>,
    step_index: Memo<StepIndex>,
    grid_classes: &'static str,
    test_id_prefix: &'static str,
    render_card: F,
) -> impl IntoView
where
    F: Fn(StudyCard) -> AnyView + Clone + Send + Sync + 'static,
{
    let render_card_stored = StoredValue::new(render_card);

    // Reactive buckets — re-bucket every time `cards` or `level_index`
    // changes. The downstream `<For>` over GROUP_ORDER is itself reactive on
    // `buckets`, so each group's section re-renders only when its bucket
    // contents change (keyed by card_id + is_favorite).
    let buckets = Memo::new(move |_| bucket_by_group(cards.get().as_slice(), &step_index.get()));

    view! {
        <For
            each=move || GROUP_ORDER.into_iter()
            key=|group| group.rank
            children=move |group| {
                let bucket_for_group = Memo::new(move |_| {
                    buckets.with(|b| b[group.rank as usize].clone())
                });
                let render = render_card_stored.with_value(|r| r.clone());
                view! {
                    <GroupSection
                        group=group
                        bucket=bucket_for_group
                        grid_classes=grid_classes
                        test_id_prefix=test_id_prefix
                        render_card=render
                    />
                }
            }
        />
    }
}

#[component]
fn GroupSection<F>(
    group: GroupMeta,
    bucket: Memo<Vec<StudyCard>>,
    grid_classes: &'static str,
    test_id_prefix: &'static str,
    render_card: F,
) -> AnyView
where
    F: Fn(StudyCard) -> AnyView + Clone + Send + Sync + 'static,
{
    let i18n = use_i18n();
    let render_card_stored = StoredValue::new(render_card);

    view! {
        <Show when=move || !bucket.with(Vec::is_empty)>
            <section
                class="grouped-section"
                data-testid=format!("{}-grid-{}", test_id_prefix, group.testid_suffix)
            >
                <div class="border-b border-[var(--border-dark)] mb-4">
                    <Heading
                        level=Signal::derive(|| HeadingLevel::H3)
                        class=Signal::derive(|| "mb-2 font-body text-xs uppercase tracking-[0.18em] text-[var(--fg-muted)]".to_string())
                    >
                        {group.label(&i18n)}
                    </Heading>
                </div>
                <div class=grid_classes>
                    <For
                        each=move || bucket.get()
                        key=|card| format!("{}-{}", card.card_id(), card.is_favorite())
                        children=move |card| {
                            let render = render_card_stored.with_value(|r| r.clone());
                            render(card)
                        }
                    />
                </div>
            </section>
        </Show>
    }
    .into_any()
}

fn bucket_by_group(
    cards: &[StudyCard],
    step_index: &HashMap<ulid::Ulid, Option<Step>>,
) -> Vec<Vec<StudyCard>> {
    let mut buckets: Vec<Vec<StudyCard>> = (0..=OTHER_RANK).map(|_| Vec::new()).collect();
    for card in cards {
        // group_rank is documented to return 0..=16; clamp defensively.
        let idx = step_index
            .get(card.card_id())
            .map_or(OTHER_RANK, group_rank)
            .min(OTHER_RANK);
        buckets[idx].push(card.clone());
    }
    buckets
}

#[derive(Clone, Copy)]
enum GroupKind {
    Step(Step),
    Other,
}

#[derive(Clone, Copy)]
struct GroupMeta {
    rank: u8,
    kind: GroupKind,
    testid_suffix: &'static str,
}

impl GroupMeta {
    fn label(&self, i18n: &I18nContext<Locale>) -> String {
        match self.kind {
            GroupKind::Step(step) => step.to_string(),
            GroupKind::Other => i18n
                .get_keys()
                .shared()
                .group_other_label()
                .inner()
                .to_string(),
        }
    }
}

// Static ordering: N5 -> N4 -> N3 -> N2 -> N1 -> Other
// Match `group_rank` in `grouping.rs` exactly.
/// Sixteen step groups in scale order, then Other.
const GROUP_ORDER: [GroupMeta; Step::N + 1] = [
    GroupMeta {
        rank: 0,
        kind: GroupKind::Step(Step::A1_1),
        testid_suffix: "a1-1",
    },
    GroupMeta {
        rank: 1,
        kind: GroupKind::Step(Step::A1_2),
        testid_suffix: "a1-2",
    },
    GroupMeta {
        rank: 2,
        kind: GroupKind::Step(Step::A1_3),
        testid_suffix: "a1-3",
    },
    GroupMeta {
        rank: 3,
        kind: GroupKind::Step(Step::A2_1),
        testid_suffix: "a2-1",
    },
    GroupMeta {
        rank: 4,
        kind: GroupKind::Step(Step::A2_2),
        testid_suffix: "a2-2",
    },
    GroupMeta {
        rank: 5,
        kind: GroupKind::Step(Step::A2_3),
        testid_suffix: "a2-3",
    },
    GroupMeta {
        rank: 6,
        kind: GroupKind::Step(Step::B1_1),
        testid_suffix: "b1-1",
    },
    GroupMeta {
        rank: 7,
        kind: GroupKind::Step(Step::B1_2),
        testid_suffix: "b1-2",
    },
    GroupMeta {
        rank: 8,
        kind: GroupKind::Step(Step::B1_3),
        testid_suffix: "b1-3",
    },
    GroupMeta {
        rank: 9,
        kind: GroupKind::Step(Step::B2_1),
        testid_suffix: "b2-1",
    },
    GroupMeta {
        rank: 10,
        kind: GroupKind::Step(Step::B2_2),
        testid_suffix: "b2-2",
    },
    GroupMeta {
        rank: 11,
        kind: GroupKind::Step(Step::B2_3),
        testid_suffix: "b2-3",
    },
    GroupMeta {
        rank: 12,
        kind: GroupKind::Step(Step::C1_1),
        testid_suffix: "c1-1",
    },
    GroupMeta {
        rank: 13,
        kind: GroupKind::Step(Step::C1_2),
        testid_suffix: "c1-2",
    },
    GroupMeta {
        rank: 14,
        kind: GroupKind::Step(Step::C1_3),
        testid_suffix: "c1-3",
    },
    GroupMeta {
        rank: 15,
        kind: GroupKind::Step(Step::C2),
        testid_suffix: "c2",
    },
    GroupMeta {
        rank: 16,
        kind: GroupKind::Other,
        testid_suffix: "other",
    },
];
