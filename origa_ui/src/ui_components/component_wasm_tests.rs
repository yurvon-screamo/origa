//! Component-level WASM tests for pure UI components.
//!
//! These tests mount real Leptos components into a headless browser DOM
//! and assert on the rendered HTML — catching bugs that `cargo test`
//! (no rendering) and BDD (testid-only assertions) miss.
//!
//! All components in this file have **zero external dependencies**
//! (no i18n, no context, no effects) — they are pure presentational.
//!
//! Run locally:
//! ```bash
//! wasm-pack test --headless --chrome origa_ui --features csr -- component_wasm_tests
//! ```

#![cfg(all(target_arch = "wasm32", test))]

use leptos::prelude::*;
use leptos::task::tick;
use wasm_bindgen::JsCast;
use wasm_bindgen_test::*;

use crate::ui_components::{
    AudioPlayer, Avatar, AvatarSize, Button, ButtonSize, ButtonVariant, Card, ChartLine, Checkbox,
    DeleteButton, DisclosureChevron, Divider, DividerVariant, FavoriteButton, FilterTag, Logo,
    LogoSize, MultiLineChart, Tag, TagVariant, WordTranslations,
};

use crate::test_support::{create_wrapper, inject_app_stylesheet, mount_to_wrapper, shared_cell};

// ═══════════════════════════════════════════════════════════════════════
// Tag
// ═══════════════════════════════════════════════════════════════════════

#[wasm_bindgen_test]
async fn tag_default_variant_no_special_class() {
    let wrapper = create_wrapper();
    mount_to_wrapper(&wrapper, || {
        view! { <Tag variant=TagVariant::Default>"N5"</Tag> }.into_any()
    });
    tick().await;

    let el = wrapper.query_selector(".tag").unwrap().unwrap();
    let class = el.get_attribute("class").unwrap_or_default();
    assert!(
        !class.contains("tag-filled") && !class.contains("tag-olive"),
        "default variant must not add special class; got: {class}"
    );
}

#[wasm_bindgen_test]
async fn tag_olive_variant_adds_class() {
    let wrapper = create_wrapper();
    mount_to_wrapper(&wrapper, || {
        view! { <Tag variant=TagVariant::Olive>"Kanji"</Tag> }.into_any()
    });
    tick().await;

    let el = wrapper.query_selector(".tag").unwrap().unwrap();
    let class = el.get_attribute("class").unwrap_or_default();
    assert!(class.contains("tag-olive"), "got: {class}");
}

#[wasm_bindgen_test]
async fn tag_terracotta_variant_adds_class() {
    let wrapper = create_wrapper();
    mount_to_wrapper(&wrapper, || {
        view! { <Tag variant=TagVariant::Terracotta>"Grammar"</Tag> }.into_any()
    });
    tick().await;

    let el = wrapper.query_selector(".tag").unwrap().unwrap();
    let class = el.get_attribute("class").unwrap_or_default();
    assert!(class.contains("tag-terracotta"), "got: {class}");
}

#[wasm_bindgen_test]
async fn tag_sage_variant_adds_class() {
    let wrapper = create_wrapper();
    mount_to_wrapper(&wrapper, || {
        view! { <Tag variant=TagVariant::Sage>"Phrase"</Tag> }.into_any()
    });
    tick().await;

    let el = wrapper.query_selector(".tag").unwrap().unwrap();
    let class = el.get_attribute("class").unwrap_or_default();
    assert!(class.contains("tag-sage"), "got: {class}");
}

#[wasm_bindgen_test]
async fn tag_filled_variant_adds_class() {
    let wrapper = create_wrapper();
    mount_to_wrapper(&wrapper, || {
        view! { <Tag variant=TagVariant::Filled>"Vocab"</Tag> }.into_any()
    });
    tick().await;

    let el = wrapper.query_selector(".tag").unwrap().unwrap();
    let class = el.get_attribute("class").unwrap_or_default();
    assert!(class.contains("tag-filled"), "got: {class}");
}

#[wasm_bindgen_test]
async fn tag_renders_children_text() {
    let wrapper = create_wrapper();
    mount_to_wrapper(&wrapper, || {
        view! { <Tag variant=TagVariant::Olive test_id="my-tag">"漢字"</Tag> }.into_any()
    });
    tick().await;

    let el = wrapper
        .query_selector("[data-testid=\"my-tag\"]")
        .unwrap()
        .unwrap();
    let text = el.text_content().unwrap();
    assert!(text.contains("漢字"), "got: {text}");
}

#[wasm_bindgen_test]
async fn tag_test_id_attribute_set() {
    let wrapper = create_wrapper();
    mount_to_wrapper(&wrapper, || {
        view! { <Tag variant=TagVariant::Default test_id="level-tag">"N4"</Tag> }.into_any()
    });
    tick().await;

    let el = wrapper.query_selector("[data-testid=\"level-tag\"]");
    assert!(
        el.is_ok_and(|e| e.is_some()),
        "tag must be findable by test_id"
    );
}

