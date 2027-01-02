//! WASM render tests for `pages/home` components: `WelcomeCard`,
//! `JlptProgressCard`, `JlptSkeleton`, `CategoryProgressGrid`,
//! `AccuracyChartCard`, `StudiedTodayList`, `TodayOverviewCard`.

#![cfg(all(target_arch = "wasm32", test))]

use std::collections::HashSet;

use leptos::prelude::*;
use leptos::task::tick;
use wasm_bindgen::JsCast;
use wasm_bindgen_test::*;

use crate::pages::home::category_grid::CategoryProgressGrid;
use crate::pages::home::dashboard_stats::{CompletionForecast, RecentlyStudiedItem};
use crate::pages::home::{
    JftReadinessCard, JlptProgressCard, JlptSkeleton, StudiedTodayList, TodayOverviewCard,
    WelcomeCard,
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
// JlptProgressCard
// ═══════════════════════════════════════════════════════════════════════

#[wasm_bindgen_test]
async fn jlpt_progress_card_shows_current_level_stamp() {
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, || {
        let progress = origa::domain::JlptProgress::new();
        view! {
            <JlptProgressCard jlpt_progress=Signal::from(progress) test_id="jp1" />
        }
        .into_any()
    });
    tick().await;

    let stamp = wrapper
        .query_selector("[data-testid=\"jp1-stamp\"]")
        .unwrap()
        .unwrap()
        .text_content()
        .unwrap();
    assert!(stamp.contains("JLPT"), "stamp must render; got: {stamp}");
}

#[wasm_bindgen_test]
async fn jlpt_progress_card_percentage_renders() {
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, || {
        let progress = origa::domain::JlptProgress::new();
        view! {
            <JlptProgressCard jlpt_progress=Signal::from(progress) test_id="jp2" />
        }
        .into_any()
    });
    tick().await;

    let pct = wrapper
        .query_selector("[data-testid=\"jp2-pct\"]")
        .unwrap()
        .unwrap()
        .text_content()
        .unwrap();
    assert!(pct.contains('%'), "percentage must render; got: {pct}");
}

#[wasm_bindgen_test]
async fn jlpt_progress_card_toggle_expands_categories() {
    let wrapper = create_wrapper();
    let _mount = mount_with_router(&wrapper, || {
        let progress = origa::domain::JlptProgress::new();
        view! {
            <JlptProgressCard jlpt_progress=Signal::from(progress) test_id="jp3" />
        }
        .into_any()
    });
    tick().await;

    // Collapsed by default: the category matrix is absent.
    let grid_before = wrapper.query_selector("[data-testid=\"jp3-expanded\"]");
    assert!(
        grid_before.is_ok_and(|g| g.is_none()),
        "matrix must not render while collapsed"
    );

    let toggle = wrapper
        .query_selector("[data-testid=\"jp3-toggle\"]")
        .unwrap()
        .unwrap()
        .dyn_into::<web_sys::HtmlElement>()
        .unwrap();
    toggle.click();
    tick().await;

    let section = wrapper.query_selector("[data-testid=\"jp3-categories\"]");
    assert!(
        section.is_ok_and(|p| p.is_some()),
        "categories section must render"
    );

    // All four category tiles render inside the expanded matrix.
    for tile in ["kanji", "words", "grammar", "counters"] {
        let tile_node = wrapper.query_selector(&format!("[data-testid=\"jp3-expanded-{tile}\"]"));
        assert!(
            tile_node.is_ok_and(|t| t.is_some()),
            "{tile} tile must render in the expanded matrix"
        );
    }
}

