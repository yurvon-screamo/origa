//! WASM render tests for `pages/home` components: `WelcomeCard`,
//! `StepProgressCard`, `LevelSkeleton`,
//! `AccuracyChartCard`, `StudiedTodayList`, `TodayOverviewCard`.

#![cfg(all(target_arch = "wasm32", test))]

use std::collections::HashSet;

use leptos::prelude::*;
use leptos::task::tick;
use wasm_bindgen::JsCast;
use wasm_bindgen_test::*;

use crate::pages::home::dashboard_stats::{CompletionForecast, RecentlyStudiedItem};
use crate::pages::home::{
    LevelSkeleton, StepProgressCard, StudiedTodayList, TodayOverviewCard, WelcomeCard,
};
use crate::test_support::{
    arm_task_panic_detector, assert_no_task_panic, create_wrapper, mount_with_i18n,
    mount_with_router, provide_i18n, shared_cell, wait_until,
};

wasm_bindgen_test_configure!(run_in_browser);

// ═══════════════════════════════════════════════════════════════════════
// WelcomeCard
// ═══════════════════════════════════════════════════════════════════════

#[wasm_bindgen_test]
async fn welcome_card_renders_username() {
    let wrapper = create_wrapper();
    let _mount = mount_with_router(&wrapper, || {
        view! {
            <WelcomeCard username=Signal::derive(|| "rin".to_string()) test_id="wc1" />
        }
        .into_any()
    });
    tick().await;

    let text = wrapper
        .query_selector("[data-testid=\"wc1\"]")
        .unwrap()
        .unwrap()
        .text_content()
        .unwrap();
    assert!(text.contains("rin"), "username must render; got: {text}");
}

#[wasm_bindgen_test]
async fn welcome_card_renders_lesson_button() {
    let wrapper = create_wrapper();
    let _mount = mount_with_router(&wrapper, || {
        view! {
            <WelcomeCard username=Signal::derive(|| "rin".to_string()) test_id="wc2" />
        }
        .into_any()
    });
    tick().await;

    let button = wrapper.query_selector("[data-testid=\"wc2-lesson\"]");
    assert!(
        button.is_ok_and(|b| b.is_some()),
        "lesson button must render with the derived test id"
    );

    // The link wrapping the button targets /lesson
    let link = wrapper
        .query_selector("[data-testid=\"wc2\"] a[href=\"/lesson\"]")
        .unwrap()
        .unwrap();
    let href = link.get_attribute("href");
    assert_eq!(href.as_deref(), Some("/lesson"));
}

#[wasm_bindgen_test]
async fn welcome_card_button_responds_to_locale() {
    // Greeting text is time-of-day dependent, but the button label is a
    // stable locale switch — verify it renders non-empty either way.
    let wrapper = create_wrapper();
    let _mount = mount_with_router(&wrapper, || {
        view! {
            <WelcomeCard username=Signal::derive(|| "rin".to_string()) test_id="wc3" />
        }
        .into_any()
    });
    tick().await;

    let text = wrapper
        .query_selector("[data-testid=\"wc3-lesson\"]")
        .unwrap()
        .unwrap()
        .text_content()
        .unwrap();
    // The label is the localized home.lesson key; CSS `uppercase` styles
    // the display but does not mutate textContent.
    let trimmed = text.trim();
    assert!(
        ["Lesson", "Урок", "수업", "Bài học"].contains(&trimmed),
        "button label must be the localized home.lesson key; got: {trimmed:?}"
    );
}

// ═══════════════════════════════════════════════════════════════════════
// StepProgressCard
// ═══════════════════════════════════════════════════════════════════════

fn step_progress(learned: &[u32], total: u32) -> origa::domain::StepProgress {
    use origa::domain::StepCounts;
    let mut words = StepCounts::zeros();
    words.total = vec![total; origa::domain::Step::N];
    for (index, &value) in learned.iter().enumerate() {
        words.learned[index] = value;
    }
    origa::domain::StepProgress::from_counts(words.clone(), words.clone(), words)
}