#[wasm_bindgen_test]
async fn tag_empty_test_id_no_attribute() {
    let wrapper = create_wrapper();
    mount_to_wrapper(&wrapper, || {
        view! { <Tag variant=TagVariant::Default>"N3"</Tag> }.into_any()
    });
    tick().await;

    let el = wrapper.query_selector(".tag").unwrap().unwrap();
    assert!(
        !el.has_attribute("data-testid"),
        "tag without explicit test_id must not have data-testid"
    );
}

#[wasm_bindgen_test]
async fn tag_with_on_click_renders_button() {
    let wrapper = create_wrapper();
    mount_to_wrapper(&wrapper, || {
        view! {
            <Tag variant=TagVariant::Default
                on_click=Callback::new(|_ev: leptos::ev::MouseEvent| {})
                test_id="clickable-tag"
            >"Click"</Tag>
        }
        .into_any()
    });
    tick().await;

    let el = wrapper.query_selector("button.tag").unwrap().unwrap();
    let class = el.get_attribute("class").unwrap_or_default();
    assert!(class.contains("tag-clickable"), "got: {class}");
}

#[wasm_bindgen_test]
async fn tag_without_on_click_renders_span() {
    let wrapper = create_wrapper();
    mount_to_wrapper(&wrapper, || {
        view! { <Tag variant=TagVariant::Default>"Plain"</Tag> }.into_any()
    });
    tick().await;

    let el = wrapper.query_selector("span.tag").unwrap().unwrap();
    let class = el.get_attribute("class").unwrap_or_default();
    assert!(!class.contains("tag-clickable"), "got: {class}");
}

// ═══════════════════════════════════════════════════════════════════════
// Button
// ═══════════════════════════════════════════════════════════════════════

#[wasm_bindgen_test]
async fn button_default_variant_no_special_class() {
    let wrapper = create_wrapper();
    mount_to_wrapper(&wrapper, || {
        view! { <Button variant=ButtonVariant::Default>"OK"</Button> }.into_any()
    });
    tick().await;

    let el = wrapper.query_selector("button.btn").unwrap().unwrap();
    let class = el.get_attribute("class").unwrap_or_default();
    assert!(
        !class.contains("btn-filled")
            && !class.contains("btn-olive")
            && !class.contains("btn-ghost"),
        "default variant must not add special class; got: {class}"
    );
}

#[wasm_bindgen_test]
async fn button_filled_variant_adds_class() {
    let wrapper = create_wrapper();
    mount_to_wrapper(&wrapper, || {
        view! { <Button variant=ButtonVariant::Filled>"Submit"</Button> }.into_any()
    });
    tick().await;

    let el = wrapper.query_selector("button.btn").unwrap().unwrap();
    let class = el.get_attribute("class").unwrap_or_default();
    assert!(class.contains("btn-filled"), "got: {class}");
}

#[wasm_bindgen_test]
async fn button_olive_variant_adds_class() {
    let wrapper = create_wrapper();
    mount_to_wrapper(&wrapper, || {
        view! { <Button variant=ButtonVariant::Olive>"Next"</Button> }.into_any()
    });
    tick().await;

    let el = wrapper.query_selector("button.btn").unwrap().unwrap();
    let class = el.get_attribute("class").unwrap_or_default();
    assert!(class.contains("btn-olive"), "got: {class}");
}

#[wasm_bindgen_test]
async fn button_ghost_variant_adds_class() {
    let wrapper = create_wrapper();
    mount_to_wrapper(&wrapper, || {
        view! { <Button variant=ButtonVariant::Ghost>"Skip"</Button> }.into_any()
    });
    tick().await;

    let el = wrapper.query_selector("button.btn").unwrap().unwrap();
    let class = el.get_attribute("class").unwrap_or_default();
    assert!(class.contains("btn-ghost"), "got: {class}");
}

#[wasm_bindgen_test]
async fn button_error_variant_adds_class() {
    let wrapper = create_wrapper();
    mount_to_wrapper(&wrapper, || {
        view! { <Button variant=ButtonVariant::Error>"Delete"</Button> }.into_any()
    });
    tick().await;

    let el = wrapper.query_selector("button.btn").unwrap().unwrap();
    let class = el.get_attribute("class").unwrap_or_default();
    assert!(class.contains("btn-error"), "got: {class}");
}