#[wasm_bindgen_test]
async fn jlpt_progress_card_aria_expanded_toggles_explicit_values() {
    let wrapper = create_wrapper();
    let _mount = mount_with_router(&wrapper, || {
        let progress = origa::domain::JlptProgress::new();
        view! {
            <JlptProgressCard jlpt_progress=Signal::from(progress) test_id="jp-aria" />
        }
        .into_any()
    });
    tick().await;

    let toggle = || {
        wrapper
            .query_selector("[data-testid=\"jp-aria-toggle\"]")
            .unwrap()
            .unwrap()
            .dyn_into::<web_sys::HtmlElement>()
            .unwrap()
    };

    // ARIA requires explicit "true"/"false": a presence-only attribute
    // (empty value) reads as undefined to screen readers.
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

#[wasm_bindgen_test]
async fn jlpt_progress_card_arrow_rotates_when_expanded() {
    use leptos_icons::Icon;

    let wrapper = create_wrapper();
    let _mount = mount_with_router(&wrapper, || {
        let progress = origa::domain::JlptProgress::new();
        view! {
            <div>
                <JlptProgressCard jlpt_progress=Signal::from(progress) test_id="jp-arrow" />
                <div data-testid="ref-jp-chevron">
                    <Icon icon=icondata::LuChevronDown width="1em" height="1em" />
                </div>
            </div>
        }
        .into_any()
    });
    tick().await;

    let arrow = || {
        wrapper
            .query_selector("[data-testid=\"jp-arrow-toggle\"] span[aria-hidden=\"true\"]")
            .unwrap()
            .unwrap()
            .dyn_into::<web_sys::HtmlElement>()
            .unwrap()
    };
    let glyph_svg = arrow()
        .query_selector("svg")
        .expect("query ok")
        .expect("JLPT progress arrow must render the LuChevronDown svg");
    let reference_svg = wrapper
        .query_selector("[data-testid=\"ref-jp-chevron\"] svg")
        .expect("query ok")
        .expect("reference LuChevronDown svg");
    assert_eq!(
        glyph_svg.inner_html(),
        reference_svg.inner_html(),
        "JLPT progress arrow must use the LuChevronDown glyph, not a text triangle"
    );
    let collapsed_style = arrow().get_attribute("style").unwrap_or_default();
    assert!(
        collapsed_style.contains("rotate(0deg)"),
        "collapsed arrow must not be rotated; got: {collapsed_style}"
    );

    let toggle = wrapper
        .query_selector("[data-testid=\"jp-arrow-toggle\"]")
        .unwrap()
        .unwrap()
        .dyn_into::<web_sys::HtmlElement>()
        .unwrap();
    toggle.click();
    tick().await;

    let expanded_style = arrow().get_attribute("style").unwrap_or_default();
    assert!(
        expanded_style.contains("rotate(180deg)"),
        "expanded arrow must rotate 180deg; got: {expanded_style}"
    );
}

#[wasm_bindgen_test]
async fn stats_section_arrow_rotates_when_expanded() {
    use crate::pages::home::StatsSection;
    use leptos_icons::Icon;

    let wrapper = create_wrapper();
    let _unmount = leptos::mount::mount_to(wrapper.clone().unchecked_into(), move || {
        provide_i18n();
        view! {
            <div>
                <StatsSection test_id="ss-arrow">
                    <p>"inner content"</p>
                </StatsSection>
                <div data-testid="ref-ss-chevron">
                    <Icon icon=icondata::LuChevronDown width="1em" height="1em" />
                </div>
            </div>
        }
        .into_any()
    });
    tick().await;

    let arrow = || {
        wrapper
            .query_selector("[data-testid=\"ss-arrow-toggle\"] span[aria-hidden=\"true\"]")
            .unwrap()
            .unwrap()
            .dyn_into::<web_sys::HtmlElement>()
            .unwrap()
    };
    let glyph_svg = arrow()
        .query_selector("svg")
        .expect("query ok")
        .expect("stats section arrow must render the LuChevronDown svg");
    let reference_svg = wrapper
        .query_selector("[data-testid=\"ref-ss-chevron\"] svg")
        .expect("query ok")
        .expect("reference LuChevronDown svg");
    assert_eq!(
        glyph_svg.inner_html(),
        reference_svg.inner_html(),
        "stats section arrow must use the LuChevronDown glyph, not a text triangle"
    );
    let collapsed_style = arrow().get_attribute("style").unwrap_or_default();
    assert!(
        collapsed_style.contains("rotate(0deg)"),
        "collapsed arrow must not be rotated; got: {collapsed_style}"
    );

    let toggle = wrapper
        .query_selector("[data-testid=\"ss-arrow-toggle\"]")
        .unwrap()
        .unwrap()
        .dyn_into::<web_sys::HtmlElement>()
        .unwrap();
    toggle.click();
    tick().await;

    let expanded_style = arrow().get_attribute("style").unwrap_or_default();
    assert!(
        expanded_style.contains("rotate(180deg)"),
        "expanded arrow must rotate 180deg; got: {expanded_style}"
    );
}

// ═══════════════════════════════════════════════════════════════════════
// JlptSkeleton
// ═══════════════════════════════════════════════════════════════════════

#[wasm_bindgen_test]
async fn jlpt_skeleton_renders_skeleton_block() {
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, || view! { <JlptSkeleton /> }.into_any());
    tick().await;

    let blocks = wrapper
        .query_selector_all(".anima-skeleton-paper")
        .unwrap()
        .length();
    assert!(blocks > 0, "skeleton must render placeholder blocks");
}