#[wasm_bindgen_test]
async fn step_progress_card_shows_the_band_stamp_and_the_reference_level() {
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, || {
        view! { <StepProgressCard step_progress=Signal::from(step_progress(&[], 10)) test_id="sp1" /> }.into_any()
    });
    tick().await;

    let stamp = wrapper
        .query_selector("[data-testid=\"sp1-band-stamp\"]")
        .unwrap()
        .unwrap()
        .text_content()
        .unwrap();
    assert_eq!(stamp.trim(), "A1", "a fresh user starts in band A1");
    let band = wrapper
        .query_selector("[data-testid=\"sp1-band\"]")
        .unwrap()
        .unwrap()
        .text_content()
        .unwrap();
    assert!(
        band.contains("N5"),
        "the reference JLPT mapping stays readable; got: {band}"
    );
}

#[wasm_bindgen_test]
async fn step_progress_card_renders_three_band_tracks_and_three_categories() {
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, || {
        view! { <StepProgressCard step_progress=Signal::from(step_progress(&[], 10)) test_id="sp2" /> }.into_any()
    });
    tick().await;

    for index in 0..3 {
        assert!(
            wrapper
                .query_selector(&format!("[data-testid=\"sp2-band-track-{index}\"]"))
                .unwrap()
                .is_some(),
            "band track {index} must render"
        );
    }
    for category in ["words", "kanji", "grammar"] {
        let row = wrapper
            .query_selector(&format!("[data-testid=\"sp2-{category}\"]"))
            .unwrap()
            .unwrap()
            .text_content()
            .unwrap();
        assert!(
            row.contains("0%"),
            "{category} row shows a percent; got: {row}"
        );
    }
    assert!(
        wrapper
            .query_selector("[data-testid=\"sp2-counters\"]")
            .unwrap()
            .is_none(),
        "counters are not a separate row (owner's decision)"
    );
}

#[wasm_bindgen_test]
async fn step_progress_card_fills_the_current_band_track_from_progress() {
    // 40 % of A1-1 learned: the first track holds 80 % of its threshold.
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, || {
        view! { <StepProgressCard step_progress=Signal::from(step_progress(&[4], 10)) test_id="sp3" /> }.into_any()
    });
    tick().await;

    let fill = wrapper
        .query_selector("[data-testid=\"sp3-band-track-0\"] .progress-fill-layered")
        .unwrap()
        .unwrap()
        .get_attribute("style")
        .unwrap_or_default();
    assert!(
        fill.contains("80%"),
        "first track is 80 % full; got: {fill}"
    );
    let later = wrapper
        .query_selector("[data-testid=\"sp3-band-track-2\"] .progress-fill-layered")
        .unwrap()
        .unwrap()
        .get_attribute("style")
        .unwrap_or_default();
    assert!(
        later.contains("0%"),
        "future tiers stay empty; got: {later}"
    );
    let words = wrapper
        .query_selector("[data-testid=\"sp3-words\"]")
        .unwrap()
        .unwrap()
        .text_content()
        .unwrap();
    assert!(
        words.contains("80%"),
        "the words row shows the share of the threshold; got: {words}"
    );
}

#[wasm_bindgen_test]
async fn step_progress_card_prints_no_absolute_counts() {
    // Owner's word: absolute numbers confuse and scare — only the step
    // and the percent are shown.
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, || {
        view! { <StepProgressCard step_progress=Signal::from(step_progress(&[10, 3], 10)) test_id="sp4" /> }.into_any()
    });
    tick().await;

    let text = wrapper
        .query_selector("[data-testid=\"sp4\"]")
        .unwrap()
        .unwrap()
        .text_content()
        .unwrap();
    assert!(
        !text.contains('/'),
        "no «learned / total» figure; got: {text}"
    );
    assert!(text.contains("N5"), "reference level stays; got: {text}");
}

// ═══════════════════════════════════════════════════════════════════════
// LevelSkeleton
// ═══════════════════════════════════════════════════════════════════════

#[wasm_bindgen_test]
async fn level_skeleton_renders_skeleton_block() {
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, || view! { <LevelSkeleton /> }.into_any());
    tick().await;

    let blocks = wrapper
        .query_selector_all(".anima-skeleton-paper")
        .unwrap()
        .length();
    assert!(blocks > 0, "skeleton must render placeholder blocks");
}