#[wasm_bindgen_test]
async fn audio_player_button_square_frame_and_state_icons() {
    // #2647 slice 7: плеер — квадратная кнопка с рамкой 1px; иконки по
    // состояниям: idle LuPlay, playing LuPause, loading LuLoader.
    use leptos_icons::Icon;

    let wrapper = create_wrapper();
    mount_to_wrapper(&wrapper, || {
        view! {
            <div>
                <AudioPlayer path="phrases/audio/test.opus" test_id="ap-pin" />
                <div data-testid="ref-play">
                    <Icon icon=icondata::LuPlay width="1.5em" height="1.5em" />
                </div>
                <div data-testid="ref-pause">
                    <Icon icon=icondata::LuPause width="1.5em" height="1.5em" />
                </div>
                <div data-testid="ref-loader">
                    <Icon icon=icondata::LuLoader width="1.5em" height="1.5em" />
                </div>
            </div>
        }
        .into_any()
    });
    tick().await;

    let btn = wrapper
        .query_selector("[data-testid=\"ap-pin\"] .audio-player-btn")
        .unwrap()
        .unwrap();
    let class = btn.get_attribute("class").unwrap_or_default();
    assert!(
        !class.contains("rounded-full"),
        "player button must be square; got: {class}"
    );
    // Tailwind-утилиты в wasm-окружении не вычисляются — рамка пинится классом.
    assert!(
        class.split_whitespace().any(|c| c == "border"),
        "player button must carry the 1px border width class; got: {class}"
    );
    assert!(
        class.contains("border-[var(--border-dark)]"),
        "player button must carry the 1px frame class; got: {class}"
    );

    let assert_icon = |expected_testid: &str, state_name: &str| {
        let btn = wrapper
            .query_selector("[data-testid=\"ap-pin\"] .audio-player-btn")
            .unwrap()
            .unwrap();
        let btn_svg = btn
            .query_selector("svg")
            .expect("svg")
            .expect("svg rendered");
        let reference = wrapper
            .query_selector(&format!("[data-testid=\"{expected_testid}\"]"))
            .unwrap()
            .unwrap();
        let ref_svg = reference.query_selector("svg").unwrap().unwrap();
        assert_eq!(
            btn_svg.inner_html(),
            ref_svg.inner_html(),
            "player icon in state {state_name} must match {expected_testid}",
        );
    };

    // Idle — начальное состояние без autoplay.
    assert_icon("ref-play", "idle");

    let audio_el = wrapper
        .query_selector("[data-testid=\"ap-pin\"] audio")
        .unwrap()
        .unwrap();
    let dispatch = |event: &str| {
        let ev = web_sys::Event::new(event).expect("event");
        let _ = audio_el.dispatch_event(&ev);
    };

    dispatch("playing");
    tick().await;
    assert_icon("ref-pause", "playing");

    dispatch("waiting");
    tick().await;
    assert_icon("ref-loader", "loading");
}

#[wasm_bindgen_test]
async fn sanctioned_round_exceptions_keep_round_shape() {
    // #2647 slice 7: санкционированные исключения остаются круглыми —
    // логотип (класс), radio-box и спиннеры (computed border-radius).
    let wrapper = create_wrapper();
    mount_to_wrapper(&wrapper, || {
        view! {
            <div>
                <Logo size=LogoSize::Sm />
                <div class="radio-box" data-testid="ex-radio"></div>
                <span class="spinner" data-testid="ex-spinner"></span>
                <button class="quiz-option-correct" data-testid="ex-quiz-marker">
                    "ok"
                </button>
            </div>
        }
        .into_any()
    });
    tick().await;

    let logo_wrap = wrapper
        .query_selector(".rounded-full")
        .unwrap()
        .expect("logo keeps its rounded-full wrapper (sanctioned exception)");
    let _ = logo_wrap;

    // Кастомный CSS (radio-box/spinner) инжектится явно: mount_to_wrapper
    // bare HTML без стилей, computed был бы пуст.
    crate::test_support::inject_app_stylesheet();
    let window = web_sys::window().expect("window");
    for testid in ["ex-radio", "ex-spinner"] {
        let el = wrapper
            .query_selector(&format!("[data-testid=\"{testid}\"]"))
            .unwrap()
            .unwrap();
        let style = window
            .get_computed_style(&el)
            .expect("computed style resolves")
            .expect("style exists");
        assert_eq!(
            style
                .get_property_value("border-radius")
                .unwrap_or_default(),
            "50%",
            "{testid} must stay round (sanctioned exception)",
        );
    }
    // Quiz result marker is a CSS ::after disc (no DOM node) — read the
    // pseudo-element computed style directly (#2647 round 4): the last
    // sanctioned round exception without a pin.
    let marker = wrapper
        .query_selector("[data-testid=\"ex-quiz-marker\"]")
        .unwrap()
        .unwrap()
        .dyn_into::<web_sys::Element>()
        .unwrap();
    let pseudo = window
        .get_computed_style_with_pseudo_elt(&marker, "::after")
        .expect("pseudo computed style resolves")
        .expect("pseudo style exists");
    assert_eq!(
        pseudo
            .get_property_value("border-radius")
            .unwrap_or_default(),
        "50%",
        "quiz marker ::after must stay round (sanctioned exception)",
    );
    assert_eq!(
        pseudo.get_property_value("width").unwrap_or_default(),
        "20px",
        "quiz marker ::after keeps its sanctioned 20px disc size",
    );
}

#[wasm_bindgen_test]
async fn audio_buttons_button_has_1px_frame() {
    // #2647 slice 7: базовая .audio-btn несёт рамку 1px custom-CSS —
    // computed после инжекта настоящего input.css.
    use crate::ui_components::AudioButtons;

    let wrapper = create_wrapper();
    mount_to_wrapper(&wrapper, || {
        view! {
            <AudioButtons
                text="ねこ"
                audio_path=Some("phrases/audio/test.opus".to_string())
                test_id="ab-pin"
            />
        }
        .into_any()
    });
    tick().await;
    crate::test_support::inject_app_stylesheet();

    let btn = wrapper
        .query_selector(".audio-btn")
        .unwrap()
        .expect("AudioButtons must render its button");
    let style = web_sys::window()
        .expect("window")
        .get_computed_style(&btn)
        .expect("computed style resolves")
        .expect("style exists");
    assert_eq!(
        style
            .get_property_value("border-top-width")
            .unwrap_or_default(),
        "1px",
        ".audio-btn must carry a 1px frame",
    );
    assert_eq!(
        style
            .get_property_value("border-top-style")
            .unwrap_or_default(),
        "solid",
        ".audio-btn frame must be solid",
    );
}

