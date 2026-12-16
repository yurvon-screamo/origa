use leptos::prelude::*;

#[derive(Clone, Copy, PartialEq, Default, Debug)]
pub enum TagVariant {
    #[default]
    Default,
    Filled,
    Olive,
    Terracotta,
    // Design-system API (#2647 slice 5): colored variants stay for
    // clickable chips and FSRS status semantics; no production
    // consumer picks Sage today. The expectation is off only in the
    // wasm test build, whose component suite constructs the variant
    // (an unconditional expect is unfulfilled there).
    #[cfg_attr(
        not(all(target_arch = "wasm32", test)),
        expect(dead_code, reason = "design system API")
    )]
    Sage,
}

#[component]
pub fn Tag(
    #[prop(optional, into)] variant: Signal<TagVariant>,
    #[prop(optional, into)] class: Signal<String>,
    #[prop(optional)] on_click: Option<Callback<leptos::ev::MouseEvent>>,
    #[prop(optional, into)] test_id: Signal<String>,
    children: Children,
) -> impl IntoView {
    let variant_class = move || match variant.get() {
        TagVariant::Default => "",
        TagVariant::Filled => "tag-filled",
        TagVariant::Olive => "tag-olive",
        TagVariant::Terracotta => "tag-terracotta",
        TagVariant::Sage => "tag-sage",
    };

    let is_clickable = on_click.is_some();
    let interactive_class = if is_clickable {
        "tag-clickable anima-focus-ring"
    } else {
        ""
    };
    let full_class = move || {
        format!(
            "tag {} {} {}",
            variant_class(),
            interactive_class,
            class.get()
        )
    };

    let test_id_val = move || {
        let val = test_id.get();
        if val.is_empty() { None } else { Some(val) }
    };

    match on_click {
        Some(callback) => view! {
            <button
                class=full_class
                on:click=move |ev| callback.run(ev)
                data-testid=test_id_val
            >
                {children()}
            </button>
        }
        .into_any(),
        None => view! {
            <span class=full_class data-testid=test_id_val>
                {children()}
            </span>
        }
        .into_any(),
    }
}
