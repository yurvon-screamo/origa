//! Feedback modal (issue #414, ADR-055; reasons uwuwu#1800): the single form
//! every entry point opens. Shows the captured subject, collects quick
//! reasons and/or a user comment, and submits through the
//! [`FeedbackContext`] transport.
//!
//! States: `Idle` → `Sending` (closing blocked) → `Success` (auto-close) |
//! `Error` (retry, draft preserved) | `Unavailable` (info: compiled-out DSN).

use leptos::prelude::*;
use leptos::task::spawn_local;

use crate::feedback::context::FeedbackDraft;
use crate::feedback::{
    FEEDBACK_MESSAGE_MAX_CHARS, FeedbackContext, FeedbackReason, FeedbackReport,
    FeedbackSubmitError,
};
use crate::i18n::use_i18n;
use crate::store::connectivity::ConnectivityStore;

use super::{Button, ButtonVariant, Input, Modal};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum FormState {
    Idle,
    Sending,
    Success,
    Error,
    /// DSN compiled out (dev/e2e build) — informational, not an error.
    Unavailable,
}

/// One quick-reason row (uwuwu#1800, US-3): a local `<label>` with a visible
/// label, not the shared `Checkbox` — its input is `display: none` and
/// its label `.sr-only`, both violating this form's visible-label and
/// keyboard-focus requirements.
#[component]
fn FeedbackReasonRow(
    reason: FeedbackReason,
    #[prop(into)] label: Signal<String>,
    #[prop(into)] checked: Signal<bool>,
    #[prop(into)] disabled: Signal<bool>,
    #[prop(into)] test_id: Signal<String>,
    on_toggle: Callback<FeedbackReason>,
) -> impl IntoView {
    view! {
        <label class="feedback-reason" data-testid=move || test_id.get()>
            <input
                type="checkbox"
                class="feedback-reason__input"
                checked=move || checked.get()
                disabled=move || disabled.get()
                on:change=move |_| {
                    on_toggle.run(reason);
                }
            />
            <span class="checkbox-box" aria-hidden="true"></span>
            <span class="feedback-reason__label">{move || label.get()}</span>
        </label>
    }
}

/// Quick-reason group (uwuwu#1800, US-3): the fieldset with the three
/// multiselect rows. Extracted from `FeedbackModal` together with the form
/// body so the modal keeps the smells gate clean (measured cognitive 18;
/// the gate threshold 20 in `qlty.toml` applies to `smells.function_complexity`,
/// not to the raw metric — re-run `qlty metrics` after touching this file,
/// view nesting counts fast); the rows stay dumb leaves
/// (`FeedbackReasonRow`).
#[component]
fn FeedbackReasonGroup(
    reasons: RwSignal<Vec<FeedbackReason>>,
    #[prop(into)] sending: Signal<bool>,
    on_toggle: Callback<FeedbackReason>,
) -> impl IntoView {
    let i18n = use_i18n();
    // No required marker: the pair "reason or text" is required as a whole,
    // not either part alone.
    view! {
        <fieldset class="feedback-reasons" data-testid="feedback-reasons">
            <legend class="feedback-label">
                {move || i18n.get_keys().feedback().message_label().inner().to_string() }
            </legend>
            <FeedbackReasonRow
                reason=FeedbackReason::Typo
                label=Signal::derive(move || {
                    i18n.get_keys().feedback().reason_typo().inner().to_string()
                })
                checked=Signal::derive(move || reasons.get().contains(&FeedbackReason::Typo))
                disabled=sending
                test_id=Signal::derive(|| "feedback-reason-typo".to_string())
                on_toggle=on_toggle
            />
            <FeedbackReasonRow
                reason=FeedbackReason::Translation
                label=Signal::derive(move || {
                    i18n.get_keys().feedback().reason_translation().inner().to_string()
                })
                checked=Signal::derive(move || reasons.get().contains(&FeedbackReason::Translation))
                disabled=sending
                test_id=Signal::derive(|| "feedback-reason-translation".to_string())
                on_toggle=on_toggle
            />
            <FeedbackReasonRow
                reason=FeedbackReason::NoAudio
                label=Signal::derive(move || {
                    i18n.get_keys().feedback().reason_no_audio().inner().to_string()
                })
                checked=Signal::derive(move || reasons.get().contains(&FeedbackReason::NoAudio))
                disabled=sending
                test_id=Signal::derive(|| "feedback-reason-noaudio".to_string())
                on_toggle=on_toggle
            />
        </fieldset>
    }
}

