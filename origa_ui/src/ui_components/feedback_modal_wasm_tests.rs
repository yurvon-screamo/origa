//! WASM render tests for the feedback modal (`FeedbackModal`, issue #414).
//!
//! Run locally:
//! ```bash
//! wasm-pack test --headless --chrome origa_ui --features csr -- feedback_modal_wasm_tests
//! ```
//!
//! The modal is driven entirely by `FeedbackContext.draft` — tests provide
//! the context with a fake transport, open a draft, and assert the rendered
//! states. Connectivity is provided through the real `ConnectivityStore`
//! (online by default in a browser test).

#![cfg(all(target_arch = "wasm32", test))]

use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use leptos::prelude::*;
use leptos::task::tick;
use wasm_bindgen::JsCast;
use wasm_bindgen_test::*;

use crate::feedback::sink::{FeedbackSink, sink_to_fn};
use crate::feedback::{
    FeedbackCategory, FeedbackContext, FeedbackReason, FeedbackReport, FeedbackSource,
    FeedbackSubject, FeedbackSubmitError,
};
use crate::store::connectivity::ConnectivityStore;
use crate::test_support::{create_wrapper, mount_to_wrapper, provide_i18n};
use crate::ui_components::FeedbackModal;

wasm_bindgen_test_configure!(run_in_browser);

/// Fake transport: records submissions, returns the programmed outcome.
struct FakeSink {
    calls: Arc<AtomicUsize>,
    reports: Arc<Mutex<Vec<FeedbackReport>>>,
    outcome: Result<(), FeedbackSubmitError>,
}

impl FeedbackSink for FakeSink {
    async fn submit(&self, report: &FeedbackReport) -> Result<(), FeedbackSubmitError> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        if let Ok(mut guard) = self.reports.lock() {
            guard.push(report.clone());
        }
        self.outcome.clone()
    }
}

struct Harness {
    ctx: FeedbackContext,
    calls: Arc<AtomicUsize>,
    reports: Arc<Mutex<Vec<FeedbackReport>>>,
}

fn harness(outcome: Result<(), FeedbackSubmitError>) -> Harness {
    let calls = Arc::new(AtomicUsize::new(0));
    let reports = Arc::new(Mutex::new(Vec::new()));
    let sink = FakeSink {
        calls: Arc::clone(&calls),
        reports: Arc::clone(&reports),
        outcome,
    };
    Harness {
        ctx: FeedbackContext::with_submit(sink_to_fn(Arc::new(sink))),
        calls,
        reports,
    }
}

fn draft() -> (FeedbackCategory, FeedbackSource, FeedbackSubject) {
    (
        FeedbackCategory::Translation,
        FeedbackSource::TranslatorPopup,
        FeedbackSubject {
            surface: "食べる".to_string(),
            reading: Some("たべる".to_string()),
            context_line: Some("毎日おいしいものを食べる".to_string()),
        },
    )
}

/// Mount the modal with the given context. Connectivity goes online; the
/// i18n context is provided the same way `mount_with_i18n` does (the modal
/// reads localized strings in setup).
fn mount_modal(ctx: &FeedbackContext) -> web_sys::Element {
    let wrapper = create_wrapper();
    let ctx = ctx.clone();
    mount_to_wrapper(&wrapper, move || {
        provide_i18n();
        provide_context(ctx.clone());
        provide_context(ConnectivityStore::new());
        view! { <FeedbackModal /> }.into_any()
    });
    wrapper
}

async fn open_and_render(h: &Harness) -> web_sys::Element {
    let wrapper = mount_modal(&h.ctx);
    h.ctx.open(draft().0, draft().1, draft().2, "en");
    tick().await;
    wrapper
}

#[wasm_bindgen_test]
async fn opening_a_draft_shows_subject_and_form() {
    let h = harness(Ok(()));
    let wrapper = open_and_render(&h).await;

    let subject = wrapper
        .query_selector("[data-testid=\"feedback-subject\"]")
        .expect("query ok")
        .expect("subject rendered");
    let text = subject.text_content().unwrap_or_default();
    assert!(text.contains("食べる"), "subject surface visible: {text}");
    assert!(text.contains("たべる"), "subject reading visible: {text}");

    assert!(
        wrapper
            .query_selector("[data-testid=\"feedback-message-input\"]")
            .expect("query ok")
            .is_some(),
        "message input rendered"
    );
}