#[wasm_bindgen_test]
async fn button_small_size_adds_class() {
    let wrapper = create_wrapper();
    mount_to_wrapper(&wrapper, || {
        view! { <Button variant=ButtonVariant::Default size=ButtonSize::Small>"S"</Button> }
            .into_any()
    });
    tick().await;

    let el = wrapper.query_selector("button.btn").unwrap().unwrap();
    let class = el.get_attribute("class").unwrap_or_default();
    assert!(class.contains("btn-sm"), "got: {class}");
}

#[wasm_bindgen_test]
async fn button_disabled_attribute() {
    let wrapper = create_wrapper();
    mount_to_wrapper(&wrapper, || {
        view! { <Button variant=ButtonVariant::Default disabled=true>"Disabled"</Button> }
            .into_any()
    });
    tick().await;

    let el = wrapper
        .query_selector("button.btn")
        .unwrap()
        .unwrap()
        .unchecked_into::<web_sys::HtmlButtonElement>();
    assert!(el.disabled(), "button must be disabled");
}

#[wasm_bindgen_test]
async fn button_loading_shows_spinner_and_disables() {
    let wrapper = create_wrapper();
    mount_to_wrapper(&wrapper, || {
        view! { <Button variant=ButtonVariant::Default loading=true>"Loading"</Button> }.into_any()
    });
    tick().await;

    let spinner = wrapper.query_selector(".btn-spinner");
    assert!(
        spinner.is_ok_and(|e| e.is_some()),
        "spinner must be present when loading"
    );

    let el = wrapper
        .query_selector("button.btn")
        .unwrap()
        .unwrap()
        .unchecked_into::<web_sys::HtmlButtonElement>();
    assert!(el.disabled(), "loading button must be disabled");
}

#[wasm_bindgen_test]
async fn button_renders_children() {
    let wrapper = create_wrapper();
    mount_to_wrapper(&wrapper, || {
        view! { <Button variant=ButtonVariant::Default>"Submit Form"</Button> }.into_any()
    });
    tick().await;

    let text = wrapper
        .query_selector("button.btn")
        .unwrap()
        .unwrap()
        .text_content()
        .unwrap();
    assert!(text.contains("Submit Form"), "got: {text}");
}

#[wasm_bindgen_test]
async fn button_test_id_set() {
    let wrapper = create_wrapper();
    mount_to_wrapper(&wrapper, || {
        view! { <Button variant=ButtonVariant::Default test_id="submit-btn">"OK"</Button> }
            .into_any()
    });
    tick().await;

    let el = wrapper.query_selector("[data-testid=\"submit-btn\"]");
    assert!(
        el.is_ok_and(|e| e.is_some()),
        "button must be findable by test_id"
    );
}

#[wasm_bindgen_test]
async fn button_default_type_is_button() {
    let wrapper = create_wrapper();
    mount_to_wrapper(&wrapper, || {
        view! { <Button variant=ButtonVariant::Default>"OK"</Button> }.into_any()
    });
    tick().await;

    let el = wrapper
        .query_selector("button.btn")
        .unwrap()
        .unwrap()
        .unchecked_into::<web_sys::HtmlButtonElement>();
    assert_eq!(el.type_(), "button", "default button type must be 'button'");
}

// ═══════════════════════════════════════════════════════════════════════
// Checkbox
// ═══════════════════════════════════════════════════════════════════════

#[wasm_bindgen_test]
async fn checkbox_checked_state() {
    let wrapper = create_wrapper();
    mount_to_wrapper(&wrapper, || {
        view! { <Checkbox checked=true test_id="cb1" /> }.into_any()
    });
    tick().await;

    let el = wrapper
        .query_selector("[data-testid=\"cb1\"] input[type=\"checkbox\"]")
        .unwrap()
        .unwrap()
        .unchecked_into::<web_sys::HtmlInputElement>();
    assert!(el.checked(), "checkbox must be checked");
}

#[wasm_bindgen_test]
async fn checkbox_unchecked_state() {
    let wrapper = create_wrapper();
    mount_to_wrapper(&wrapper, || {
        view! { <Checkbox checked=false test_id="cb2" /> }.into_any()
    });
    tick().await;

    let el = wrapper
        .query_selector("[data-testid=\"cb2\"] input[type=\"checkbox\"]")
        .unwrap()
        .unwrap()
        .unchecked_into::<web_sys::HtmlInputElement>();
    assert!(!el.checked(), "checkbox must be unchecked");
}

#[wasm_bindgen_test]
async fn checkbox_disabled_state() {
    let wrapper = create_wrapper();
    mount_to_wrapper(&wrapper, || {
        view! { <Checkbox checked=false disabled=true test_id="cb3" /> }.into_any()
    });
    tick().await;

    let el = wrapper
        .query_selector("[data-testid=\"cb3\"] input[type=\"checkbox\"]")
        .unwrap()
        .unwrap()
        .unchecked_into::<web_sys::HtmlInputElement>();
    assert!(el.disabled(), "checkbox must be disabled");
}