#[wasm_bindgen_test]
async fn recent_study_category_tag_is_default_level() {
    // #2647 slice 5: every recent-study category shares the one light
    // non-interactive level (kanji/vocabulary/grammar/unknown were
    // Olive/Sage/Terracotta/Olive before the slice).
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, || {
        let items = ["kanji", "vocabulary", "grammar", "unknown-type"]
            .into_iter()
            .enumerate()
            .map(|(i, card_type)| RecentlyStudiedItem {
                card_id: format!("a{i}"),
                card_type: card_type.into(),
                japanese: "ねこ".into(),
                meaning: "кошка".into(),
                reading: None,
                short_description: None,
                example_sentence_id: None,
                example_word: None,
            })
            .collect::<Vec<_>>();
        view! {
            <StudiedTodayList
                items=Signal::from(items)
                known_kanji=Signal::derive(HashSet::new)
                test_id="st-pin"
            />
        }
        .into_any()
    });
    tick().await;

    let tags = wrapper
        .query_selector_all("[data-testid=\"st-pin\"] .tag")
        .unwrap();
    assert_eq!(
        tags.length(),
        4,
        "all four recent-study item categories must render a tag"
    );
    for i in 0..tags.length() {
        let tag = tags.get(i).unwrap().dyn_into::<web_sys::Element>().unwrap();
        let class = tag.get_attribute("class").unwrap_or_default();
        for colored in ["tag-filled", "tag-olive", "tag-terracotta", "tag-sage"] {
            assert!(
                !class.contains(colored),
                "recent-study tag must be Default level, no {colored}; got class: {class}"
            );
        }
    }
}

/// Карточка примера получает значение после дозагрузки деталей
/// (uwuwu#3488): тот же элемент списка с новым `meaning` показывает
/// строку значения, а не держит пустую строку прежней сборки строки.
#[wasm_bindgen_test]
async fn studied_today_list_shows_meaning_that_arrives_after_mount() {
    let (set_items, get_items) = shared_cell::<RwSignal<Vec<RecentlyStudiedItem>>>();
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, move || {
        let items = RwSignal::new(vec![RecentlyStudiedItem {
            card_id: "ex-1".into(),
            card_type: "vocabulary".into(),
            japanese: "深い".into(),
            meaning: String::new(),
            reading: None,
            short_description: None,
            example_sentence_id: Some(16766),
            example_word: None,
        }]);
        set_items.set(Some(items));
        view! {
            <StudiedTodayList
                items=Signal::from(items)
                known_kanji=Signal::derive(HashSet::new)
                test_id="st-late-meaning"
            />
        }
        .into_any()
    });
    let items = get_items.get().expect("signal captured");
    tick().await;

    let rows = || {
        wrapper
            .query_selector_all(
                "[data-testid=\"st-late-meaning\"] .recent-study-card .line-clamp-2",
            )
            .map(|nodes| nodes.length())
            .unwrap_or(0)
    };
    assert_eq!(rows(), 0, "empty meaning keeps the line hidden");

    items.update(|list| list[0].meaning = "Это озеро очень глубокое.".into());
    tick().await;

    assert_eq!(rows(), 1, "the arrived meaning is rendered");
    assert!(
        wrapper.inner_html().contains("Это озеро очень глубокое."),
        "the row carries the sentence translation"
    );
}

/// Клей публикации списка (uwuwu#3488, Low ревью кода): `publish_studied_today`
/// публикует список, дозагружает недостающий кусок примеров и патчит
/// значение в тот же сигнал. Значение приходит только из спавненной
/// задачи после fetch, пустой старт исключает ложный зелёный.
#[wasm_bindgen_test]
async fn publish_studied_today_backfills_example_meaning_from_cdn() {
    assert!(
        arm_task_panic_detector().await,
        "task-panic detector must arm"
    );
    origa::dictionary::example::reset_example_data_for_test();

    let (set_items, get_items) = shared_cell::<RwSignal<Vec<RecentlyStudiedItem>>>();
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, move || {
        let items = RwSignal::new(Vec::new());
        set_items.set(Some(items));
        crate::pages::home::studied_today_examples::publish_studied_today(
            items,
            vec![RecentlyStudiedItem {
                card_id: "ex-glue".into(),
                card_type: "vocabulary".into(),
                japanese: "家族".into(),
                meaning: String::new(),
                reading: None,
                short_description: None,
                example_sentence_id: Some(0),
                example_word: None,
            }],
            origa::domain::NativeLanguage::Russian,
            StoredValue::new(()),
        );
        view! { <div data-testid="st-glue">"x"</div> }.into_any()
    });
    let items = get_items.get().expect("signal captured");
    assert!(
        items.get_untracked()[0].meaning.is_empty(),
        "the chunk has not landed yet at publish time"
    );

    let filled = wait_until(
        || {
            items
                .get_untracked()
                .first()
                .is_some_and(|item| !item.meaning.is_empty())
        },
        100,
        200,
    )
    .await;
    assert!(
        filled,
        "backfill patches the sentence translation into the published list"
    );
    assert_eq!(
        items.get_untracked()[0].meaning,
        "Он не может видеться со своей семьей из-за своей напряженной работы."
    );
    assert_no_task_panic("publish_studied_today backfill");
}

