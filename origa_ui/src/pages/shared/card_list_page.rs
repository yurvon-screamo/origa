use std::collections::HashSet;
use std::sync::Arc;

use super::{
    CardCounts, CardStatus, DEFAULT_VISIBLE_COUNT, DeleteRequest, Filter, FilterBtn, FirstRunGuard,
    GroupedGrid, ListGrouping, ListPage, ListUiStore, LoadMoreButton, StepCounts, StepFilter,
    StepFilterBtn, StepIndex, create_delete_callback, create_mark_as_known_callback,
    create_toggle_favorite_callback, default_card_matches, order_cards_by_group,
    restore_scroll_when_ready, track_scroll_while_authenticated,
};
use crate::i18n::use_i18n;
use crate::loaders::get_step_content;
use crate::repository::HybridUserRepository;
use crate::ui_components::{
    Input, LoadingOverlay, Text, TextSize, ToastContainer, ToastData, TypographyVariant,
};
use leptos::either::Either;
use leptos::prelude::*;
use leptos::task::spawn_local;
use origa::domain::Step;
use origa::domain::{Card, NativeLanguage, StudyCard, User};
use origa::traits::UserRepository;
use std::collections::HashMap;

pub type CardsLoadedCallback = Arc<dyn Fn(&[StudyCard]) + Send + Sync>;

/// Callback for the visible (rendered) card slice — the lazy data-load
/// trigger of #540-В1.
pub type VisibleCardsCallback = Arc<dyn Fn(&[StudyCard]) + Send + Sync>;

/// Page-specific hooks into the shared list view (#540-В1).
///
/// The phrases page is data-lazy: unlike the other pages it must NOT load
/// every phrase's details up front, so it (a) injects its own search
/// signal to observe queries and (b) subscribes to the currently visible
/// card slice to load details for what is actually on screen. Every other
/// page passes the default (no overrides) and behaves exactly as before.
#[derive(Default)]
pub struct CardListExtras {
    /// Use this signal as the list's search box state instead of a local
    /// one — lets the page observe queries (deferred full load).
    pub search: Option<RwSignal<String>>,
    /// Called whenever the visible (filtered + paginated) card slice
    /// changes — the lazy data-load trigger.
    pub on_visible_cards: Option<VisibleCardsCallback>,
    /// Page-provided search matcher (#823). The default matching reads
    /// `Card::question()/answer()`, which for CDN-backed cards (examples)
    /// resolve only to the word surface — the sentence text is not domain
    /// data. A matcher lets the page match the query against lazily loaded
    /// CDN details instead. Receives the ALREADY lowercased and trimmed
    /// query.
    pub search_match: Option<SearchMatcher>,
    /// CTA content for the empty state; `None` keeps the text-only
    /// empty block every other list already has.
    pub empty_state_cta: Option<EmptyStateCta>,
}

/// Page-provided call-to-action rendered inside the empty-list block
/// (words: add-words drawer + sets link, uwuwu#2648). Built fresh on
/// each empty render; captures are Copy signals/navigators.
pub type EmptyStateCta = Arc<dyn Fn() -> AnyView + Send + Sync>;

/// Custom search predicate: (card, lowercased query, native language) →
/// matched. Must be cheap and read only process-global caches — it runs
/// inside the `filtered_cards` recomputation.
pub type SearchMatcher = Arc<dyn Fn(&StudyCard, &str, NativeLanguage) -> bool + Send + Sync>;

/// Action callbacks and deletion state of one card list item — they
/// always travel together from [`CardListContext`]; grouping them keeps
/// the item components at a sane arity (#823). The id-taking callbacks
/// are context-level: the item injects its own card id when wiring the
/// action bar.
///
/// `PhraseCardItem` still takes individual props (its 6-arity smell
/// predates this change; migrating it would trip the same qlty
/// threshold until its render inputs are grouped too).
#[derive(Clone, Copy)]
pub struct CardItemActions {
    pub on_toggle_favorite: Callback<ulid::Ulid>,
    pub on_mark_as_known: Callback<ulid::Ulid>,
    pub on_delete: Callback<DeleteRequest>,
    pub is_deleting: Signal<bool>,
}