#[wasm_bindgen_test]
async fn submit_disabled_for_blank_message() {
    let h = harness(Ok(()));
    let wrapper = open_and_render(&h).await;

    let btn = wrapper
        .query_selector("[data-testid=\"feedback-submit-btn\"]")
        .expect("query ok")
        .expect("submit rendered");
    let disabled = btn.get_attribute("disabled");
    assert!(
        disabled.as_deref().is_some_and(|v| v != "false"),
        "blank message must disable submit (got {disabled:?})"
    );
}

#[wasm_bindgen_test]
async fn typing_text_and_submitting_shows_success() {
    let h = harness(Ok(()));
    let wrapper = open_and_render(&h).await;

    // Type into the bound textarea.
    let input = wrapper
        .query_selector("[data-testid=\"feedback-message-input\"]")
        .expect("query ok")
        .expect("input rendered");
    let textarea = input
        .clone()
        .dyn_into::<web_sys::HtmlTextAreaElement>()
        .unwrap();
    textarea.set_value("wrong gloss");

    // The bound signal updates through the input event; dispatch it.
    let event = web_sys::Event::new("input").unwrap();
    input.dispatch_event(&event).unwrap();
    tick().await;

    let btn = wrapper
        .query_selector("[data-testid=\"feedback-submit-btn\"]")
        .expect("query ok")
        .expect("submit rendered");
    assert!(
        btn.get_attribute("disabled").is_none(),
        "submit enabled for non-empty message"
    );

    btn.dyn_into::<web_sys::HtmlElement>().unwrap().click();
    tick().await;

    assert_eq!(h.calls.load(Ordering::SeqCst), 1, "one submission");

    let subject = wrapper.query_selector("[data-testid=\"feedback-subject\"]");
    assert!(
        subject.expect("query ok").is_none(),
        "success state replaces the form"
    );

    // Success gates the pinned footer off (`Show state != Success` in
    // FeedbackModal): the `.modal-footer` wrapper must stay empty so
    // the `.modal-footer:empty` rule hides it (uwuwu#1873 Low-2).
    let footer = wrapper
        .query_selector(".modal-footer")
        .expect("query ok")
        .expect("footer wrapper rendered");
    let footer_text = footer.text_content().unwrap_or_default();
    assert!(
        footer_text.trim().is_empty(),
        "success state must leave the pinned footer empty (got {footer_text:?})"
    );
    let submit = wrapper.query_selector("[data-testid=\"feedback-submit-btn\"]");
    assert!(
        submit.expect("query ok").is_none(),
        "success state must not render the submit action"
    );
}

#[wasm_bindgen_test]
async fn transport_failure_shows_error_with_retry() {
    let h = harness(Err(FeedbackSubmitError::SubmitFailed("boom".into())));
    let wrapper = open_and_render(&h).await;

    let input = wrapper
        .query_selector("[data-testid=\"feedback-message-input\"]")
        .expect("query ok")
        .expect("input rendered");
    let textarea = input
        .clone()
        .dyn_into::<web_sys::HtmlTextAreaElement>()
        .unwrap();
    textarea.set_value("message");
    let event = web_sys::Event::new("input").unwrap();
    input.dispatch_event(&event).unwrap();
    tick().await;

    wrapper
        .query_selector("[data-testid=\"feedback-submit-btn\"]")
        .expect("query ok")
        .expect("submit rendered")
        .dyn_into::<web_sys::HtmlElement>()
        .unwrap()
        .click();
    tick().await;

    assert!(
        wrapper
            .query_selector("[data-testid=\"feedback-error\"]")
            .expect("query ok")
            .is_some(),
        "error state rendered"
    );
    assert!(
        wrapper
            .query_selector("[data-testid=\"feedback-retry-btn\"]")
            .expect("query ok")
            .is_some(),
        "retry rendered after failure"
    );
    // Draft text preserved: the textarea still holds the typed message.
    let preserved = wrapper
        .query_selector("[data-testid=\"feedback-message-input\"]")
        .expect("query ok")
        .expect("input still rendered after error")
        .dyn_into::<web_sys::HtmlTextAreaElement>()
        .unwrap()
        .value();
    assert_eq!(preserved, "message", "draft preserved after error");
}

