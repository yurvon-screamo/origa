use std::collections::HashSet;

use futures::FutureExt as _;

use crate::pages::lesson::LessonContext;
use crate::ui_components::furigana_hover::furigana_rt_class;
use crate::ui_components::{MarkdownText, MarkdownVariant};
use leptos::prelude::*;
use leptos::task::spawn_local;
use leptos::wasm_bindgen::JsCast;
use leptos_use::use_event_listener;
use origa::domain::{
    NativeLanguage, TokenTranslation, hiragana_to_katakana, katakana_to_hiragana,
    lookup_precomputed, lookup_tokens_translations, token_has_popup, tokenize_text,
};
use origa::traits::UserRepository;

use crate::ui_components::markdown::TRAILING_PUNCT;

/// A token made solely of trailing punctuation (、！？…): it must never
/// start a visual line, and Chromium's emergency word-break happily
/// breaks before it anyway (the same class `glue_trailing_punctuation`
/// fixes on the MarkdownText path, uwuwu#3590).
fn is_trailing_punctuation_token(surface: &str) -> bool {
    !surface.is_empty() && surface.chars().all(|c| TRAILING_PUNCT.contains(c))
}

/// The run of punctuation-only tokens right after `idx`, glued onto
/// that token's display surface.
fn trailing_punctuation_run(tokens: &[TokenTranslation], idx: usize) -> String {
    tokens
        .get(idx + 1..)
        .unwrap_or(&[])
        .iter()
        .take_while(|t| is_trailing_punctuation_token(&t.surface_form))
        .map(|t| t.surface_form.clone())
        .collect()
}

/// Whether token `idx` is rendered empty because its surface already
/// rides on the previous token. A leading punctuation token has no
/// predecessor and stays visible.
fn is_glued_away(tokens: &[TokenTranslation], idx: usize) -> bool {
    idx > 0
        && tokens
            .get(idx)
            .is_some_and(|t| is_trailing_punctuation_token(&t.surface_form))
}

use crate::feedback::{FeedbackCategory, FeedbackContext, FeedbackSource, FeedbackSubject};
use crate::i18n::{t, use_i18n};
use crate::loaders::dictionary::ensure_tokenizer_loaded;
use crate::repository::HybridUserRepository;

/// The word a quick-add click creates a card for: the dictionary form
/// (base_form) — the tokenizer guarantees a non-empty base for vocabulary
/// tokens (surface when normalized is `*`/empty); the surface fallback is
/// a defensive guard, not an expected path.
fn add_word_target(base_form: &str, surface: &str) -> String {
    let base = base_form.trim();
    if base.is_empty() {
        surface.to_string()
    } else {
        base.to_string()
    }
}

/// Deck membership for one quick-add target, read from the repository on
/// demand. A missing user or a failed read falls back to offering the
/// button: the use case still dedups, so no card is lost or duplicated.
async fn deck_state_from_repository(repository: &HybridUserRepository, word: &str) -> DeckState {
    match repository.get_current_user().await {
        Ok(Some(user)) => {
            if user.is_word_known(word).is_known {
                DeckState::InDeck
            } else {
                DeckState::OutOfDeck
            }
        },
        Ok(None) => {
            tracing::warn!(word = %word, "deck check has no current user");
            DeckState::OutOfDeck
        },
        Err(e) => {
            tracing::warn!(error = %e, word = %word, "deck check failed");
            DeckState::OutOfDeck
        },
    }
}

fn has_kanji(text: &str) -> bool {
    text.chars().any(|c| {
        matches!(
            c,
            '\u{4E00}'..='\u{9FFF}' | '\u{3400}'..='\u{4DBF}' | '\u{F900}'..='\u{FAFF}'
        )
    })
}

/// Terminal budget for the render-side dictionary wait (uwuwu#2250):
/// the loader phase may not outlive this — on expiry the component
/// settles on the plain-text render while the detached load owner
/// keeps going to a terminal state. 30 s is the floor precedent of
/// `example_loader.rs` (300 polls × 100 ms), twice the measured
/// warmup on the capture harness.
pub(crate) const DICT_RENDER_BUDGET_MS: u32 = 30_000;

#[cfg(all(test, target_arch = "wasm32"))]
static DICT_RENDER_BUDGET_OVERRIDE_MS: std::sync::atomic::AtomicU32 =
    std::sync::atomic::AtomicU32::new(0);