// ═══════════════════════════════════════════════════════════════════════
// StatsSection
// ═══════════════════════════════════════════════════════════════════════

#[wasm_bindgen_test]
async fn stats_section_collapsed_by_default_and_expands_on_toggle() {
    use crate::pages::home::StatsSection;

    let wrapper = create_wrapper();
    let _unmount = leptos::mount::mount_to(wrapper.clone().unchecked_into(), move || {
        provide_i18n();
        view! {
            <StatsSection test_id="ss1">
                <p data-testid="ss1-inner">"inner content"</p>
            </StatsSection>
        }
        .into_any()
    });
    tick().await;

    let section = wrapper
        .query_selector("[data-testid=\"ss1\"]")
        .unwrap()
        .unwrap();
    let content = wrapper
        .query_selector("[data-testid=\"ss1-content\"]")
        .unwrap()
        .unwrap();

    let collapsed_class = content.class_name();
    assert!(
        collapsed_class.contains("hidden"),
        "stats section must start collapsed; got: {collapsed_class}"
    );

    let toggle = wrapper
        .query_selector("[data-testid=\"ss1-toggle\"]")
        .unwrap()
        .unwrap()
        .dyn_into::<web_sys::HtmlElement>()
        .unwrap();
    toggle.click();
    tick().await;

    let expanded_class = content.class_name();
    assert!(
        !expanded_class.contains("hidden"),
        "toggle must expand the section; got: {expanded_class}"
    );
    assert!(
        content.text_content().unwrap().contains("inner content"),
        "children must render inside the section"
    );
    let _ = section;
}

#[wasm_bindgen_test]
async fn stats_section_aria_expanded_toggles_explicit_values() {
    use crate::pages::home::StatsSection;

    let wrapper = create_wrapper();
    let _unmount = leptos::mount::mount_to(wrapper.clone().unchecked_into(), move || {
        provide_i18n();
        view! {
            <StatsSection test_id="ss-aria">
                <p data-testid="ss-aria-inner">"inner content"</p>
            </StatsSection>
        }
        .into_any()
    });
    tick().await;

    let toggle = || {
        wrapper
            .query_selector("[data-testid=\"ss-aria-toggle\"]")
            .unwrap()
            .unwrap()
            .dyn_into::<web_sys::HtmlElement>()
            .unwrap()
    };

    // Same ARIA contract as the JLPT card: explicit "true"/"false".
    let collapsed = toggle().get_attribute("aria-expanded");
    assert_eq!(
        collapsed.as_deref(),
        Some("false"),
        "collapsed toggle must carry aria-expanded=\"false\"; got: {collapsed:?}"
    );

    toggle().click();
    tick().await;

    let expanded = toggle().get_attribute("aria-expanded");
    assert_eq!(
        expanded.as_deref(),
        Some("true"),
        "expanded toggle must carry aria-expanded=\"true\"; got: {expanded:?}"
    );
}

// ═══════════════════════════════════════════════════════════════════════
// StudiedTodayList
// ═══════════════════════════════════════════════════════════════════════