#[wasm_bindgen_test]
async fn checkbox_renders_sr_only_label() {
    let wrapper = create_wrapper();
    mount_to_wrapper(&wrapper, || {
        view! { <Checkbox checked=false label="Accept terms" test_id="cb4" /> }.into_any()
    });
    tick().await;

    let el = wrapper
        .query_selector("[data-testid=\"cb4\"] .sr-only")
        .unwrap()
        .unwrap();
    let text = el.text_content().unwrap();
    assert!(
        text.contains("Accept terms"),
        "sr-only label must contain text; got: {text}"
    );
}

// ═══════════════════════════════════════════════════════════════════════
// Card
// ═══════════════════════════════════════════════════════════════════════

#[wasm_bindgen_test]
async fn card_renders_children() {
    let wrapper = create_wrapper();
    mount_to_wrapper(&wrapper, || {
        view! {
            <Card test_id="card1">
                <p>"Content inside card"</p>
            </Card>
        }
        .into_any()
    });
    tick().await;

    let text = wrapper
        .query_selector("[data-testid=\"card1\"]")
        .unwrap()
        .unwrap()
        .text_content()
        .unwrap();
    assert!(text.contains("Content inside card"), "got: {text}");
}

#[wasm_bindgen_test]
async fn card_shadow_adds_class() {
    let wrapper = create_wrapper();
    mount_to_wrapper(&wrapper, || {
        view! { <Card shadow=true test_id="card2">"Shadow"</Card> }.into_any()
    });
    tick().await;

    let el = wrapper
        .query_selector("[data-testid=\"card2\"]")
        .unwrap()
        .unwrap();
    let class = el.get_attribute("class").unwrap_or_default();
    assert!(class.contains("card-shadow"), "got: {class}");
}

#[wasm_bindgen_test]
async fn card_borderless_adds_class() {
    let wrapper = create_wrapper();
    mount_to_wrapper(&wrapper, || {
        view! { <Card borderless=true test_id="card3">"No border"</Card> }.into_any()
    });
    tick().await;

    let el = wrapper
        .query_selector("[data-testid=\"card3\"]")
        .unwrap()
        .unwrap();
    let class = el.get_attribute("class").unwrap_or_default();
    assert!(class.contains("border-none"), "got: {class}");
}

// ═══════════════════════════════════════════════════════════════════════
// Divider
// ═══════════════════════════════════════════════════════════════════════

#[wasm_bindgen_test]
async fn divider_single_variant_class() {
    let wrapper = create_wrapper();
    mount_to_wrapper(&wrapper, || {
        view! { <Divider variant=DividerVariant::Single test_id="d1" /> }.into_any()
    });
    tick().await;

    let el = wrapper
        .query_selector("[data-testid=\"d1\"]")
        .unwrap()
        .unwrap();
    let class = el.get_attribute("class").unwrap_or_default();
    assert!(class.contains("divider"), "got: {class}");
}

#[wasm_bindgen_test]
async fn divider_double_variant_class() {
    let wrapper = create_wrapper();
    mount_to_wrapper(&wrapper, || {
        view! { <Divider variant=DividerVariant::Double test_id="d2" /> }.into_any()
    });
    tick().await;

    let el = wrapper
        .query_selector("[data-testid=\"d2\"]")
        .unwrap()
        .unwrap();
    let class = el.get_attribute("class").unwrap_or_default();
    assert!(class.contains("divider-double"), "got: {class}");
}

// ═══════════════════════════════════════════════════════════════════════
// Avatar
// ═══════════════════════════════════════════════════════════════════════

#[wasm_bindgen_test]
async fn avatar_default_size_class() {
    let wrapper = create_wrapper();
    mount_to_wrapper(&wrapper, || {
        view! { <Avatar size=AvatarSize::Default initials="JT" test_id="av1" /> }.into_any()
    });
    tick().await;

    let el = wrapper
        .query_selector("[data-testid=\"av1\"]")
        .unwrap()
        .unwrap();
    let class = el.get_attribute("class").unwrap_or_default();
    assert!(class.contains("avatar"), "got: {class}");
}

#[wasm_bindgen_test]
async fn avatar_small_size_class() {
    let wrapper = create_wrapper();
    mount_to_wrapper(&wrapper, || {
        view! { <Avatar size=AvatarSize::Small initials="JT" test_id="av2" /> }.into_any()
    });
    tick().await;

    let el = wrapper
        .query_selector("[data-testid=\"av2\"]")
        .unwrap()
        .unwrap();
    let class = el.get_attribute("class").unwrap_or_default();
    assert!(class.contains("avatar-sm"), "got: {class}");
}

#[wasm_bindgen_test]
async fn avatar_renders_initials() {
    let wrapper = create_wrapper();
    mount_to_wrapper(&wrapper, || {
        view! { <Avatar size=AvatarSize::Default initials="JT" test_id="av3" /> }.into_any()
    });
    tick().await;

    let text = wrapper
        .query_selector("[data-testid=\"av3\"]")
        .unwrap()
        .unwrap()
        .text_content()
        .unwrap();
    assert!(text.contains("JT"), "got: {text}");
}