// ═══════════════════════════════════════════════════════════════════════
// CategoryProgressGrid
// ═══════════════════════════════════════════════════════════════════════

#[wasm_bindgen_test]
async fn category_progress_grid_renders_three_linked_tiles() {
    let wrapper = create_wrapper();
    let _mount = mount_with_router(&wrapper, || {
        let progress = origa::domain::CategoryProgress::new();
        let (p1, p2, p3) = (progress.clone(), progress.clone(), progress);
        view! {
            <CategoryProgressGrid
                kanji_progress=Signal::from(p1)
                words_progress=Signal::from(p2)
                grammar_progress=Signal::from(p3)
                test_id="cg1"
            />
        }
        .into_any()
    });
    tick().await;

    let grid = wrapper
        .query_selector("[data-testid=\"cg1\"]")
        .unwrap()
        .unwrap();
    for section in ["kanji", "words", "grammar"] {
        let tile = grid.query_selector(&format!("[data-testid=\"cg1-{section}\"]"));
        assert!(
            tile.is_ok_and(|t| t.is_some()),
            "{section} tile must render"
        );
    }
}

#[wasm_bindgen_test]
async fn category_progress_grid_shows_percentage_per_tile() {
    let wrapper = create_wrapper();
    let _mount = mount_with_router(&wrapper, || {
        let progress = origa::domain::CategoryProgress {
            learned: 5,
            projected: 5,
            total: 10,
        };
        view! {
            <CategoryProgressGrid
                kanji_progress=Signal::from(progress)
                words_progress=Signal::from(origa::domain::CategoryProgress::new())
                grammar_progress=Signal::from(origa::domain::CategoryProgress::new())
                test_id="cg2"
            />
        }
        .into_any()
    });
    tick().await;

    let kanji = wrapper
        .query_selector("[data-testid=\"cg2-kanji\"]")
        .unwrap()
        .unwrap();
    let text = kanji.text_content().unwrap();
    assert!(
        text.contains("5 / 10"),
        "5 of 10 learned must show the ratio; got: {text}"
    );
}

/// uwuwu#2128: UI prints the counter ratio it receives verbatim. The
/// binding-to-progress path is covered by the domain integration test.
#[wasm_bindgen_test]
async fn jlpt_progress_card_expands_and_prints_counter_learned_over_total() {
    let wrapper = create_wrapper();
    let _mount = mount_with_router(&wrapper, || {
        let mut update = origa::domain::ProgressUpdate::default();
        update
            .learned
            .counters
            .insert(origa::domain::JapaneseLevel::N5, 4);
        update
            .total
            .counters
            .insert(origa::domain::JapaneseLevel::N5, 14);
        let mut progress = origa::domain::JlptProgress::new();
        progress.recalculate(update);
        view! {
            <JlptProgressCard jlpt_progress=Signal::from(progress) test_id="jp-counters" />
        }
        .into_any()
    });
    tick().await;

    let toggle = wrapper
        .query_selector("[data-testid=\"jp-counters-toggle\"]")
        .unwrap()
        .unwrap()
        .dyn_into::<web_sys::HtmlElement>()
        .unwrap();
    toggle.click();
    tick().await;

    let tile = wrapper
        .query_selector("[data-testid=\"jp-counters-expanded-counters\"]")
        .unwrap()
        .unwrap();
    let text = tile.text_content().unwrap();
    assert!(
        text.contains("4 / 14"),
        "counter tile must print learned / total; got: {text}"
    );
}