#[wasm_bindgen_test]
async fn compiled_out_dsn_shows_info_not_error() {
    let h = harness(Err(FeedbackSubmitError::SentryUnavailable));
    let wrapper = open_and_render(&h).await;

    let input = wrapper
        .query_selector("[data-testid=\"feedback-message-input\"]")
        .expect("query ok")
        .expect("input rendered");
    let textarea = input
        .clone()
        .dyn_into::<web_sys::HtmlTextAreaElement>()
        .unwrap();
    textarea.set_value("msg");
    let event = web_sys::Event::new("input").unwrap();
    input.dispatch_event(&event).unwrap();
    tick().await;

    wrapper
        .query_selector("[data-testid=\"feedback-submit-btn\"]")
        .expect("query ok")
        .expect("submit rendered")
        .dyn_into::<web_sys::HtmlElement>()
        .unwrap()
        .click();
    tick().await;

    assert!(
        wrapper
            .query_selector("[data-testid=\"feedback-unavailable\"]")
            .expect("query ok")
            .is_some(),
        "info state rendered for compiled-out DSN"
    );
    assert!(
        wrapper
            .query_selector("[data-testid=\"feedback-error\"]")
            .expect("query ok")
            .is_none(),
        "no error state for the informational case"
    );
}

#[wasm_bindgen_test]
async fn environment_snapshot_taken_on_open() {
    let h = harness(Ok(()));
    h.ctx.open(draft().0, draft().1, draft().2, "en");
    tick().await;

    let opened = h.ctx.draft.get_untracked().expect("draft set");
    assert_eq!(
        opened.environment.app_version,
        crate::core::version::VERSION
    );
    assert!(!opened.environment.platform.is_empty());
    assert!(!opened.environment.ui_language.is_empty());
}

#[wasm_bindgen_test]
async fn cooldown_suppresses_immediate_resubmission() {
    let h = harness(Ok(()));
    // Before any submission there is no cooldown.
    assert!(!h.ctx.is_cooling_down());
    // A successful submission starts it (15s window, ADR-055).
    h.ctx.note_submission();
    assert!(h.ctx.is_cooling_down());
}

/// Click the checkbox input inside a reason label. `HtmlElement.click()`
/// performs the activation behavior (toggles checked, fires bubbling
/// click/input/change), so no synthetic event is needed.
fn click_reason(wrapper: &web_sys::Element, test_id: &str) {
    let label = wrapper
        .query_selector(&format!("[data-testid=\"{test_id}\"]"))
        .expect("query ok")
        .unwrap_or_else(|| panic!("{test_id} rendered"));
    let input = label
        .query_selector("input[type=\"checkbox\"]")
        .expect("query ok")
        .expect("reason has a native checkbox");
    input.dyn_ref::<web_sys::HtmlElement>().unwrap().click();
}

#[wasm_bindgen_test]
async fn reason_without_text_enables_submit_and_sends_once() {
    let h = harness(Ok(()));
    let wrapper = open_and_render(&h).await;

    // Blank form: submit stays disabled.
    let btn = wrapper
        .query_selector("[data-testid=\"feedback-submit-btn\"]")
        .expect("query ok")
        .expect("submit rendered");
    assert!(
        btn.get_attribute("disabled").is_some(),
        "blank form must disable submit"
    );

    click_reason(&wrapper, "feedback-reason-typo");
    tick().await;

    let btn = wrapper
        .query_selector("[data-testid=\"feedback-submit-btn\"]")
        .expect("query ok")
        .expect("submit rendered");
    assert!(
        btn.get_attribute("disabled").is_none(),
        "reason alone must enable submit"
    );

    btn.dyn_into::<web_sys::HtmlElement>().unwrap().click();
    tick().await;

    assert_eq!(h.calls.load(Ordering::SeqCst), 1, "one submission");
    let reports = h.reports.lock().unwrap();
    assert_eq!(reports.len(), 1, "one report recorded");
    assert_eq!(
        reports[0].reasons,
        vec![FeedbackReason::Typo],
        "picked reason travels in the report"
    );
    assert!(
        reports[0].compose_message().starts_with("Reasons: typo"),
        "prefix present: {}",
        reports[0].compose_message()
    );
}