#[derive(Clone)]
pub struct CardListContext {
    #[expect(
        dead_code,
        reason = "read via closure capture in toggle_favorite_callback"
    )]
    pub current_user: RwSignal<Option<User>>,
    pub native_lang: Memo<NativeLanguage>,
    pub known_kanji: Memo<HashSet<char>>,
    pub on_toggle_favorite: Callback<ulid::Ulid>,
    pub on_mark_as_known: Callback<ulid::Ulid>,
    pub on_delete: Callback<DeleteRequest>,
    pub is_deleting: Signal<bool>,
    pub toasts: RwSignal<Vec<ToastData>>,
    pub all_cards: RwSignal<Vec<StudyCard>>,
    pub is_loading: RwSignal<bool>,
}

impl CardListContext {
    /// The action bundle shared by every item of the list.
    pub fn actions(&self) -> CardItemActions {
        CardItemActions {
            on_toggle_favorite: self.on_toggle_favorite,
            on_mark_as_known: self.on_mark_as_known,
            on_delete: self.on_delete,
            is_deleting: self.is_deleting,
        }
    }
}

pub fn create_card_list_context(
    repository: HybridUserRepository,
    refresh_trigger: RwSignal<u32>,
    card_type_filter: fn(&Card) -> bool,
    on_cards_loaded: Option<CardsLoadedCallback>,
) -> CardListContext {
    let current_user: RwSignal<Option<User>> = RwSignal::new(None);
    let is_loading = RwSignal::new(true);
    let all_cards: RwSignal<Vec<StudyCard>> = RwSignal::new(Vec::new());
    let repo_for_effect = repository.clone();

    Effect::new(move |_| {
        let _ = refresh_trigger.get();
        let repo = repo_for_effect.clone();
        let on_loaded = on_cards_loaded.clone();
        spawn_local(async move {
            match repo.get_current_user().await {
                Ok(Some(user)) => {
                    let disposed = StoredValue::new(());
                    if disposed.is_disposed() {
                        return;
                    }
                    let cards: Vec<StudyCard> = user
                        .knowledge_set()
                        .study_cards()
                        .iter()
                        .filter(|(_, card)| card_type_filter(card.card()))
                        .map(|(_, card)| card.clone())
                        .collect();

                    if let Some(on_loaded) = on_loaded.as_ref() {
                        on_loaded(&cards);
                    }

                    if disposed.is_disposed() {
                        return;
                    }
                    all_cards.set(cards);
                    current_user.set(Some(user));
                    is_loading.set(false);
                },
                Ok(None) => {
                    tracing::warn!("CardListPage: user not found");
                    is_loading.set(false);
                },
                Err(e) => {
                    tracing::error!("CardListPage: get_current_user error: {:?}", e);
                    is_loading.set(false);
                },
            }
        });
    });

    let i18n = use_i18n();
    let native_lang =
        Memo::new(move |_| crate::i18n::locale_to_native_language(&i18n.get_locale()));

    let known_kanji = Memo::new(move |_| {
        current_user
            .get()
            .map(|u| u.knowledge_set().get_known_kanji())
            .unwrap_or_default()
    });

    let (on_toggle_favorite, _favorite_pending) =
        create_toggle_favorite_callback(repository.clone(), current_user, refresh_trigger);

    let (on_mark_as_known, _mark_known_pending) =
        create_mark_as_known_callback(repository.clone(), refresh_trigger);

    let toasts: RwSignal<Vec<ToastData>> = RwSignal::new(Vec::new());
    let (is_deleting, on_delete) =
        create_delete_callback(repository.clone(), toasts, refresh_trigger);

    CardListContext {
        current_user,
        native_lang,
        known_kanji,
        on_toggle_favorite,
        on_mark_as_known,
        on_delete,
        is_deleting: is_deleting.into(),
        toasts,
        all_cards,
        is_loading,
    }
}

/// Presentation config of a list view: the test-id prefix the page's
/// Steps that have at least one card in the list, in scale order.
pub fn present_steps(counts: StepCounts) -> Vec<Step> {
    Step::ALL
        .into_iter()
        .filter(|step| counts.step_count(*step) > 0)
        .collect()
}