#[wasm_bindgen_test]
async fn category_progress_grid_tiles_keep_navigation_targets() {
    // The tile is a navigational link first (issue #415): if a refactor
    // ever drops the <A href> or retargets a section, this must fail —
    // the presence-only tests above cannot see a lost href.
    let wrapper = create_wrapper();
    let _mount = mount_with_router(&wrapper, || {
        let progress = origa::domain::CategoryProgress::new();
        let (p1, p2, p3, p4) = (
            progress.clone(),
            progress.clone(),
            progress.clone(),
            progress,
        );
        view! {
            <CategoryProgressGrid
                kanji_progress=Signal::from(p1)
                words_progress=Signal::from(p2)
                grammar_progress=Signal::from(p3)
                counters_progress=Signal::from(p4)
                test_id="cg3"
            />
        }
        .into_any()
    });
    tick().await;

    let grid = wrapper
        .query_selector("[data-testid=\"cg3\"]")
        .unwrap()
        .unwrap();
    for (section, href) in [
        ("kanji", "/kanji"),
        ("words", "/words"),
        ("grammar", "/grammar"),
        ("counters", "/counters"),
    ] {
        // The <A> is the tile's parent (the test id sits on the inner
        // div), so the link is matched from outside in.
        let link = grid.query_selector(&format!(
            "a[href=\"{href}\"] [data-testid=\"cg3-{section}\"]"
        ));
        assert!(
            link.is_ok_and(|l| l.is_some()),
            "{section} tile must keep its {href} link target"
        );
    }
}

#[wasm_bindgen_test]
async fn category_tiles_use_nav_route_icons() {
    // uwuwu#2647 slice 1: каждая плитка рендерит тот же глиф, что
    // NavRoute::icon() её маршрута (сверка с nav_config, не с литералами).
    use crate::ui_components::NavRoute;
    use leptos_icons::Icon;

    let wrapper = create_wrapper();
    let _mount = mount_with_router(&wrapper, || {
        let progress = origa::domain::CategoryProgress::new();
        let (p1, p2, p3, p4) = (
            progress.clone(),
            progress.clone(),
            progress.clone(),
            progress,
        );
        view! {
            <div>
                <CategoryProgressGrid
                    kanji_progress=Signal::from(p1)
                    words_progress=Signal::from(p2)
                    grammar_progress=Signal::from(p3)
                    counters_progress=Signal::from(p4)
                    test_id="cg-icons"
                />
                <div data-testid="ref-kanji">
                    <Icon icon=NavRoute::Kanji.icon() width="18" height="18" />
                </div>
                <div data-testid="ref-words">
                    <Icon icon=NavRoute::Words.icon() width="18" height="18" />
                </div>
                <div data-testid="ref-grammar">
                    <Icon icon=NavRoute::Grammar.icon() width="18" height="18" />
                </div>
                <div data-testid="ref-counters">
                    <Icon icon=NavRoute::Counters.icon() width="18" height="18" />
                </div>
            </div>
        }
        .into_any()
    });
    tick().await;

    for (section, route) in [
        ("kanji", NavRoute::Kanji),
        ("words", NavRoute::Words),
        ("grammar", NavRoute::Grammar),
        ("counters", NavRoute::Counters),
    ] {
        let tile = wrapper
            .query_selector(&format!("[data-testid=\"cg-icons-{section}\"]"))
            .unwrap()
            .unwrap_or_else(|| panic!("{section} tile must render"));
        let tile_svg = tile
            .query_selector("svg")
            .unwrap()
            .unwrap_or_else(|| panic!("{section} tile must render an icon svg"));
        let reference = wrapper
            .query_selector(&format!("[data-testid=\"ref-{section}\"]"))
            .unwrap()
            .unwrap();
        let ref_svg = reference.query_selector("svg").unwrap().unwrap();
        assert_eq!(
            tile_svg.inner_html(),
            ref_svg.inner_html(),
            "{section} tile icon must be NavRoute::{route:?}.icon()",
        );
    }
}

