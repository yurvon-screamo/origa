//! Part of `modal.rs`, extracted without behavior change (uwuwu#3493).

use super::*;

#[component]
pub fn Modal(
    #[prop(optional)] is_open: RwSignal<bool>,
    #[prop(optional)] on_close: Option<Callback<leptos::ev::MouseEvent>>,
    #[prop(optional, into)] title: Signal<String>,
    #[prop(optional, into)] test_id: Signal<String>,
    /// When `true`, close paths (backdrop click, X, Escape) are ignored.
    /// Used by the feedback modal to protect an in-flight submission from
    /// being discarded mid-send.
    #[prop(optional, into, default = Signal::from(false))]
    block_close: Signal<bool>,
    /// Extra class for the modal box (additive, neutral for other callers;
    /// uwuwu#1800 uses it to scope the close-button axis fix).
    #[prop(optional, into)]
    class: Signal<String>,
    /// Pinned action bar rendered OUTSIDE the scrollable body (a sibling
    /// of `.modal-body`, inside `.modal-content`), по образцу Drawer.
    /// Use for Cancel/Submit rows that must stay reachable while long
    /// content scrolls. An inner `Show` that renders nothing leaves the
    /// wrapper empty, and `.modal-footer:empty` hides it entirely.
    #[prop(optional)]
    footer: Option<ChildrenFn>,
    children: ChildrenFn,
) -> impl IntoView {
    let children = StoredValue::new(children);
    let footer = StoredValue::new(footer);

    track_visual_viewport_while_open(is_open);
    let is_closing = RwSignal::new(false);
    let on_close_clone = on_close;

    let test_id_val = move || {
        let val = test_id.get();
        if val.is_empty() { None } else { Some(val) }
    };

    let test_id_close = move || {
        let val = test_id.get();
        if val.is_empty() {
            None
        } else {
            Some(format!("{}-close", val))
        }
    };

    let test_id_backdrop = move || {
        let val = test_id.get();
        if val.is_empty() {
            None
        } else {
            Some(format!("{}-backdrop", val))
        }
    };

    let close_modal_anim = move |ev: leptos::ev::MouseEvent| {
        if block_close.get() {
            return;
        }
        is_closing.set(true);
        let is_open_clone = is_open;
        let on_close_inner = on_close_clone;
        let ev_clone = ev.clone();
        spawn_local_scoped_with_cancellation(async move {
            gloo_timers::future::TimeoutFuture::new(250).await;
            is_open_clone.set(false);
            is_closing.set(false);
            if let Some(on_close) = on_close_inner {
                on_close.run(ev_clone);
            }
        });
    };

    let cleanup = use_event_listener(
        document(),
        leptos::ev::keydown,
        move |ev: leptos::ev::KeyboardEvent| {
            if crate::utils::event_string_field(ev.as_ref(), "key") == "Escape" {
                if block_close.get() {
                    return;
                }
                is_closing.set(true);
                let is_open_clone = is_open;
                let on_close_inner = on_close_clone;
                spawn_local_scoped_with_cancellation(async move {
                    gloo_timers::future::TimeoutFuture::new(250).await;
                    is_open_clone.set(false);
                    is_closing.set(false);
                    if let Some(on_close) = on_close_inner {
                        if let Ok(ev) = leptos::ev::MouseEvent::new("click") {
                            on_close.run(ev);
                        }
                    }
                });
            }
        },
    );
    on_cleanup(move || drop(cleanup));

    let backdrop_class = move || {
        if is_closing.get() {
            "modal-backdrop anima-backdrop-exit"
        } else {
            "modal-backdrop anima-backdrop-enter"
        }
    };

    let modal_class = move || {
        let base = if is_closing.get() {
            "modal-content anima-modal-exit"
        } else {
            "modal-content anima-modal-enter"
        };
        let extra = class.get();
        if extra.trim().is_empty() {
            base.to_string()
        } else {
            format!("{base} {}", extra.trim())
        }
    };

    view! {
        <Show when=move || is_open.get()>
            <>
                <div
                    class=backdrop_class
                    on:click=close_modal_anim
                    data-testid=test_id_backdrop
                ></div>
                <div class=modal_class data-testid=test_id_val>
                    <div class="modal-header">
                        <div>
                            <h3 class="drawer-header">{move || title.get()}</h3>
                        </div>
                        <button
                            on:click=close_modal_anim
                            class="modal-close-btn"
                            data-testid=test_id_close
                        >
                            <svg width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5">
                                <path d="M18 6L6 18M6 6l12 12" />
                            </svg>
                        </button>
                    </div>
                    <div class="modal-body">
                        {move || children.with_value(|c| c())}
                    </div>
                    {move || {
                        footer.with_value(|f| {
                            f.as_ref().map(|c| {
                                view! {
                                    <div class="modal-footer">
                                        {c()}
                                    </div>
                                }
                                .into_any()
                            })
                        })
                    }}
                </div>
            </>
        </Show>
    }
}