#[wasm_bindgen_test]
async fn studied_today_list_empty_shows_placeholder() {
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, || {
        view! {
            <StudiedTodayList
                items=Signal::from(Vec::<RecentlyStudiedItem>::new())
                known_kanji=Signal::derive(HashSet::new)
                test_id="st1"
            />
        }
        .into_any()
    });
    tick().await;

    // The empty state must render the dedicated "nothing studied today"
    // block, not just any text (the header renders regardless).
    let empty_state = wrapper
        .query_selector("[data-testid=\"st1\"] .grid")
        .ok()
        .flatten();
    assert!(
        empty_state.is_none(),
        "no card grid may render for an empty list"
    );
    let text = wrapper.text_content().unwrap();
    assert!(
        text.contains('0'),
        "the item counter must show zero; got: {text}"
    );
}

#[wasm_bindgen_test]
async fn studied_today_list_renders_items_with_count() {
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, || {
        let items = vec![RecentlyStudiedItem {
            card_id: "a1".into(),
            card_type: "vocabulary".into(),
            japanese: "ねこ".into(),
            meaning: "кошка".into(),
            reading: None,
            short_description: None,
            example_sentence_id: None,
            example_word: None,
        }];
        view! {
            <StudiedTodayList
                items=Signal::from(items)
                known_kanji=Signal::derive(HashSet::new)
                test_id="st2"
            />
        }
        .into_any()
    });
    tick().await;

    let text = wrapper.text_content().unwrap();
    assert!(
        text.contains("ねこ"),
        "the studied word must render; got: {text}"
    );
    assert!(
        text.contains("кошка"),
        "the meaning must render; got: {text}"
    );
    assert!(text.contains('1'), "the item count must render");
}

/// Оговорки под цифрой «Изучали сегодня» нет (uwuwu#2995): блок считает
/// разные карты с оценкой за день и не поясняет состав текстом.
#[wasm_bindgen_test]
async fn studied_today_list_renders_no_caption() {
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, || {
        view! {
            <StudiedTodayList
                items=Signal::from(Vec::<RecentlyStudiedItem>::new())
                known_kanji=Signal::derive(HashSet::new)
                test_id="st3"
            />
        }
        .into_any()
    });
    tick().await;

    assert!(
        wrapper
            .query_selector("[data-testid=\"home-studied-today-caption\"]")
            .is_ok_and(|el| el.is_none()),
        "the studied-today caption is removed"
    );
}

// ═══════════════════════════════════════════════════════════════════════
// TodayOverviewCard — горизонт новых карт (uwuwu#2995)
// ═══════════════════════════════════════════════════════════════════════

/// Карточка «Обзор дня» с пустыми данными: для тестов горизонта важны
/// только проп `overview`/`forecast`, сам горизонт приходит отдельным
/// пропом.
fn mount_today_overview_card(
    wrapper: &web_sys::Element,
    test_id: &'static str,
    new_cards: origa::domain::NewCardsHorizon,
) {
    mount_with_i18n(wrapper, move || {
        view! {
            <TodayOverviewCard
                overview=Signal::from(origa::domain::TodayOverview::default())
                forecast=Signal::from(CompletionForecast::default())
                new_cards=Signal::from(new_cards)
                test_id=test_id
            />
        }
        .into_any()
    });
}

#[wasm_bindgen_test]
async fn today_overview_card_shows_new_cards_horizon() {
    use origa::domain::NewCardsHorizon;

    let wrapper = create_wrapper();
    mount_today_overview_card(&wrapper, "tod1", NewCardsHorizon::InLessons(42));
    tick().await;

    let line = wrapper
        .query_selector("[data-testid=\"tod1-new-cards\"]")
        .unwrap()
        .expect("the new-cards line must render");
    let text = line.text_content().unwrap();
    assert!(
        text.contains("42"),
        "the lessons estimate must show its number; got: {text}"
    );
}

#[wasm_bindgen_test]
async fn today_overview_card_hides_line_when_deck_is_exhausted() {
    use origa::domain::NewCardsHorizon;

    let wrapper = create_wrapper();
    mount_today_overview_card(&wrapper, "tod2", NewCardsHorizon::DeckExhausted);
    tick().await;

    assert_eq!(
        wrapper
            .query_selector("[data-testid=\"tod2-new-cards\"]")
            .unwrap()
            .expect("the line node stays in the DOM")
            .text_content()
            .unwrap(),
        "",
        "the deck-exhausted state carries the olive forecast label instead"
    );
}