#[wasm_bindgen_test]
async fn jft_badge_tag_is_default_level() {
    // #2647 slice 5: the JFT stamp sits at the same light level as the
    // neighbouring JLPT tag — not the Filled black level.
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, || {
        view! {
            <JftReadinessCard
                coverage=Signal::derive(|| readiness_fixture_coverage("mine_1"))
                test_id="jft-pin"
            />
        }
        .into_any()
    });
    tick().await;

    let tag = wrapper
        .query_selector("[data-testid=\"jft-pin-stamp\"]")
        .unwrap()
        .unwrap();
    let class = tag.get_attribute("class").unwrap_or_default();
    for colored in ["tag-filled", "tag-olive", "tag-terracotta", "tag-sage"] {
        assert!(
            !class.contains(colored),
            "JFT badge must be Default level; got class: {class}"
        );
    }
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
// JftReadinessCard
// ═══════════════════════════════════════════════════════════════════════

/// A minimal catalog fixture: one Can-do per band, lesson ids mirroring the
/// CDN set-id shape. Renders three rows with known numbers.
fn readiness_fixture_coverage(imported: &str) -> origa::domain::JftCoverage {
    let json = format!(
        r#"{{"version": 1, "can_dos": [
            {{"id": 1, "level": "A1", "band": "A1", "lesson": "{imported}"}},
            {{"id": 2, "level": "A2", "band": "A2.1", "lesson": "other_1"}},
            {{"id": 3, "level": "A2", "band": "A2", "lesson": "other_2"}}
        ]}}"#
    );
    origa::domain::JftCandoCatalog::parse(&json)
        .expect("fixture parses")
        .coverage(&HashSet::from([imported.to_string()]))
}

#[wasm_bindgen_test]
async fn jft_readiness_card_renders_single_current_band_bar() {
    let wrapper = create_wrapper();
    mount_with_i18n(&wrapper, || {
        view! {
            <JftReadinessCard
                coverage=Signal::derive(|| readiness_fixture_coverage("mine_1"))
                test_id="jft1"
            />
        }
        .into_any()
    });
    tick().await;

    // The fixture imports the single A1 Can-do: A1 is cleared (100% ≥ 90),
    // so the tracker shows the next band in the course path — A2.1 at 0%.
    let stamp = wrapper
        .query_selector("[data-testid=\"jft1-stamp\"]")
        .unwrap()
        .unwrap()
        .text_content()
        .unwrap();
    assert!(stamp.contains("JFT-Basic A2.1"), "stamp text; got: {stamp}");

    let pct = wrapper
        .query_selector("[data-testid=\"jft1-pct\"]")
        .unwrap()
        .unwrap()
        .text_content()
        .unwrap();
    assert!(pct.contains("0%"), "current band percentage; got: {pct}");

    // Exactly one progress row: the per-band rows are gone by design.
    assert!(
        wrapper
            .query_selector("[data-testid=\"jft1-progress\"]")
            .is_ok_and(|el| el.is_some()),
        "the single progress row must render"
    );
    assert!(
        !wrapper.inner_html().contains("home-jft-band-"),
        "no per-band rows must remain"
    );
}

#[wasm_bindgen_test]
async fn jft_readiness_card_visibility_tracks_coverage_signal() {
    // The home page wraps the card in <Show when=coverage.is_some()>; the
    // same gate must hide the card for None (offline catalog, no imports)
    // and reveal it once a coverage lands.
    let wrapper = create_wrapper();
    let coverage: RwSignal<Option<origa::domain::JftCoverage>> = RwSignal::new(None);
    mount_with_i18n(&wrapper, move || {
        view! {
            <Show when=move || coverage.get().is_some()>
                <JftReadinessCard
                    coverage=Signal::derive(move || {
                        coverage.get().expect("guarded by the enclosing Show")
                    })
                    test_id="jft2"
                />
            </Show>
        }
        .into_any()
    });
    tick().await;

    assert!(
        wrapper
            .query_selector("[data-testid=\"jft2\"]")
            .is_ok_and(|el| el.is_none()),
        "card must be hidden while coverage is None"
    );

    coverage.set(Some(readiness_fixture_coverage("mine_1")));
    tick().await;

    assert!(
        wrapper
            .query_selector("[data-testid=\"jft2\"]")
            .is_ok_and(|el| el.is_some()),
        "card must render once coverage arrives"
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