// ═══════════════════════════════════════════════════════════════════════
// FilterTag
// ═══════════════════════════════════════════════════════════════════════

#[wasm_bindgen_test]
async fn filter_tag_active_is_filled() {
    let wrapper = create_wrapper();
    mount_to_wrapper(&wrapper, || {
        view! {
            <FilterTag
                label="N5".to_string()
                is_active=Signal::from(true)
                on_click=Callback::new(|_ev: leptos::ev::MouseEvent| {})
                test_id="ft1"
            />
        }
        .into_any()
    });
    tick().await;

    let el = wrapper
        .query_selector("[data-testid=\"ft1\"]")
        .unwrap()
        .unwrap();
    let class = el.get_attribute("class").unwrap_or_default();
    assert!(
        class.contains("tag-filled"),
        "active FilterTag must be filled; got: {class}"
    );
}

#[wasm_bindgen_test]
async fn filter_tag_inactive_is_default() {
    let wrapper = create_wrapper();
    mount_to_wrapper(&wrapper, || {
        view! {
            <FilterTag
                label="N4".to_string()
                is_active=Signal::from(false)
                on_click=Callback::new(|_ev: leptos::ev::MouseEvent| {})
                test_id="ft2"
            />
        }
        .into_any()
    });
    tick().await;

    let el = wrapper
        .query_selector("[data-testid=\"ft2\"]")
        .unwrap()
        .unwrap();
    let class = el.get_attribute("class").unwrap_or_default();
    assert!(
        !class.contains("tag-filled"),
        "inactive FilterTag must not be filled; got: {class}"
    );
}

#[wasm_bindgen_test]
async fn filter_tag_renders_as_button() {
    let wrapper = create_wrapper();
    mount_to_wrapper(&wrapper, || {
        view! {
            <FilterTag
                label="N3".to_string()
                is_active=Signal::from(false)
                on_click=Callback::new(|_ev: leptos::ev::MouseEvent| {})
                test_id="ft3"
            />
        }
        .into_any()
    });
    tick().await;

    let button = wrapper.query_selector("button[data-testid=\"ft3\"]");
    assert!(
        button.is_ok_and(|e| e.is_some()),
        "FilterTag must render as <button> because it has on_click"
    );
}

// ═══════════════════════════════════════════════════════════════════════
// DeleteButton
// ═══════════════════════════════════════════════════════════════════════

#[wasm_bindgen_test]
async fn delete_button_renders_svg() {
    let wrapper = create_wrapper();
    mount_to_wrapper(&wrapper, || {
        view! { <DeleteButton on_click=Callback::new(|_| {}) test_id="del1" /> }.into_any()
    });
    tick().await;

    let svg = wrapper.query_selector("[data-testid=\"del1\"] svg");
    assert!(
        svg.is_ok_and(|e| e.is_some()),
        "DeleteButton must render an SVG icon"
    );
}

#[wasm_bindgen_test]
async fn delete_button_has_danger_class() {
    let wrapper = create_wrapper();
    mount_to_wrapper(&wrapper, || {
        view! { <DeleteButton on_click=Callback::new(|_| {}) test_id="del2" /> }.into_any()
    });
    tick().await;

    let el = wrapper
        .query_selector("[data-testid=\"del2\"]")
        .unwrap()
        .unwrap();
    let class = el.get_attribute("class").unwrap_or_default();
    assert!(
        class.contains("icon-btn-danger"),
        "DeleteButton must have danger class; got: {class}"
    );
}

// ═══════════════════════════════════════════════════════════════════════
// FavoriteButton
// ═══════════════════════════════════════════════════════════════════════

#[wasm_bindgen_test]
async fn favorite_not_favorite_shows_outline_path() {
    let wrapper = create_wrapper();
    mount_to_wrapper(&wrapper, || {
        view! {
            <FavoriteButton
                is_favorite=Signal::from(false)
                on_click=Callback::new(|_| {})
                test_id="fav1"
            />
        }
        .into_any()
    });
    tick().await;

    let html = wrapper
        .query_selector("[data-testid=\"fav1\"]")
        .unwrap()
        .unwrap()
        .inner_html();
    assert!(
        html.contains("fill=\"none\""),
        "not-favorite must have outline path (fill=none); got: {html}"
    );
}

#[wasm_bindgen_test]
async fn favorite_is_favorite_shows_filled_path() {
    let wrapper = create_wrapper();
    mount_to_wrapper(&wrapper, || {
        view! {
            <FavoriteButton
                is_favorite=Signal::from(true)
                on_click=Callback::new(|_| {})
                test_id="fav2"
            />
        }
        .into_any()
    });
    tick().await;

    let html = wrapper
        .query_selector("[data-testid=\"fav2\"]")
        .unwrap()
        .unwrap()
        .inner_html();
    assert!(
        html.contains("fill=\"currentColor\""),
        "favorite must have filled path (fill=currentColor); got: {html}"
    );
}