/// The form fields (uwuwu#1800): subject plate, quick reasons and the
/// comment. Extracted from `FeedbackModal` so the modal keeps its
/// complexity budget — the nesting of the form view lives here. Status
/// hints and the action row live in [`FeedbackFormFooter`] (pinned
/// outside the scroll body, uwuwu#1873); the gating signals are computed
/// once in the parent and passed down, never duplicated here.
#[component]
fn FeedbackFormBody(
    draft: RwSignal<Option<FeedbackDraft>>,
    message: RwSignal<String>,
    reasons: RwSignal<Vec<FeedbackReason>>,
    state: RwSignal<FormState>,
) -> impl IntoView {
    let i18n = use_i18n();

    let toggle_reason = Callback::new(move |reason: FeedbackReason| {
        reasons.update(|picked| {
            if let Some(pos) = picked.iter().position(|r| *r == reason) {
                picked.remove(pos);
            } else {
                picked.push(reason);
            }
        });
    });

    view! {
        <div class="feedback-form" data-testid="feedback-form">
            <Show when=move || draft.get().is_some_and(|d| !d.subject.surface.is_empty())>
                <div class="feedback-subject" data-testid="feedback-subject">
                    <div class="feedback-subject__surface font-serif">
                        {move || draft.get().map(|d| d.subject.surface.clone()).unwrap_or_default()}
                    </div>
                    <Show when=move || draft.get().is_some_and(|d| d.subject.reading.as_deref().is_some_and(|r| !r.is_empty()))>
                        <div class="feedback-subject__reading">
                            {move || draft.get().and_then(|d| d.subject.reading).unwrap_or_default()}
                        </div>
                    </Show>
                    <Show when=move || draft.get().is_some_and(|d| d.subject.context_line.as_deref().is_some_and(|l| !l.is_empty()))>
                        <div class="feedback-subject__context">
                            {move || draft.get().and_then(|d| d.subject.context_line).unwrap_or_default()}
                        </div>
                    </Show>
                </div>
            </Show>

            <FeedbackReasonGroup
                reasons=reasons
                sending=Signal::derive(move || state.get() == FormState::Sending)
                on_toggle=toggle_reason
            />

            <label class="feedback-label" for="feedback-message">
                {move || i18n.get_keys().feedback().comment_label().inner().to_string() }
            </label>
            <Input
                value=message
                rows=Signal::derive(|| Some(4usize))
                maxlength=Signal::derive(|| Some(FEEDBACK_MESSAGE_MAX_CHARS))
                placeholder=Signal::derive(move || {
                    i18n.get_keys().feedback().message_placeholder().inner().to_string()
                })
                disabled=Signal::derive(move || state.get() == FormState::Sending)
                id=Signal::derive(|| "feedback-message".to_string())
                test_id=Signal::derive(|| "feedback-message-input".to_string())
                class=Signal::derive(|| "feedback-comment".to_string())
            />

        </div>
    }
}