fn dict_render_budget_ms() -> u32 {
    #[cfg(all(test, target_arch = "wasm32"))]
    {
        let override_ms = DICT_RENDER_BUDGET_OVERRIDE_MS.load(std::sync::atomic::Ordering::Acquire);
        if override_ms != 0 {
            return override_ms;
        }
    }
    DICT_RENDER_BUDGET_MS
}

/// RAII restore for [`set_dict_render_budget_for_test`]: dropping the
/// guard returns the budget override to its pre-test value.
#[cfg(all(test, target_arch = "wasm32"))]
pub(crate) struct DictRenderBudgetTestGuard {
    prev: u32,
}

#[cfg(all(test, target_arch = "wasm32"))]
impl Drop for DictRenderBudgetTestGuard {
    fn drop(&mut self) {
        DICT_RENDER_BUDGET_OVERRIDE_MS.store(self.prev, std::sync::atomic::Ordering::Release);
    }
}

/// Overrides the render-side dictionary budget for one test; the
/// returned guard restores the previous value on drop.
#[cfg(all(test, target_arch = "wasm32"))]
pub(crate) fn set_dict_render_budget_for_test(ms: u32) -> DictRenderBudgetTestGuard {
    let guard = DictRenderBudgetTestGuard {
        prev: DICT_RENDER_BUDGET_OVERRIDE_MS.load(std::sync::atomic::Ordering::Acquire),
    };
    DICT_RENDER_BUDGET_OVERRIDE_MS.store(ms, std::sync::atomic::Ordering::Release);
    guard
}

/// Render phase of the translator: while the tokenizer dictionary warms
/// up (#521) the component shows an explicit loader instead of silently
/// rendering bare text — the wait is a one-off operation and must not
/// look like the final state.
#[derive(Clone, Copy, PartialEq, Debug)]
enum TranslatorPhase {
    WaitingDictionary,
    Ready,
    PlainText,
}

/// Deck membership of one quick-add target. The check reads the repository
/// on popup open, not the login-time AuthStore snapshot: other surfaces
/// write cards to the same store during the session. `Adding` sticks until
/// the use case settles, including a second open during an in-flight push.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum DeckState {
    Checking,
    OutOfDeck,
    InDeck,
    Adding,
}

impl DeckState {
    /// Test-observable state on the popup root: `Adding` and `InDeck` both
    /// hide the button, only this attribute distinguishes a finished use
    /// case from one still in flight.
    fn marker(self) -> &'static str {
        match self {
            Self::Checking => "checking",
            Self::OutOfDeck => "out-of-deck",
            Self::InDeck => "in-deck",
            Self::Adding => "adding",
        }
    }
}