#[wasm_bindgen_test]
async fn favorite_pending_shows_spinner_and_disables() {
    let wrapper = create_wrapper();
    mount_to_wrapper(&wrapper, || {
        view! {
            <FavoriteButton
                is_favorite=Signal::from(false)
                on_click=Callback::new(|_| {})
                pending=true
                test_id="fav3"
            />
        }
        .into_any()
    });
    tick().await;

    let spinner = wrapper.query_selector("[data-testid=\"fav3\"] .spinner");
    assert!(
        spinner.is_ok_and(|e| e.is_some()),
        "pending FavoriteButton must show spinner"
    );

    let el = wrapper
        .query_selector("[data-testid=\"fav3\"]")
        .unwrap()
        .unwrap()
        .unchecked_into::<web_sys::HtmlButtonElement>();
    assert!(el.disabled(), "pending FavoriteButton must be disabled");
}

// ═══════════════════════════════════════════════════════════════════════
// Logo
// ═══════════════════════════════════════════════════════════════════════

#[wasm_bindgen_test]
async fn logo_renders_img_element() {
    let wrapper = create_wrapper();
    mount_to_wrapper(&wrapper, || {
        view! { <Logo size=LogoSize::Md test_id="logo1" /> }.into_any()
    });
    tick().await;

    let img = wrapper
        .query_selector("[data-testid=\"logo1\"]")
        .unwrap()
        .unwrap()
        .unchecked_into::<web_sys::HtmlImageElement>();
    assert!(
        img.get_attribute("src")
            .unwrap_or_default()
            .contains("logo"),
        "Logo src must contain 'logo'; got: {:?}",
        img.get_attribute("src")
    );
}

#[wasm_bindgen_test]
async fn logo_sm_dimensions() {
    let wrapper = create_wrapper();
    mount_to_wrapper(&wrapper, || {
        view! { <Logo size=LogoSize::Sm test_id="logo2" /> }.into_any()
    });
    tick().await;

    let img = wrapper
        .query_selector("[data-testid=\"logo2\"]")
        .unwrap()
        .unwrap()
        .unchecked_into::<web_sys::HtmlImageElement>();
    assert_eq!(img.width(), 32, "Sm logo width must be 32");
    assert_eq!(img.height(), 32, "Sm logo height must be 32");
}

// ═══════════════════════════════════════════════════════════════════════
// MultiLineChart legend (uwuwu#2648)
// ═══════════════════════════════════════════════════════════════════════

/// A single-line chart labels itself in the card title: the legend
/// row must not render (it would repeat the one series name).
#[wasm_bindgen_test]
async fn multi_line_chart_single_line_hides_legend() {
    let wrapper = create_wrapper();
    mount_to_wrapper(&wrapper, || {
        view! {
            <MultiLineChart
                lines=Signal::from(vec![ChartLine {
                    data: vec![("a".to_string(), 1.0), ("b".to_string(), 2.0)],
                    color: "#000000".to_string(),
                    label: "LEGENDONE".to_string(),
                }])
                width=400
                height=200
            />
        }
        .into_any()
    });
    tick().await;

    let text = wrapper.text_content().unwrap_or_default();
    assert!(
        !text.contains("LEGENDONE"),
        "single-line chart must not render a legend; got: {text}"
    );
}

/// Two lines need disambiguation: both series names render in the
/// legend (the activity chart shape).
#[wasm_bindgen_test]
async fn multi_line_chart_two_lines_shows_legend() {
    let wrapper = create_wrapper();
    mount_to_wrapper(&wrapper, || {
        view! {
            <MultiLineChart
                lines=Signal::from(vec![
                    ChartLine {
                        data: vec![("a".to_string(), 1.0), ("b".to_string(), 2.0)],
                        color: "#000000".to_string(),
                        label: "LEGENDONE".to_string(),
                    },
                    ChartLine {
                        data: vec![("a".to_string(), 3.0), ("b".to_string(), 1.0)],
                        color: "#111111".to_string(),
                        label: "LEGENDTWO".to_string(),
                    },
                ])
                width=400
                height=200
            />
        }
        .into_any()
    });
    tick().await;

    let text = wrapper.text_content().unwrap_or_default();
    assert!(
        text.contains("LEGENDONE"),
        "first series must be in the legend; got: {text}"
    );
    assert!(
        text.contains("LEGENDTWO"),
        "second series must be in the legend; got: {text}"
    );
}

// ═══════════════════════════════════════════════════════════════════════
// #2647 phase-2 design system pins
// ═══════════════════════════════════════════════════════════════════════

fn computed_style(el: &web_sys::Element) -> web_sys::CssStyleDeclaration {
    web_sys::window()
        .expect("window in browser test")
        .get_computed_style(el)
        .expect("getComputedStyle resolves")
        .expect("element has a computed style")
}

fn root_token_rgb(token: &str) -> String {
    let root = web_sys::window()
        .expect("window")
        .document()
        .expect("document")
        .document_element()
        .expect("html element");
    let value = computed_style(&root)
        .get_property_value(token)
        .unwrap_or_default();
    let hex = value.trim().trim_start_matches('#');
    assert!(hex.len() >= 6, "token {token}: {value:?}");
    let channels = [0, 2, 4].map(|i| u8::from_str_radix(&hex[i..i + 2], 16).expect("hex channel"));
    format!("rgb({}, {}, {})", channels[0], channels[1], channels[2])
}