/// Pinned footer (uwuwu#1873): status hints above the action row.
/// The gating signals are computed once in `FeedbackModal` and passed
/// in; this component only renders them. The parent gates the whole
/// footer by `state != Success`, so after a successful submit the
/// empty `.modal-footer` wrapper is hidden by the `:empty` rule.
#[component]
fn FeedbackFormFooter(
    state: RwSignal<FormState>,
    #[prop(into)] is_offline: Signal<bool>,
    #[prop(into)] has_content: Signal<bool>,
    #[prop(into)] can_submit: Signal<bool>,
    #[prop(into)] block_close: Signal<bool>,
    on_close: Callback<()>,
    on_submit: Callback<()>,
) -> impl IntoView {
    let i18n = use_i18n();

    view! {
        <>
                <Show when=move || is_offline.get()>
                    <div class="feedback-offline-hint" data-testid="feedback-offline-hint">
                        {move || i18n.get_keys().feedback().offline_hint().inner().to_string()}
                    </div>
                </Show>

                <Show when=move || state.get() == FormState::Unavailable>
                    <div class="feedback-info" data-testid="feedback-unavailable" role="status">
                        {move || i18n.get_keys().feedback().release_only().inner().to_string()}
                    </div>
                </Show>
                <Show when=move || state.get() == FormState::Error>
                    <div class="feedback-error" data-testid="feedback-error" role="alert">
                        {move || i18n.get_keys().feedback().submit_failed().inner().to_string()}
                    </div>
                </Show>

                <div class="feedback-actions">
                    <Button
                        variant=Signal::derive(|| ButtonVariant::Default)
                        on_click=Callback::new(move |ev: leptos::ev::MouseEvent| {
                            ev.stop_propagation();
                            on_close.run(());
                        })
                        disabled=block_close
                        test_id=Signal::derive(|| "feedback-cancel-btn".to_string())
                    >
                        {move || i18n.get_keys().feedback().cancel().inner().to_string()}
                    </Button>
                    <Show
                        when=move || state.get() == FormState::Error
                        fallback=move || view! {
                            <Button
                                variant=Signal::derive(|| ButtonVariant::Filled)
                                on_click=Callback::new(move |ev: leptos::ev::MouseEvent| {
                                    ev.stop_propagation();
                                    on_submit.run(());
                                })
                                disabled=Signal::derive(move || !can_submit.get())
                                loading=Signal::derive(move || state.get() == FormState::Sending)
                                test_id=Signal::derive(|| "feedback-submit-btn".to_string())
                            >
                                {move || i18n.get_keys().feedback().submit().inner().to_string()}
                            </Button>
                        }
                    >
                        <Button
                            variant=Signal::derive(|| ButtonVariant::Filled)
                            on_click=Callback::new(move |ev: leptos::ev::MouseEvent| {
                                ev.stop_propagation();
                                on_submit.run(());
                            })
                            disabled=Signal::derive(move || !has_content.get() || is_offline.get())
                            test_id=Signal::derive(|| "feedback-retry-btn".to_string())
                        >
                            {move || i18n.get_keys().feedback().retry().inner().to_string()}
                        </Button>
                    </Show>
                </div>
        </>
    }
}

