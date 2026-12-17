use super::super::shared::{
    CardListExtras, CardListViewConfig, EmptyStateCta, ListGrouping, ListPage, card_list_view,
    create_card_list_context, vocabulary_search_matcher,
};
use super::vocabulary_card_item::VocabularyCardItem;
use crate::i18n::{t, td_string, use_i18n};
use crate::repository::HybridUserRepository;
use crate::store::AuthStore;
use crate::ui_components::{Button, ButtonVariant};
use leptos::prelude::*;
use leptos_router::hooks::use_navigate;
use origa::domain::Card;
use std::sync::Arc;

#[component]
pub fn WordsContent(
    refresh_trigger: RwSignal<u32>,
    add_modal_open: RwSignal<bool>,
) -> impl IntoView {
    let i18n = use_i18n();
    let repository =
        use_context::<HybridUserRepository>().expect("repository context not provided");

    let ctx = create_card_list_context(
        repository,
        refresh_trigger,
        |card| matches!(card, Card::Vocabulary(_)),
        None,
    );

    // Reading search resolves through the furigana dictionary; wiring its
    // readiness into the matcher makes a query typed during dictionary
    // loading re-run once the dictionary lands (#837).
    let furigana_ready = use_context::<AuthStore>()
        .expect("AuthStore not provided")
        .is_furigana_loaded;

    // The router navigator must be captured in the component's reactive
    // scope — calling use_navigate() inside the click closure runs outside
    // any owner and silently kills the navigation after prevent_default
    // (the dead-link bug: tap/click on a word card did nothing).
    let navigate = StoredValue::new(use_navigate());

    // Empty-list CTA (uwuwu#2648): the add button opens the same drawer
    // the header "+" opens (shared signal from the composition), the
    // link goes to the set catalog. Rendered only in the empty block.
    let empty_state_cta: EmptyStateCta = Arc::new(move || {
        view! {
            <div class="flex flex-wrap gap-2 mt-4">
                <Button
                    variant=ButtonVariant::Olive
                    test_id="words-empty-add-btn"
                    on_click=Callback::new(move |_: leptos::ev::MouseEvent| {
                        add_modal_open.set(true);
                    })
                >
                    {t!(i18n, words.add_words)}
                </Button>
                <Button
                    variant=ButtonVariant::Ghost
                    test_id="words-empty-sets-btn"
                    on_click=Callback::new(move |_: leptos::ev::MouseEvent| {
                        navigate.get_value()("/sets", Default::default());
                    })
                >
                    {t!(i18n, words.decks)}
                </Button>
            </div>
        }
        .into_any()
    });

    let ctx_for_render = ctx.clone();
    let empty_message =
        Signal::derive(move || td_string!(i18n.get_locale(), words.words_not_found).to_string());

    let config = CardListViewConfig {
        test_id_prefix: "words",
        empty_message,
        grid_classes: Some(
            "grid grid-cols-1 md:grid-cols-2 lg:grid-cols-2 xl:grid-cols-3 2xl:grid-cols-4 gap-4 items-start",
        ),
    };
    card_list_view(
        ctx,
        ListPage::Words,
        ListGrouping::Flat,
        config,
        CardListExtras {
            search_match: Some(vocabulary_search_matcher(furigana_ready)),
            empty_state_cta: Some(empty_state_cta),
            ..CardListExtras::default()
        },
        move |card| {
            let ctx = ctx_for_render.clone();
            let card_id = *card.card_id();
            view! {
                <VocabularyCardItem
                    study_card=card
                    on_open_detail_cb=Callback::new(move |w: String| {
                        let path = format!(
                            "/words/{}",
                            percent_encoding::utf8_percent_encode(
                                &w,
                                percent_encoding::NON_ALPHANUMERIC
                            )
                        );
                        navigate.get_value()(&path, Default::default());
                    })
                    native_language=ctx.native_lang
                    known_kanji=ctx.known_kanji.get()
                    on_toggle_favorite=ctx.on_toggle_favorite
                    on_mark_as_known=Callback::new(move |_| ctx.on_mark_as_known.run(card_id))
                    on_delete=ctx.on_delete
                    is_deleting=ctx.is_deleting
                />
            }
            .into_any()
        },
    )
    .into_any()
}