#[component]
pub fn TranslatorText(
    #[prop(into)] text: String,
    #[prop(optional, into, default = String::new().into())] class: Signal<String>,
    #[prop(optional, into)] test_id: Signal<String>,
    #[prop(optional, into)] native_language: Option<Signal<NativeLanguage>>,
) -> impl IntoView {
    let test_id_val = move || {
        let val = test_id.get();
        if val.is_empty() { None } else { Some(val) }
    };

    let native_lang: Option<Signal<NativeLanguage>> = native_language
        .or_else(|| use_context::<LessonContext>().map(|ctx| ctx.native_language.into()));

    let Some(native_lang) = native_lang else {
        return view! {
            <span
                class=move || format!("translator-text {}", class.get())
                data-testid=test_id_val
            >
                <span class="translator-loading font-serif">{text.clone()}</span>
            </span>
        }
        .into_any();
    };

    let translations: RwSignal<Vec<TokenTranslation>> = RwSignal::new(vec![]);
    let expanded: RwSignal<Option<usize>> = RwSignal::new(None);
    // StoredValue (Copy) so the per-token `children` closure can capture it
    // without moving the Option out of the root children closure (Fn bound).
    let feedback_context = StoredValue::new(use_context::<FeedbackContext>());
    // Quick-add (#528+): repository comes from the app shell like
    // FeedbackContext — isolated component mounts see no add button.
    // StoredValue (Copy) keeps the per-token `children` closure Fn-safe.
    let repository = StoredValue::new(use_context::<HybridUserRepository>());
    // StoredValue (Copy) so the per-token `children` closure can capture it
    // without moving the String out of the root children closure (Fn bound).
    let source_line = StoredValue::new(text.clone());
    let phase: RwSignal<TranslatorPhase> = RwSignal::new(TranslatorPhase::WaitingDictionary);
    let container_ref = NodeRef::<leptos::html::Span>::new();
    let i18n = use_i18n();
    // i18n context at component scope — the report entry reads the LIVE
    // locale when it fires (a mid-session language switch is reflected);
    // StoredValue keeps the per-token children closure Fn-compatible.
    let report_i18n = StoredValue::new(i18n);

    // Deck membership for the open popup (uwuwu#1799). One instance for
    // the component: a single popup is open at a time. The target guard
    // pairs every in-flight read with the token it was started for, so a
    // late answer for another token — or for a finished click — cannot
    // overwrite the current state. Starts `Checking` so the first open
    // never flashes a stale offer before the read.
    let deck_state: RwSignal<DeckState> = RwSignal::new(DeckState::Checking);
    // Distinguishes a finished quick-add use case from one still in
    // flight: a fresh popup read can report InDeck while the push that
    // follows the click has not returned yet.
    let add_settled: RwSignal<bool> = RwSignal::new(true);
    let deck_target = StoredValue::new(String::new());
    let deck_epoch = StoredValue::new(0_u64);
    let disposed = StoredValue::new(());

    // Read the deck when a popup opens. AuthStore.user is a login-time
    // snapshot; other surfaces write cards during the session without
    // updating it, so the repository is the source of truth here.
    {
        let state_signal = deck_state;
        Effect::new(move |_| {
            let tokens = translations.get();
            let open = expanded.get();
            let target = open.and_then(|idx| {
                tokens
                    .get(idx)
                    .filter(|token| token.pos.is_vocabulary_word())
                    .map(|token| add_word_target(&token.base_form, &token.surface_form))
            });
            let Some(target) = target else {
                // No popup (or a non-candidate token): park in `Checking`
                // so the next open never flashes a stale offer — unless a
                // click is still in flight, which owns the final state.
                if state_signal.get_untracked() != DeckState::Adding {
                    state_signal.set(DeckState::Checking);
                }
                return;
            };
            // Reopening the same token mid-flight keeps `Adding`: the
            // completion below still owns the final state.
            if state_signal.get_untracked() == DeckState::Adding
                && deck_target.get_value() == target
            {
                return;
            }
            state_signal.set(DeckState::Checking);
            deck_target.update_value(|current| *current = target.clone());
            deck_epoch.update_value(|epoch| *epoch += 1);
            let epoch = deck_epoch.get_value();
            let Some(repo) = repository.get_value() else {
                state_signal.set(DeckState::OutOfDeck);
                return;
            };
            spawn_local(async move {
                let state = deck_state_from_repository(&repo, &target).await;
                if !disposed.is_disposed() && deck_epoch.get_value() == epoch {
                    state_signal.set(state);
                }
            });
        });
    }

    let text_for_spawn = text.clone();
    // Captured by value in the body, where the owner is alive: the
    // detached spawn's first poll can land after this component was
    // disposed, and reading the signal there would trap (uwuwu#2824
    // first-poll class; reproduced in the unmount-before-poll test).
    let lang = native_lang.get_untracked();
    spawn_local(async move {
        // Precompute path (#521): phrases and card words carry offline
        // tokens — no tokenizer dictionary involved.
        if let Some(entry) = lookup_precomputed(&text_for_spawn)
            && !entry.tokens.is_empty()
        {
            let tokens: Vec<_> = entry.tokens.iter().map(|t| t.to_token_info()).collect();
            translations.set(lookup_tokens_translations(&tokens, &lang, &text_for_spawn));
            phase.set(TranslatorPhase::Ready);
            return;
        }

        // Live path: gate on tokenizer readiness (it left the startup
        // overlay and may still be warming up). The load attempt is
        // detached from the render (uwuwu#2250): a spawn_local owner
        // runs `ensure_tokenizer_loaded` to a terminal state and
        // publishes the outcome on a oneshot; this render task races
        // that signal against the render budget. Expiring the budget
        // drops only the receiver — the owner is a separate task and
        // always concludes READY/FAILED, so the shared LOADING state
        // can never wedge. Timeout or a failed load settles on the
        // plain-text render — the original string stays visible
        // instead of a blank span or an eternal spinner.
        let (done_tx, done_rx) = futures::channel::oneshot::channel::<bool>();
        spawn_local(async move {
            let _ = done_tx.send(ensure_tokenizer_loaded().await.is_ok());
        });
        let mut done_rx = done_rx.fuse();
        let mut budget = gloo_timers::future::TimeoutFuture::new(dict_render_budget_ms()).fuse();
        let loaded = futures::select! {
            result = done_rx => matches!(result, Ok(true)),
            _ = budget => false,
        };
        if loaded {
            match tokenize_text(&text_for_spawn) {
                Ok(tokens) if !tokens.is_empty() => {
                    translations.set(lookup_tokens_translations(&tokens, &lang, &text_for_spawn));
                    phase.set(TranslatorPhase::Ready);
                },
                _ => phase.set(TranslatorPhase::PlainText),
            }
        } else {
            phase.set(TranslatorPhase::PlainText);
        }
    });

    let _ = use_event_listener(document(), leptos::ev::click, {
        move |ev: leptos::ev::MouseEvent| {
            let mut should_close = true;
            if let Some(el) = container_ref.get()
                && let Some(target) = ev.target()
            {
                let target_node: Option<web_sys::Node> = target.dyn_into().ok();
                let el_node: &web_sys::Node = &el;
                should_close = !el_node.contains(target_node.as_ref());
            }
            if should_close {
                expanded.set(None);
            }
        }
    });

    let _ = use_event_listener(
        document(),
        leptos::ev::keydown,
        move |ev: leptos::ev::KeyboardEvent| {
            if ev.key() == "Escape" {
                expanded.set(None);
            }
        },
    );

    let indexed = move || -> Vec<(usize, TokenTranslation)> {
        translations.get().into_iter().enumerate().collect()
    };

    view! {
        <span
            class=move || format!("translator-text {}", class.get())
            node_ref=container_ref
            data-testid=test_id_val
        >
            <Show
                when=move || phase.get() == TranslatorPhase::Ready
                fallback=move || {
                    if phase.get() == TranslatorPhase::WaitingDictionary {
                        view! {
                            // One-off dictionary warmup (#521): an explicit
                            // loader, never bare text — silence would read
                            // as the final state.
                            <span
                                class="translator-loading translator-loading-dict"
                                data-testid="translator-dict-loading"
                            >
                                <span class="spinner spinner-sm" aria-hidden="true"></span>
                                {t!(i18n, ui.loading_dictionaries)}
                            </span>
                        }
                        .into_any()
                    } else {
                        // Final plain-text outcome (no tokens): the
                        // original string stays visible.
                        view! {
                            <span class="translator-loading font-serif">{text.clone()}</span>
                        }
                        .into_any()
                    }
                }
            >
                <For
                    each=indexed
                    key=|(idx, _)| *idx
                    children=move |(idx, token): (usize, TokenTranslation)| {
                        let surface = token.surface_form.clone();
                        // Trailing punctuation rides on the previous
                        // token (uwuwu#3590): its own span renders empty,
                        // the glyphs show at the end of the previous
                        // token's surface, so no line can start with it.
                        let all_tokens = translations.get_untracked();
                        if is_glued_away(&all_tokens, idx) {
                            return view! { <span class="token-plain"></span> }.into_any();
                        }
                        let trailing = trailing_punctuation_run(&all_tokens, idx);
                        // Owner norm 29.11 (uwuwu#1783): ruby renders
                        // katakana on every surface, including this token
                        // path that bypasses FuriganaSegment.
                        let reading = hiragana_to_katakana(&token.reading);
                        let base_form = token.base_form.clone();
                        let translation_text = token.translation.clone();
                        let grammar_label = token.grammar_label.clone();
                        let grammar_description = token.grammar_description.clone();
                        let clickable = token_has_popup(&token);
                        let has_kanji = has_kanji(&surface);
                        let show_base = base_form != surface;

                        let surface_view = if has_kanji {
                            let rt_class = furigana_rt_class(&surface, &reading);
                            view! {
                                <span>
                                    <ruby class="furigana-ruby">
                                        {surface.clone()}
                                        <rp>"("</rp>
                                        <rt class=rt_class>{reading.clone()}</rt>
                                        <rp>")"</rp>
                                    </ruby>
                                    {trailing.clone()}
                                </span>
                            }.into_any()
                        } else {
                            view! { <span>{format!("{surface}{trailing}")}</span> }.into_any()
                        };

                        // Store fields for the popup closure
                        let popup_data = StoredValue::new((
                            surface.clone(),
                            reading.clone(),
                            base_form.clone(),
                            grammar_label.clone(),
                            grammar_description.clone(),
                            translation_text.clone(),
                            show_base,
                        ));

                        // "Wrong translation?" entry point (ADR-055): opens
                        // the feedback modal with this exact token + the
                        // source line as the captured subject. Rendered only
                        // when the FeedbackContext is mounted (app shell);
                        // isolated component tests see no button. The subject
                        // lives in a StoredValue so the per-token children
                        // closure stays `Fn` (same pattern as popup_data).
                        let report_data = StoredValue::new((
                            surface.clone(),
                            reading.clone(),
                            source_line.get_value(),
                        ));
                        let report_i18n_data = report_i18n;
                        let on_report = feedback_context.get_value().as_ref().map(|feedback| {
                            let feedback = feedback.clone();
                            Callback::new(move |()| {
                                let (surface, reading, line) =
                                    report_data.with_value(|(s, r, l)| {
                                        (s.clone(), r.clone(), l.clone())
                                    });
                                let locale = report_i18n_data.get_value().get_locale().to_string();
                                // Close the popup first: the modal renders
                                // above it and the popup should not linger.
                                expanded.set(None);
                                feedback.open(
                                    FeedbackCategory::Translation,
                                    FeedbackSource::TranslatorPopup,
                                    FeedbackSubject {
                                        surface: surface.clone(),
                                        reading: (!reading.is_empty()).then(|| reading.clone()),
                                        context_line: (!line.is_empty()).then(|| line.clone()),
                                    },
                                    &locale,
                                );
                            })
                        });

                        // Quick-add (#528+): vocabulary tokens only — a
                        // particle/grammar token is not a deck candidate.
                        // The button is offered only while the target is
                        // known to be out of the deck (uwuwu#1799). Display
                        // state only: creation-time dedup keeps its own
                        // predicates inside the use case.
                        let is_candidate = token.pos.is_vocabulary_word();
                        let target = add_word_target(&base_form, &surface);
                        let on_add_word = repository.with_value(|repo| {
                            repo.as_ref()
                                .filter(|_| is_candidate)
                                .map(|repo| {
                                    let repository = repo.clone();
                                    let word = target.clone();
                                    Callback::new(move |()| {
                                        deck_target.update_value(|current| {
                                            *current = word.clone();
                                        });
                                        deck_epoch.update_value(|epoch| *epoch += 1);
                                        let epoch = deck_epoch.get_value();
                                        deck_state.set(DeckState::Adding);
                                        add_settled.set(false);
                                        let repository = repository.clone();
                                        let word = word.clone();
                                        // Close first (the report-button
                                        // pattern): the action is fired,
                                        // the sentence stays readable.
                                        expanded.set(None);
                                        spawn_local(async move {
                                            let outcome =
                                                crate::loaders::word_creation::add_word_to_deck(
                                                    &repository, &word,
                                                )
                                                .await;
                                            let created = matches!(
                                                &outcome,
                                                Ok(result) if !result.created_cards.is_empty()
                                            );
                                            if let Err(e) = &outcome {
                                                tracing::warn!(
                                                    error = %e,
                                                    word = %word,
                                                    "quick-add card creation failed"
                                                );
                                            }
                                            // save_sync writes locally before
                                            // the remote push, so an offline
                                            // or failed push still leaves a
                                            // card in the deck. Re-read after
                                            // every outcome, not only Ok.
                                            // Stale guard: a newer popup or
                                            // click owns the state by now.
                                            let state = if created {
                                                DeckState::InDeck
                                            } else {
                                                deck_state_from_repository(&repository, &word)
                                                    .await
                                            };
                                            if !disposed.is_disposed()
                                                && deck_epoch.get_value() == epoch
                                            {
                                                deck_state.set(state);
                                                add_settled.set(true);
                                            }
                                        });
                                    })
                                })
                        });

                        if clickable {
                            view! {
                                <span class=move || {
                                    if expanded.get() == Some(idx) {
                                        "token-word token-word-active"
                                    } else {
                                        "token-word"
                                    }
                                }>
                                    <span
                                        class="token-surface"
                                        tabindex="0"
                                        on:click=move |ev: leptos::ev::MouseEvent| {
                                            ev.stop_propagation();
                                            expanded.update(|e| {
                                                *e = if *e == Some(idx) { None } else { Some(idx) };
                                            });
                                        }
                                        on:keydown=move |ev: leptos::ev::KeyboardEvent| {
                                            if ev.key() == "Enter" || ev.key() == " " {
                                                ev.prevent_default();
                                                expanded.update(|e| {
                                                    *e = if *e == Some(idx) { None } else { Some(idx) };
                                                });
                                            }
                                        }
                                    >
                                        {surface_view}
                                    </span>
                                    {move || {
                                        if expanded.get() == Some(idx) {
                                            let (s, r, bf, gl, gd, tt, sb) = popup_data.get_value();
                                            view! {
                                                <TokenPopup
                                                    surface=s
                                                    reading=r
                                                    base_form=Signal::derive(move || if sb { Some(bf.clone()) } else { None })
                                                    grammar_label=Signal::derive(move || gl.clone())
                                                    grammar_description=Signal::derive(move || gd.clone())
                                                    translation_text=Signal::derive(move || tt.clone())
                                                    on_add_word=on_add_word
                                                    deck_state=deck_state
                                                    add_settled=add_settled
                                                    on_report=on_report
                                                />
                                            }.into_any()
                                        } else {
                                            ().into_any()
                                        }
                                    }}
                                </span>
                            }.into_any()
                        } else {
                            view! {
                                <span class="token-plain">{surface_view}</span>
                            }.into_any()
                        }
                    }
                />
            </Show>
        </span>
    }.into_any()
}