/// hooks are keyed by, the localized empty-state message and an optional
/// grid class override (flat pages pass their grid, grouped pages may
/// rely on the default).
pub struct CardListViewConfig {
    pub test_id_prefix: &'static str,
    pub empty_message: Signal<String>,
    pub grid_classes: Option<&'static str>,
}

pub fn card_list_view<F>(
    ctx: CardListContext,
    page: ListPage,
    grouping: ListGrouping,
    config: CardListViewConfig,
    extras: CardListExtras,
    render_card: F,
) -> AnyView
where
    F: Fn(StudyCard) -> AnyView + Clone + Send + Sync + 'static,
{
    let i18n = use_i18n();
    let is_loading = ctx.is_loading;
    let all_cards = ctx.all_cards;
    let native_lang = ctx.native_lang;
    let toasts = ctx.toasts;
    let CardListViewConfig {
        test_id_prefix,
        empty_message,
        grid_classes,
    } = config;

    // Filter/pagination signals come from the session store: they survive
    // navigating to a detail page and back, so the list reopens exactly as
    // the user left it. `extras.search` stays as the page-provided override
    // (phrases injects its own signal to observe queries).
    let list_ui = expect_context::<ListUiStore>();
    let slot = list_ui.slot(page);
    let search = extras.search.unwrap_or(slot.search);
    let search_match = extras.search_match;
    let empty_state_cta = extras.empty_state_cta;
    // StoredValue (Copy) so the nested empty-state closures can read
    // the CTA on every render without moving it out (Fn, not FnOnce).
    let empty_state_cta_flat = StoredValue::new(empty_state_cta.clone());
    let empty_state_cta_grouped = StoredValue::new(empty_state_cta);
    let filter = slot.status;
    let step_filter = slot.step;
    let visible_count = slot.visible_count;

    // Build the card_id -> step lookup once when grouping is enabled.
    // Computed only when `all_cards` changes — NOT on every filter/search tick.
    // For `ListGrouping::Flat` we skip the work entirely (empty map).
    let step_index: Memo<StepIndex> = match grouping {
        ListGrouping::Flat => Memo::new(move |_| HashMap::new()),
        ListGrouping::ByStep { card_type } => Memo::new(move |_| {
            let content = get_step_content();
            all_cards
                .get()
                .iter()
                .map(|card| {
                    (
                        *card.card_id(),
                        content.step_of(&card.card().content_key(), card_type),
                    )
                })
                .collect()
        }),
    };

    let filtered_cards = Memo::new(move |_| {
        let query = search.get().trim().to_lowercase();
        let current_filter = filter.get();
        let current_step = step_filter.get();
        let index = step_index.get();
        let lang = native_lang.get();

        let mut cards: Vec<_> = all_cards
            .get()
            .into_iter()
            .filter(|card| {
                let matches_search = query.is_empty()
                    || match search_match.as_ref() {
                        Some(matcher) => matcher(card, &query, lang),
                        None => default_card_matches(card, &query, lang),
                    };
                let matches_filter =
                    current_filter.matches(CardStatus::from_study_card(card), card.is_favorite());
                // Step axis — AND with status + search. For Flat pages
                // `step_index` is empty, so `index.get(...)` is None and
                // `StepFilter::All` (default) still matches via the All arm.
                let card_step = index.get(card.card_id()).and_then(|l| *l);
                let matches_step = current_step.matches(card_step);
                matches_search && matches_filter && matches_step
            })
            .collect();

        match grouping {
            ListGrouping::ByStep { .. } => {
                // `index` was captured once above; reuse it for sort instead
                // of calling `step_index.get()` again inside this branch.
                cards = order_cards_by_group(&cards, &index);
            },
            // Flat pages render in stable card-id order; grouped pages
            // are ordered by their group axis instead (both arms kept
            // their previous unconditional behavior — every caller passed
            // the same flag).
            ListGrouping::Flat => cards.sort_by_key(|c| *c.card_id()),
        }
        cards
    });

    let step_counts = Memo::new(move |_| {
        let index = step_index.get();
        let mut counts = StepCounts::default();
        for card in all_cards.get().iter() {
            match index.get(card.card_id()).and_then(|l| *l) {
                Some(step) => counts.by_step[step.index()] += 1,
                None => counts.other += 1,
            }
            counts.total += 1;
        }
        counts
    });

    // A filter/search change restarts the rendered slice from the first
    // page — but not on mount: the effect always runs once on creation,
    // and that first run would clobber the visible_count restored from
    // the store right after remounting the page.
    let visible_count_reset = FirstRunGuard::new();
    Effect::new(move |_| {
        let _ = search.get();
        let _ = filter.get();
        let _ = step_filter.get();
        if visible_count_reset.should_run() {
            visible_count.set(DEFAULT_VISIBLE_COUNT);
        }
    });

    let visible_cards = Memo::new(move |_| {
        filtered_cards
            .get()
            .into_iter()
            .take(visible_count.get())
            .collect::<Vec<_>>()
    });

    // Scroll persistence: track the position as the user scrolls (saving on
    // unmount is unreliable — the browser clamps the scroll the moment the
    // old page's DOM is detached), restore it once per mount after the
    // rendered slice is on screen. The restored visible_count above makes
    // the document tall enough for the saved position to land on.
    track_scroll_while_authenticated(&slot);
    restore_scroll_when_ready(&slot, is_loading, move || !visible_cards.get().is_empty());

    // Lazy-load hook (#540-В1): notify the page whenever the rendered
    // slice changes (first render, "load more", filter/search switches).
    // Runs after the memo settled; the page's callback decides what to
    // fetch. Unsubscribed pages pay nothing.
    if let Some(on_visible_cards) = extras.on_visible_cards {
        Effect::new(move |_| {
            let cards = visible_cards.get();
            on_visible_cards(&cards);
        });
    }

    let counts = Memo::new(move |_| {
        let cards = all_cards.get();
        cards.iter().fold(CardCounts::default(), |mut acc, card| {
            acc.total += 1;
            if card.is_favorite() {
                acc.favorite += 1;
            }
            match CardStatus::from_study_card(card) {
                CardStatus::New => acc.new += 1,
                CardStatus::Hard => acc.hard += 1,
                CardStatus::InProgress => acc.in_progress += 1,
                CardStatus::Learned => acc.learned += 1,
            }
            acc
        })
    });

    let grid_id = Signal::derive(move || format!("{test_id_prefix}-grid"));
    let empty_id = Signal::derive(move || format!("{test_id_prefix}-empty-state"));
    let search_id = Signal::derive(move || format!("{test_id_prefix}-search-input"));
    let load_more_id = Signal::derive(move || format!("{test_id_prefix}-load-more-btn"));
    let render_card = StoredValue::new(render_card);

    let flat_grid_classes = grid_classes.unwrap_or(
        "grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 xl:grid-cols-4 2xl:grid-cols-5 gap-4 items-start",
    );

    view! {
        <div class="space-y-4">
            <Show when=move || is_loading.get()>
                <LoadingOverlay message=Signal::derive(move || i18n.get_keys().common().loading().inner().to_string()) />
            </Show>
            <Show when=move || !is_loading.get()>
                <Input
                    value=search
                    placeholder=Signal::derive(move || i18n.get_keys().common().search().inner().to_string())
                    test_id=search_id
                />

                <div>
                    <Text size=TextSize::Small variant=TypographyVariant::Muted>
                        {move || i18n.get_keys().shared().status_group_label().inner().to_string()}
                    </Text>
                </div>
                <div class="flex flex-wrap gap-2">
                    <FilterBtn filter=Filter::All count=move || counts.get().total active=filter test_id=format!("{test_id_prefix}-filter-all") />
                    <FilterBtn filter=Filter::New count=move || counts.get().new active=filter test_id=format!("{test_id_prefix}-filter-new") />
                    <FilterBtn filter=Filter::Hard count=move || counts.get().hard active=filter test_id=format!("{test_id_prefix}-filter-hard") />
                    <FilterBtn filter=Filter::InProgress count=move || counts.get().in_progress active=filter test_id=format!("{test_id_prefix}-filter-in-progress") />
                    <FilterBtn filter=Filter::Learned count=move || counts.get().learned active=filter test_id=format!("{test_id_prefix}-filter-learned") />
                    <FilterBtn filter=Filter::Favorite count=move || counts.get().favorite active=filter test_id=format!("{test_id_prefix}-filter-favorite") />
                </div>

                {matches!(grouping, ListGrouping::ByStep { .. }).then(|| {
                    view! {
                        <div>
                            <Text size=TextSize::Small variant=TypographyVariant::Muted>
                                {move || i18n.get_keys().shared().level_group_label().inner().to_string()}
                            </Text>
                        </div>
                        <div class="flex flex-wrap gap-2 mt-2">
                            <StepFilterBtn
                                filter=StepFilter::All
                                count=move || step_counts.get().total
                                active=step_filter
                                test_id=format!("{test_id_prefix}-filter-step-all")
                            />
                            // Only the steps present in this list get a chip:
                            // an empty axis must not grow sixteen dead buttons.
                            <For
                                each=move || present_steps(step_counts.get())
                                key=|step: &Step| *step
                                children=move |step| {
                                    let counts_for_btn = step_counts;
                                    view! {
                                        <StepFilterBtn
                                            filter=StepFilter::Step(step)
                                            count=move || counts_for_btn.get().step_count(step)
                                            active=step_filter
                                            test_id=format!(
                                                "{test_id_prefix}-filter-step-{}",
                                                step.to_string().to_lowercase()
                                            )
                                        />
                                    }
                                }
                            />
                            // Excluded and stepless cards.
                            <Show when=move || { step_counts.get().other > 0 }>
                                <StepFilterBtn
                                    filter=StepFilter::Other
                                    count=move || step_counts.get().other
                                    active=step_filter
                                    test_id=format!("{test_id_prefix}-filter-step-other")
                                />
                            </Show>
                        </div>
                    }
                })}

                {match grouping {
                    ListGrouping::Flat => view! {
                        <div class=flat_grid_classes data-testid=move || grid_id.get()>
                            {move || {
                                let cards = visible_cards.get();
                                if cards.is_empty() {
                                    Either::Left(view! {
                                        <div class="col-span-full" data-testid=move || empty_id.get()>
                                            <Text size=TextSize::Default variant=TypographyVariant::Muted>
                                                {empty_message.get()}
                                            </Text>
                                            {empty_state_cta_flat.get_value().as_ref().map(|cta| cta())}
                                        </div>
                                    })
                                } else {
                                    Either::Right(view! {
                                        <For
                                            each=move || visible_cards.get()
                                            key=|card| format!("{}-{}", card.card_id(), card.is_favorite())
                                            children=move |card| {
                                                let render = render_card.with_value(|r| r.clone());
                                                render(card)
                                            }
                                        />
                                    })
                                }
                            }}
                        </div>
                    }
                    .into_any(),
                    ListGrouping::ByStep { .. } => view! {
                        <div data-testid=move || grid_id.get() class="space-y-8">
                            {move || {
                                let cards = visible_cards.get();
                                if cards.is_empty() {
                                    Either::Left(view! {
                                        <div data-testid=move || empty_id.get()>
                                            <Text size=TextSize::Default variant=TypographyVariant::Muted>
                                                {empty_message.get()}
                                            </Text>
                                            {empty_state_cta_grouped.get_value().as_ref().map(|cta| cta())}
                                        </div>
                                    })
                                } else {
                                    let render = render_card.with_value(|r| r.clone());
                                    Either::Right(view! {
                                        <GroupedGrid
                                            cards=visible_cards
                                            step_index=step_index
                                            grid_classes=flat_grid_classes
                                            test_id_prefix=test_id_prefix
                                            render_card=render
                                        />
                                    })
                                }
                            }}
                        </div>
                    }
                    .into_any(),
                }}

                <LoadMoreButton
                    visible_count=visible_count
                    total=Signal::derive(move || filtered_cards.get().len())
                    test_id=load_more_id
                />
                <ToastContainer toasts=toasts duration_ms=5000 />
            </Show>
        </div>
    }
    .into_any()
}
