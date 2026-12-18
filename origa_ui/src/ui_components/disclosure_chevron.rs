use leptos::prelude::*;
use leptos_icons::Icon;

/// The one disclosure glyph (#2647 slice 8, review round 2): a
/// `LuChevronDown` that rotates 180° when expanded. Every expand/
/// collapse control renders this instead of a copied span literal or
/// a text triangle, so the pattern cannot drift by copy-paste.
#[component]
pub fn DisclosureChevron(
    #[prop(into)] expanded: Signal<bool>,
    #[prop(optional, into)] class: Signal<String>,
    #[prop(optional, into)] size: Signal<String>,
) -> impl IntoView {
    let icon_size = Signal::derive(move || {
        let value = size.get();
        if value.is_empty() {
            "1em".to_string()
        } else {
            value
        }
    });
    view! {
        <span
            class=move || format!("inline-flex transition-transform {}", class.get())
            style=move || if expanded.get() { "transform: rotate(180deg);" } else { "transform: rotate(0deg);" }
            aria-hidden="true"
        >
            <Icon
                icon=icondata::LuChevronDown
                width=icon_size
                height=icon_size
            />
        </span>
    }
}