/// Popup that shows translation/grammar info for a token. Measures its
/// viewport position on mount and shifts horizontally to stay on-screen.
#[component]
fn TokenPopup(
    surface: String,
    reading: String,
    #[prop(optional, into)] base_form: Signal<Option<String>>,
    #[prop(optional, into)] grammar_label: Signal<Option<String>>,
    #[prop(optional, into)] grammar_description: Signal<Option<String>>,
    #[prop(optional, into)] translation_text: Signal<Option<String>>,
    /// #528+ quick-add: fires the deck-creation flow for the dictionary
    /// form; `None` when the repository context is down (isolated tests)
    /// or the token is not a vocabulary word — the button is not rendered.
    on_add_word: Option<Callback<()>>,
    /// Deck membership of this token's target. `Checking` reserves the
    /// action row without rendering an enabled button; other non-actionable
    /// states remove it from the DOM (uwuwu#1799).
    #[prop(into)]
    deck_state: Signal<DeckState>,
    /// Whether a quick-add use case started from this popup has returned.
    /// `Adding` and `InDeck` both hide the button, so the DOM alone cannot
    /// tell a finished action from one still in flight.
    #[prop(into)]
    add_settled: Signal<bool>,
    on_report: Option<Callback<()>>,
) -> impl IntoView {
    let i18n = use_i18n();
    // Kana particles have the same reading as their surface; printing both
    // lines would duplicate them in the popup. Compare in hiragana so the
    // katakana ruby norm does not make が and ガ look different here.
    let reading =
        (katakana_to_hiragana(&reading) != katakana_to_hiragana(&surface)).then_some(reading);
    let popup_ref: NodeRef<leptos::html::Div> = NodeRef::new();
    let shift_x: RwSignal<f64> = RwSignal::new(0.0);

    Effect::new(move |_| {
        if let Some(el) = popup_ref.get() {
            let rect = el.get_bounding_client_rect();
            let vw = web_sys::window()
                .and_then(|w| w.inner_width().ok())
                .and_then(|v| v.as_f64())
                .unwrap_or(400.0);
            let margin = 8.0_f64;
            let popup_right = rect.right();
            let popup_left = rect.left();

            if popup_right > vw - margin {
                shift_x.set((vw - margin) - popup_right);
            } else if popup_left < margin {
                shift_x.set(margin - popup_left);
            }
        }
    });

    view! {
        <div
            class="token-popup"
            node_ref=popup_ref
            data-deck-state=move || deck_state.get().marker()
            data-add-settled=move || if add_settled.get() { "true" } else { "false" }
            style=move || format!("--token-popup-shift: {}px", shift_x.get())
            on:click=move |ev: leptos::ev::MouseEvent| ev.stop_propagation()
        >
            <div class="token-popup-surface">{surface}</div>
            {move || {
                reading.clone().map(|value| view! {
                    <div class="token-popup-reading">{value}</div>
                }.into_any()).unwrap_or_else(|| ().into_any())
            }}
            {move || {
                base_form.get().map(|bf| view! {
                    <div class="token-popup-reading">{bf}</div>
                }.into_any()).unwrap_or_else(|| ().into_any())
            }}
            {move || {
                grammar_label.get().map(|label| view! {
                    <div class="token-popup-grammar">{label}</div>
                }.into_any()).unwrap_or_else(|| ().into_any())
            }}
            {move || {
                grammar_description.get().map(|desc| view! {
                    <div class="token-popup-grammar-description">{desc}</div>
                }.into_any()).unwrap_or_else(|| ().into_any())
            }}
            {move || {
                translation_text.get().map(|text| {
                    view! {
                        <MarkdownText
                            content=Signal::derive(move || text.clone())
                            known_kanji=HashSet::new()
                            variant=Signal::derive(|| MarkdownVariant::Compact)
                            furigana=false
                        />
                    }.into_any()
                }).unwrap_or_else(|| ().into_any())
            }}
            {move || {
                let state = deck_state.get();
                if state != DeckState::OutOfDeck && state != DeckState::Checking {
                    return ().into_any();
                }
                on_add_word.as_ref().map(|add| {
                    let add = *add;
                    // The row keeps its height while the deck read is in
                    // flight: removing it would shift the report line down
                    // on every open. Both the separator and the button read
                    // the live signal (not a snapshot), so neither an
                    // orphan line nor a stale button can linger.
                    let concealed = move || {
                        if deck_state.get() == DeckState::Checking {
                            "visibility: hidden".to_string()
                        } else {
                            String::new()
                        }
                    };
                    view! {
                        <div class="token-popup-report-sep" aria-hidden="true" style=concealed></div>
                        <button
                            class="token-popup-add"
                            data-testid="token-popup-add-word"
                            disabled=move || deck_state.get() == DeckState::Checking
                            style=concealed
                            on:click=move |ev: leptos::ev::MouseEvent| {
                                ev.stop_propagation();
                                add.run(());
                            }
                        >
                            {t!(i18n, words.add_to_deck)}
                        </button>
                    }.into_any()
                }).unwrap_or_else(|| ().into_any())
            }}
            {move || {
                on_report.as_ref().map(|report| {
                    let report = *report;
                    view! {
                        <div class="token-popup-report-sep" aria-hidden="true"></div>
                        <button
                            class="token-popup-report"
                            data-testid="token-popup-report"
                            on:click=move |ev: leptos::ev::MouseEvent| {
                                ev.stop_propagation();
                                report.run(());
                            }
                        >
                            {t!(i18n, feedback.translator_report)}
                        </button>
                    }.into_any()
                }).unwrap_or_else(|| ().into_any())
            }}
        </div>
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::{add_word_target, is_glued_away, token_has_popup, trailing_punctuation_run};
    use origa::domain::{PartOfSpeech, TokenTranslation, VERIFIED_PARTICLE_SURFACES};

    fn token(pos: PartOfSpeech, surface: &str, base: &str, translation: &str) -> TokenTranslation {
        TokenTranslation {
            surface_form: surface.to_string(),
            base_form: base.to_string(),
            reading: String::new(),
            pos,
            translation: (!translation.is_empty()).then(|| translation.to_string()),
            grammar_label: None,
            grammar_description: None,
        }
    }

    /// The quick-add target is the dictionary form (base); the surface
    /// fallback is a defensive guard — the tokenizer guarantees a
    /// non-empty base for vocabulary tokens.
    #[test]
    fn add_word_target_prefers_base_form() {
        assert_eq!(add_word_target("食べる", "食べた"), "食べる");
        assert_eq!(add_word_target("魚", "魚"), "魚");
    }

    #[test]
    fn add_word_target_falls_back_to_surface() {
        assert_eq!(add_word_target("", "食べた"), "食べた");
        assert_eq!(add_word_target("  ", "魚"), "魚");
    }

    /// uwuwu#3590: in `い、いるのか！？相手` the punctuation tokens are
    /// glued onto the preceding word's display surface, never rendered
    /// as their own breakable units.
    #[test]
    fn trailing_punctuation_glues_to_the_previous_token() {
        let tokens = vec![
            token(PartOfSpeech::Interjection, "い", "い", ""),
            token(PartOfSpeech::Symbol, "、", "、", ""),
            token(PartOfSpeech::Verb, "いるのか", "いる", ""),
            token(PartOfSpeech::Symbol, "！", "！", ""),
            token(PartOfSpeech::Symbol, "？", "？", ""),
            token(PartOfSpeech::Noun, "相手", "相手", ""),
        ];
        assert_eq!(trailing_punctuation_run(&tokens, 0), "、");
        assert_eq!(trailing_punctuation_run(&tokens, 2), "！？");
        assert_eq!(trailing_punctuation_run(&tokens, 5), "");
        assert!(is_glued_away(&tokens, 1));
        assert!(is_glued_away(&tokens, 3));
        assert!(is_glued_away(&tokens, 4));
        assert!(!is_glued_away(&tokens, 0));
        assert!(!is_glued_away(&tokens, 2));
        assert!(!is_glued_away(&tokens, 5));
    }

    #[test]
    fn leading_punctuation_token_stays_visible() {
        let tokens = vec![
            token(PartOfSpeech::Symbol, "。", "。", ""),
            token(PartOfSpeech::Noun, "あ", "あ", ""),
        ];
        assert!(!is_glued_away(&tokens, 0));
        assert_eq!(trailing_punctuation_run(&tokens, 0), "");
    }

    #[test]
    fn verified_particle_with_dictionary_entry_opens_popup() {
        let token = token(
            PartOfSpeech::Particle,
            "よ",
            "よ",
            "частица, обозначающая вопрос или подтверждение",
        );

        assert!(token_has_popup(&token));
    }

    #[test]
    fn unverified_particle_with_dictionary_entry_stays_plain() {
        let token = token(
            PartOfSpeech::Particle,
            "な",
            "な",
            "являться / быть (связка)",
        );

        assert!(!token_has_popup(&token));
    }

    #[test]
    fn verified_particle_with_different_base_opens_popup() {
        let token = token(PartOfSpeech::Particle, "けど", "けれど", "но");

        assert!(token_has_popup(&token));
    }

    #[test]
    fn particle_without_dictionary_entry_stays_plain() {
        let token = token(PartOfSpeech::Particle, "未知", "未知", "");

        assert!(!token_has_popup(&token));
    }

    #[test]
    fn auxiliary_with_base_form_translation_stays_plain() {
        let token = token(
            PartOfSpeech::AuxiliaryVerb,
            "ん",
            "ず",
            "не (классическое отрицание)",
        );

        assert!(!token_has_popup(&token));
    }

    #[test]
    fn grammar_labelled_token_keeps_popup() {
        let mut token = token(PartOfSpeech::AuxiliaryVerb, "ませ", "ます", "");
        token.grammar_label = Some("～ません".to_string());

        assert!(token_has_popup(&token));
    }

    /// Contract pin for uwuwu#938: the verified whitelist must be exactly the
    /// surfaces declared in the task — every one opens its popup, a declared
    /// surface without an article stays plain, and the named homonyms never
    /// become clickable. Both adding and removing a surface needs an explicit
    /// update here — that is the point of a verified-only gate.
    #[test]
    fn declared_particle_surface_contract() {
        const DECLARED: &[&str] = &[
            "は",
            "が",
            "を",
            "に",
            "で",
            "と",
            "の",
            "か",
            "よ",
            "ね",
            "も",
            "から",
            "まで",
            "へ",
            "や",
            "けど",
            "けれど",
            "ので",
            "のに",
        ];
        assert_eq!(
            DECLARED, VERIFIED_PARTICLE_SURFACES,
            "verified whitelist drifted from the declared uwuwu#938 contract"
        );
        for surface in DECLARED {
            let token = token(PartOfSpeech::Particle, surface, surface, "статья");
            assert!(
                token_has_popup(&token),
                "declared particle {surface} lost its popup"
            );
        }
        // The article conjunct of the gate: even a verified surface stays
        // plain when the dictionary has no entry for it.
        let no_article = token(PartOfSpeech::Particle, "は", "は", "");
        assert!(
            !token_has_popup(&no_article),
            "verified particle without an article must stay plain"
        );
        for surface in ["な", "さ", "い", "ぜ", "もの"] {
            let token = token(PartOfSpeech::Particle, surface, surface, "статья");
            assert!(
                !token_has_popup(&token),
                "homonym {surface} must stay plain"
            );
        }
    }

    /// The POS conjunct is not redundant: a verified surface reaches the
    /// popup only as a Particle. With another POS the same surface and
    /// article must stay plain — the whitelist alone is not a gate.
    #[test]
    fn verified_surface_with_non_particle_pos_stays_plain() {
        for pos in [
            PartOfSpeech::Suffix,
            PartOfSpeech::AuxiliaryVerb,
            PartOfSpeech::Other,
            PartOfSpeech::Unspecified,
        ] {
            let token = token(pos.clone(), "から", "から", "статья");
            assert!(
                !token_has_popup(&token),
                "verified surface with POS {pos:?} must stay plain"
            );
        }
    }

    /// The first conjunct: vocabulary POS keeps its popup regardless of the
    /// particle whitelist.
    #[test]
    fn vocabulary_word_with_article_opens_popup() {
        let token = token(PartOfSpeech::Noun, "魚", "魚", "рыба");

        assert!(token_has_popup(&token));
    }
}