#[wasm_bindgen_test]
async fn disclosure_chevron_rotates_when_expanded() {
    // #2647 slice 8: one disclosure glyph — LuChevronDown rotates 180°
    // when the section is expanded.
    use leptos_icons::Icon;

    let wrapper = create_wrapper();
    let (set_expanded, get_expanded) = shared_cell::<RwSignal<bool>>();
    mount_to_wrapper(&wrapper, move || {
        let expanded = RwSignal::new(false);
        set_expanded.set(Some(expanded));
        view! {
            <div>
                <DisclosureChevron expanded=expanded />
                <div data-testid="ref-disclosure-chevron">
                    <Icon icon=icondata::LuChevronDown width="1em" height="1em" />
                </div>
            </div>
        }
        .into_any()
    });
    let expanded = get_expanded.get().expect("captured expanded signal");
    tick().await;

    let holder = wrapper
        .query_selector("span[aria-hidden=\"true\"]")
        .expect("query ok")
        .expect("disclosure glyph wrapper must render");
    let glyph_svg = holder
        .query_selector("svg")
        .expect("query ok")
        .expect("disclosure glyph must carry the chevron svg");
    let reference_svg = wrapper
        .query_selector("[data-testid=\"ref-disclosure-chevron\"] svg")
        .expect("query ok")
        .expect("reference LuChevronDown svg");
    assert_eq!(
        glyph_svg.inner_html(),
        reference_svg.inner_html(),
        "disclosure glyph must be the LuChevronDown icon"
    );
    let style = holder.get_attribute("style").unwrap_or_default();
    assert!(
        style.contains("rotate(0deg)"),
        "collapsed glyph must not rotate; got: {style}"
    );

    expanded.set(true);
    tick().await;
    let style = holder.get_attribute("style").unwrap_or_default();
    assert!(
        style.contains("rotate(180deg)"),
        "expanded glyph must rotate 180°; got: {style}"
    );
}

#[wasm_bindgen_test]
async fn button_error_variant_uses_error_token_frame_and_paper_ground() {
    // #2647 slice 2: the Error button contract is paper ground + a
    // 1px --error frame and label; the hover fill is the stylesheet's
    // :hover branch (not computable without a pointer).
    inject_app_stylesheet();
    let wrapper = create_wrapper();
    mount_to_wrapper(&wrapper, || {
        view! { <Button variant=ButtonVariant::Error>"Удалить"</Button> }.into_any()
    });
    tick().await;

    let el = wrapper
        .query_selector("button.btn")
        .expect("query ok")
        .expect("button renders");
    let style = computed_style(&el);
    assert_eq!(
        style
            .get_property_value("border-top-width")
            .unwrap_or_default()
            .trim(),
        "1px",
        "Error button frame must be 1px"
    );
    assert_eq!(
        style
            .get_property_value("border-top-color")
            .unwrap_or_default()
            .trim(),
        root_token_rgb("--error"),
        "Error button frame must use the --error token"
    );
    assert_eq!(
        style.get_property_value("color").unwrap_or_default().trim(),
        root_token_rgb("--error"),
        "Error button label must use the --error token"
    );
    assert_eq!(
        style
            .get_property_value("background-color")
            .unwrap_or_default()
            .trim(),
        root_token_rgb("--bg-paper"),
        "Error button ground must be paper"
    );
}

#[wasm_bindgen_test]
async fn service_description_uses_body_sans_not_serif_italic() {
    // #2647 slice 10: Russian service text (.word-translations-desc) is
    // the Noto Sans body voice, upright — including inside the lesson
    // answer override (.lesson-answer .word-translations-desc).
    inject_app_stylesheet();
    let wrapper = create_wrapper();
    mount_to_wrapper(&wrapper, || {
        view! {
            <div>
                <div class="lesson-answer">
                    <WordTranslations
                        translations=Signal::derive(|| vec!["значение".to_string()])
                        description=Signal::derive(|| Some("служебное описание".to_string()))
                        test_id="wt-font-lesson"
                    />
                </div>
                <WordTranslations
                    translations=Signal::derive(|| vec!["значение".to_string()])
                    description=Signal::derive(|| Some("служебное описание".to_string()))
                    test_id="wt-font-page"
                />
            </div>
        }
        .into_any()
    });
    tick().await;

    for test_id in ["wt-font-lesson", "wt-font-page"] {
        let desc = wrapper
            .query_selector(&format!(
                "[data-testid=\"{test_id}\"] .word-translations-desc"
            ))
            .expect("query ok")
            .unwrap_or_else(|| panic!("{test_id}: description block must render"));
        let style = computed_style(&desc);
        let family = style.get_property_value("font-family").unwrap_or_default();
        assert!(
            family.contains("Noto Sans") && !family.contains("Cormorant"),
            "{test_id}: service text must use the body sans family; got: {family}"
        );
        assert_eq!(
            style
                .get_property_value("font-style")
                .unwrap_or_default()
                .trim(),
            "normal",
            "{test_id}: service text must not be italic"
        );
    }
}