#[wasm_bindgen_test]
async fn retry_after_error_stays_enabled_for_reason_only_report() {
    let h = harness(Err(FeedbackSubmitError::SubmitFailed("boom".into())));
    let wrapper = open_and_render(&h).await;

    click_reason(&wrapper, "feedback-reason-noaudio");
    tick().await;

    wrapper
        .query_selector("[data-testid=\"feedback-submit-btn\"]")
        .expect("query ok")
        .expect("submit rendered")
        .dyn_into::<web_sys::HtmlElement>()
        .unwrap()
        .click();
    tick().await;

    let retry = wrapper
        .query_selector("[data-testid=\"feedback-retry-btn\"]")
        .expect("query ok")
        .expect("retry rendered after failure");
    assert!(
        retry.get_attribute("disabled").is_none(),
        "retry must stay enabled for a reason-only report"
    );

    retry.dyn_into::<web_sys::HtmlElement>().unwrap().click();
    tick().await;

    assert_eq!(h.calls.load(Ordering::SeqCst), 2, "retry resubmits");
    let reports = h.reports.lock().unwrap();
    assert_eq!(reports.len(), 2, "both attempts recorded");
    assert_eq!(
        reports[1].reasons,
        vec![FeedbackReason::NoAudio],
        "retry reassembles the report from the saved draft"
    );
}

#[wasm_bindgen_test]
async fn reason_rows_have_visible_labels_and_focusable_inputs() {
    let h = harness(Ok(()));
    let wrapper = open_and_render(&h).await;

    for test_id in [
        "feedback-reason-typo",
        "feedback-reason-translation",
        "feedback-reason-noaudio",
    ] {
        let label = wrapper
            .query_selector(&format!("[data-testid=\"{test_id}\"]"))
            .expect("query ok")
            .unwrap_or_else(|| panic!("{test_id} rendered"));
        // The label must be visible text, not the `sr-only` pattern of the
        // shared `Checkbox` (a length check alone also passes `sr-only`).
        assert!(
            label
                .query_selector(".sr-only")
                .expect("query ok")
                .is_none(),
            "{test_id} label must not hide behind sr-only"
        );
        let visible = label
            .query_selector(".feedback-reason__label")
            .expect("query ok")
            .unwrap_or_else(|| panic!("{test_id} has a visible label span"));
        assert!(
            visible.text_content().unwrap_or_default().trim().len() >= 2,
            "{test_id} has visible label text"
        );
        // A `display: none`, `visibility: hidden` or zero-size label would
        // also pass the blacklist/length asserts — the rect and computed
        // style close the gap the class name cannot.
        let win = web_sys::window().expect("window readable");
        let rect = label.get_bounding_client_rect();
        assert!(
            rect.width() > 0.0 && rect.height() > 0.0,
            "{test_id} label has a non-zero box"
        );
        let css = win
            .get_computed_style(&label)
            .expect("computed style readable")
            .expect("style object present");
        for prop in ["display", "visibility"] {
            let value = css.get_property_value(prop).expect("property readable");
            assert!(
                value != "none" && value != "hidden",
                "{test_id} label is rendered ({prop}={value})"
            );
        }
        // A `display: none` input keeps `tabIndex === 0` but never takes
        // focus — only a real focus proves keyboard reachability.
        let input = label
            .query_selector("input[type=\"checkbox\"]")
            .expect("query ok")
            .expect("native checkbox present")
            .dyn_into::<web_sys::HtmlElement>()
            .unwrap();
        input.focus().expect("focus call works");
        tick().await;
        let active = web_sys::window()
            .and_then(|w| w.document())
            .and_then(|d| d.active_element())
            .expect("active element readable");
        assert!(
            active.is_same_node(Some(&input)),
            "{test_id} input really takes keyboard focus"
        );
    }
}

#[wasm_bindgen_test]
async fn feedback_cancel_button_is_default_not_ghost() {
    // #2647 slice 3: the modal cancel is the Default variant with a
    // 1px frame (not Ghost) and still closes the modal.
    let h = harness(Ok(()));
    let wrapper = open_and_render(&h).await;

    let cancel = wrapper
        .query_selector("[data-testid=\"feedback-cancel-btn\"]")
        .expect("query ok")
        .expect("cancel button renders");
    let class = cancel.get_attribute("class").unwrap_or_default();
    assert!(class.contains("btn"), "cancel must be a btn; got: {class}");
    for forbidden in ["btn-ghost", "btn-filled", "btn-olive", "btn-error"] {
        assert!(
            !class.contains(forbidden),
            "feedback cancel must be Default, not {forbidden}; got: {class}"
        );
    }

    cancel
        .dyn_into::<web_sys::HtmlElement>()
        .expect("button element")
        .click();
    tick().await;
    assert!(
        wrapper
            .query_selector("[data-testid=\"feedback-subject\"]")
            .expect("query ok")
            .is_none(),
        "cancel must close the feedback modal"
    );
}