/// Global feedback modal. Mount once (app shell) next to `ToastContainer`.
/// Opening is driven by `FeedbackContext.draft`, not by props.
#[component]
pub fn FeedbackModal() -> impl IntoView {
    let i18n = use_i18n();
    let feedback = use_context::<FeedbackContext>().expect("FeedbackContext not provided");

    let draft = feedback.draft;
    let is_open = RwSignal::new(false);
    let message = RwSignal::new(String::new());
    let reasons = RwSignal::new(Vec::<FeedbackReason>::new());
    let state = RwSignal::new(FormState::Idle);

    // Opening a draft (re)initializes the form: fresh reasons, fresh
    // textarea, fresh state.
    Effect::new(move |_| {
        if draft.get().is_some() {
            reasons.set(Vec::new());
            message.set(String::new());
            state.set(FormState::Idle);
            is_open.set(true);
        }
    });

    // Reset the stored error/retry state after the modal fully closed so the
    // next open starts clean (message itself is reset by the open effect).
    Effect::new(move |_| {
        if !is_open.get() && draft.get().is_none() {
            state.set(FormState::Idle);
        }
    });

    // Gating signals live here, once (uwuwu#1873): the pinned footer
    // renders from them, the form body only collects fields. The parent
    // reads ConnectivityStore (previously only the body did) and derives
    // has_content/can_submit from the fields it owns.
    let connectivity = use_context::<ConnectivityStore>();
    let is_offline =
        Signal::derive(move || connectivity.as_ref().is_some_and(|c| !c.is_online.get()));
    let has_content =
        Signal::derive(move || !reasons.get().is_empty() || !message.get().trim().is_empty());
    let feedback_for_gating = feedback.clone();
    let can_submit = Signal::derive(move || {
        state.get() == FormState::Idle
            && has_content.get()
            && !is_offline.get()
            && !feedback_for_gating.is_cooling_down()
    });

    let close = Callback::new(move |_: ()| {
        is_open.set(false);
        draft.set(None);
    });

    let submit = Callback::new(move |_: ()| {
        let Some(current_draft) = draft.get_untracked() else {
            return;
        };
        let text = message.get_untracked().trim().to_string();
        let picked = reasons.get_untracked();
        if text.is_empty() && picked.is_empty() {
            return;
        }

        state.set(FormState::Sending);
        let submit_fn = feedback.submit.clone();
        let feedback_for_cooldown = feedback.clone();
        // Dispose-сентинел сабмит-задачи (паттерн on_yes_know).
        let submit_disposed = StoredValue::new(());
        // Semantics (uwuwu#1800): the report is reassembled from the saved
        // draft at submit time — Retry after an error re-reads the current
        // reasons and message, so an edited draft sends the edited content.
        let report = FeedbackReport {
            category: current_draft.category,
            source: current_draft.source,
            subject: current_draft.subject.clone(),
            reasons: picked,
            message: text,
            environment: current_draft.environment.clone(),
        };

        // Unscoped with disposed guards (NOT scoped): scoping tied the
        // submit to the ambient owner and cancelled it under test mounts.
        // The Sentry submission is handed to the JS SDK before the first
        // await and completes regardless; guards fence the state reads
        // after EACH await (disposed-signal fix). In production the modal
        // is app-mounted, so the windows only exist under test mounts and
        // page-level remounts.
        spawn_local(async move {
            match (submit_fn)(&report).await {
                Ok(()) => {
                    if submit_disposed.is_disposed() {
                        return;
                    }
                    feedback_for_cooldown.note_submission();
                    state.set(FormState::Success);
                    // Auto-close after the check-draw animation had its time.
                    gloo_timers::future::TimeoutFuture::new(1500).await;
                    if submit_disposed.is_disposed() {
                        return;
                    }
                    if state.get_untracked() == FormState::Success {
                        close.run(());
                    }
                },
                Err(FeedbackSubmitError::SentryUnavailable) => {
                    state.set(FormState::Unavailable);
                },
                Err(FeedbackSubmitError::SubmitFailed(reason)) => {
                    tracing::error!(error = %reason, "Feedback submission failed");
                    state.set(FormState::Error);
                },
            }
        });
    });

    let block_close = Signal::derive(move || state.get() == FormState::Sending);

    let title = Signal::derive(move || i18n.get_keys().feedback().title().inner().to_string());

    view! {
        <Modal
            test_id=Signal::derive(|| "feedback-modal".to_string())
            is_open=is_open
            title=title
            block_close=block_close
            class=Signal::derive(|| "feedback-modal".to_string())
            footer=std::sync::Arc::new(move || {
                view! {
                    <Show when=move || state.get() != FormState::Success>
                        <FeedbackFormFooter
                            state=state
                            is_offline=is_offline
                            has_content=has_content
                            can_submit=can_submit
                            block_close=block_close
                            on_close=close
                            on_submit=submit
                        />
                    </Show>
                }
                .into_any()
            })
        >
            <Show
                when=move || state.get() == FormState::Success
                fallback=move || {
                    view! {
                        <FeedbackFormBody
                            draft=draft
                            message=message
                            reasons=reasons
                            state=state
                        />
                    }
                }
            >
                <div class="feedback-success" data-testid="feedback-success">
                    <svg
                        class="feedback-success__check"
                        width="48"
                        height="48"
                        viewBox="0 0 48 48"
                        fill="none"
                        stroke="currentColor"
                        stroke-width="2"
                        aria-hidden="true"
                    >
                        <path d="M10 25l10 10 18-20" />
                    </svg>
                    <div class="feedback-success__title font-serif">
                        {move || i18n.get_keys().feedback().sent().inner().to_string()}
                    </div>
                    <div class="feedback-success__note">
                        {move || i18n.get_keys().feedback().sent_note().inner().to_string()}
                    </div>
                </div>
            </Show>
        </Modal>
    }
}