/// A zero-count status card carries no progress bar (uwuwu#2648, audit
/// #2564 phase 3, slice S6): an empty track under a 0 reads as data that
/// is not there. Bars render once a count is non-zero, per card.
#[wasm_bindgen_test]
async fn today_overview_hides_zero_bars_and_shows_nonzero_bars() {
    let wrapper = create_wrapper();
    mount_today_overview_card(&wrapper, "tod3", origa::domain::NewCardsHorizon::NextLesson);
    tick().await;

    assert_eq!(
        wrapper
            .query_selector_all(".status-progress")
            .unwrap()
            .length(),
        0,
        "all-zero overview must not render any progress bar"
    );

    let wrapper = create_wrapper();
    // Adjacent boundary of the non-zero gate: one card already counts.
    let overview = origa::domain::TodayOverview {
        new_count: 1,
        learned_count: 0,
        in_progress_count: 0,
        difficult_count: 1,
        ..Default::default()
    };
    mount_with_i18n(&wrapper, move || {
        view! {
            <TodayOverviewCard
                overview=Signal::from(overview)
                forecast=Signal::from(CompletionForecast::default())
                new_cards=Signal::from(origa::domain::NewCardsHorizon::NextLesson)
                test_id="tod4"
            />
        }
        .into_any()
    });
    tick().await;

    assert_eq!(
        wrapper
            .query_selector_all(".status-progress")
            .unwrap()
            .length(),
        2,
        "only the two non-zero status cards render a bar; DOM: {}",
        wrapper.inner_html()
    );
    assert!(
        wrapper
            .query_selector(".status-card--new .status-progress")
            .unwrap()
            .is_some(),
        "the new-card bar must render when new_count > 0"
    );
    assert!(
        wrapper
            .query_selector(".status-card--difficult .status-progress")
            .unwrap()
            .is_some(),
        "the difficult-card bar must render when difficult_count > 0"
    );
    assert!(
        wrapper
            .query_selector(".status-card--learned .status-progress")
            .unwrap()
            .is_none(),
        "a zero learned card must stay without a bar"
    );
}

/// #2647 slice 6: the difficult status card drops its 2px terracotta
/// frame for the black 1px border-dark token; the progress fill keeps
/// the terracotta data color.
#[wasm_bindgen_test]
async fn difficult_status_card_frame_is_black_1px() {
    crate::test_support::inject_app_stylesheet();
    let wrapper = create_wrapper();
    let overview = origa::domain::TodayOverview {
        difficult_count: 1,
        ..Default::default()
    };
    mount_with_i18n(&wrapper, move || {
        view! {
            <TodayOverviewCard
                overview=Signal::from(overview)
                forecast=Signal::from(CompletionForecast::default())
                new_cards=Signal::from(origa::domain::NewCardsHorizon::NextLesson)
                test_id="tod-frame"
            />
        }
        .into_any()
    });
    tick().await;

    let card = wrapper
        .query_selector(".status-card--difficult")
        .unwrap()
        .expect("difficult card renders when difficult_count > 0");
    let style = web_sys::window()
        .expect("window")
        .get_computed_style(&card)
        .expect("computed style resolves")
        .expect("style present");
    assert_eq!(
        style
            .get_property_value("border-top-width")
            .unwrap_or_default()
            .trim(),
        "1px",
        "difficult card frame must be the 1px token, not the 2px guide"
    );

    let root = web_sys::window()
        .expect("window")
        .document()
        .expect("document")
        .document_element()
        .expect("html element");
    let token = web_sys::window()
        .expect("window")
        .get_computed_style(&root)
        .expect("root style")
        .expect("style present")
        .get_property_value("--border-dark")
        .unwrap_or_default();
    let hex = token.trim().trim_start_matches('#');
    assert!(hex.len() >= 6, "token --border-dark: {token:?}");
    let channels = [0, 2, 4].map(|i| u8::from_str_radix(&hex[i..i + 2], 16).expect("hex channel"));
    let expected = format!("rgb({}, {}, {})", channels[0], channels[1], channels[2]);
    let actual = style
        .get_property_value("border-top-color")
        .unwrap_or_default();
    assert_eq!(
        actual.trim(),
        expected,
        "difficult card frame must use the border-dark token"
    );
}
