//! Example-recall companion (#528): the question side shows a textbook
//! sentence using the word — no translation; Space (or the button)
//! reveals the translation FIRST, and only then the learner rates
//! understood / didn't understand (the answer is visible before the
//! self-assessment, same order as every other card). The answer rates
//! the sentence's OWN example card through `on_example_answer` (uwuwu#2992:
//! the buttons and the 1/2 keys share that callback, which advances after
//! the rating lands) — the word owner's FSRS schedule is never touched.
//! Only the load-failed fallback advances rating-free: there is no
//! sentence to rate.
//!
//! Visual etalon: the phrase card — the QUESTION side shows plain
//! furigana (reading only, like every question side); the ANSWER side
//! re-renders the sentence through the token translator (`TranslatorText`)
//! above a divider with the translation under it; the binary rating
//! buttons render BELOW the card exactly like `RatingButtons`. Audio
//! mode (#2253): the question side's main action is a large central
//! Play button inside the card (`data-testid=play`); the compact
//! header button in the tags row above the card shows only on the
//! answer side (and in text mode, as before).

use leptos::prelude::*;
use leptos::task::spawn_local;

use super::LESSON_CARD_CLASS;
use super::reveal_answer_button::RevealAnswerButton;
use crate::i18n::{t, t_string, use_i18n};
use crate::loaders::example_loader::{WordExample, example_audio_path, load_example_detail};
use crate::ui_components::{
    AudioButtons, Button, ButtonVariant, Card, ExampleRubyText, Tag, Text, TextSize,
    TranslatorText, TypographyVariant,
};
use origa::domain::NativeLanguage;

#[component]
pub fn ExampleRecallCard(
    sentence_id: u32,
    /// #528: audio mode (the AudioRecall etalon) — the question side
    /// PLAYS the sentence and hides its text until the reveal.
    #[prop(default = false)]
    audio: bool,
    #[prop(into)] known_kanji: Signal<std::collections::HashSet<char>>,
    show_answer: Signal<bool>,
    on_show_answer: Callback<()>,
    on_advance: Callback<()>,
    on_example_answer: Callback<bool>,
    #[prop(optional, into)] disabled: Signal<bool>,
) -> impl IntoView {
    let i18n = use_i18n();

    let example: RwSignal<Option<WordExample>> = RwSignal::new(None);
    // A failed chunk load (CDN 404, offline, corrupt file) must not turn
    // the card into a dead end: the fallback renders an explicit
    // «unavailable» notice with the advance button, so the lesson always
    // has a way forward.
    let load_failed: RwSignal<bool> = RwSignal::new(false);
    let tts_spoken = RwSignal::new(false);
    spawn_local(async move {
        match load_example_detail(sentence_id).await {
            Ok(detail) => example.set(Some(WordExample {
                detail,
                start: -1,
                end: -1,
            })),
            Err(_) => load_failed.set(true),
        }
    });

    // Auto-speak the sentence once it renders — same as the question side
    // of every other lesson card. Respects the lesson mute toggle when
    // the lesson context is around (headless mounts have none).
    let lesson_ctx = use_context::<super::LessonContext>();
    Effect::new(move |_| {
        let Some(we) = example.get() else {
            return;
        };
        if tts_spoken.get() {
            return;
        }
        tts_spoken.set(true);
        let is_muted = lesson_ctx
            .as_ref()
            .map(|ctx| ctx.is_muted.get_untracked())
            .unwrap_or(false);
        // #528: the generated clip is the primary announcement voice; the
        // shared lesson channel owns the CDN prefetch + TTS degradation.
        if !is_muted {
            crate::ui_components::stop_current_audio();
            let path = example_audio_path(sentence_id);
            let text = we.detail.text.clone();
            spawn_local(async move {
                super::lesson_card::play_cdn_audio_with_tts_fallback(&path, &text).await;
            });
        }
    });

    // Reveal stops the announcement clip (the phrase-card etalon: the
    // question audio does not play over the shown answer).
    {
        let show_answer_stop = show_answer;
        Effect::new(move |_| {
            if show_answer_stop.get() {
                crate::ui_components::stop_current_audio();
            }
        });
    }

    // Unmount teardown (the LessonCard/AudioRecall contract): a card left
    // mid-clip must not keep playing over the next card — its own stop
    // waits for a network round-trip (lazy chunk load), leaving a
    // two-voices window otherwise.
    on_cleanup(|| {
        crate::ui_components::stop_current_audio();
    });

    let sentence_class = Signal::derive(|| "text-2xl leading-relaxed".to_string());
    let sentence_test_id = Signal::derive(|| "lesson-example-sentence".to_string());

    view! {
        // Tags row above the card — the shared lesson-card pattern:
        // the card-type tag on the left, the sentence audio button at
        // the TOP-RIGHT corner. #2253: in audio mode the question
        // side's main action moved INTO the card (the central `play`
        // button below), so the header button shows there only on
        // the answer side — one main action per side, like the audio
        // trainer. Text mode keeps the header button as before.
        <div class="flex items-center gap-2 flex-wrap min-w-0 mb-2 px-1">
            <Tag>{t!(i18n, lesson.example_tag)}</Tag>
        </div>

        <Card
            class=Signal::derive(|| LESSON_CARD_CLASS.to_string())
            shadow=Signal::derive(|| true)
            test_id=Signal::derive(|| "lesson-example-recall-card".to_string())
        >
            // Header replay INSIDE the card, top-right (#2647 slice 9);
            // the central play stays the question-side core action.
            <Show when=move || {
                example.get().is_some() && !(audio && !show_answer.get())
            }>
                <div class="absolute top-2 right-2">
                    {move || {
                        // The enclosing `Show` gates this closure on the example.
                        let we = example.get()?;
                        Some(view! {
                            <AudioButtons
                                text=we.detail.text
                                // #528: generated IndexTTS clip (immutable
                                // CDN opus); speech synthesis stays the
                                // degradation path on prefetch failure.
                                audio_path=Some(example_audio_path(sentence_id))
                                test_id=Signal::derive(|| "lesson-example-audio".to_string())
                            />
                        }
                        .into_any())
                    }}
                </div>
            </Show>
            <div
                class="flex-1 flex flex-col justify-center text-center"
                data-testid="lesson-example-recall"
            >
                {move || {
                    if load_failed.get() {
                        return view! {
                            <div
                                class="example-recall-unavailable"
                                data-testid="lesson-example-unavailable"
                            >
                                <Text size=TextSize::Default variant=TypographyVariant::Muted>
                                    {t!(i18n, lesson.example_unavailable)}
                                </Text>
                            </div>
                        }
                        .into_any();
                    }
                    let Some(we) = example.get() else {
                        return ().into_any();
                    };
                    let translation = we
                        .detail
                        .translation(&lesson_language())
                        .unwrap_or_default()
                        .to_string();

                    if !show_answer.get() {
                        // Question side. Audio mode (the AudioRecall
                        // etalon): only the sound — the sentence plays
                        // (auto-TTS + the speaker button) and its text
                        // stays hidden until the reveal.
                        if audio {
                            // #2253: the central Play button lives INSIDE
                            // the card under the listen copy — the same
                            // AudioButtons component (generation guard +
                            // TTS fallback) as the header button, just
                            // large and centered (`data-testid=play`).
                            // Autoplay on mount is unchanged above; this
                            // button is the explicit replay.
                            return view! {
                                <div class="example-recall-ja" data-testid="lesson-example-ja">
                                    <Text size=TextSize::Default variant=TypographyVariant::Muted>
                                        {t!(i18n, lesson.example_listen)}
                                    </Text>
                                    <div class="mt-4 flex justify-center">
                                        <AudioButtons
                                            text=we.detail.text
                                            audio_path=Some(example_audio_path(sentence_id))
                                            class=Signal::derive(|| "example-audio-play".to_string())
                                            test_id=Signal::derive(|| "play".to_string())
                                        />
                                    </div>
                                </div>
                            }
                            .into_any();
                        }
                        // Text mode: context ruby — a QUESTION side
                        // reads, it does not parse (the token translator
                        // waits for the answer, like the phrase cards).
                        // The chunk's ruby pairs carry the CONTEXT
                        // reading (頭→あたま), so the same sentence reads
                        // the same on every screen; no highlight here —
                        // the recall card belongs to the sentence, not
                        // to a word card.
                        let known = known_kanji.get();
                        return view! {
                            <div class="example-recall-ja" data-testid="lesson-example-ja">
                                <ExampleRubyText
                                    text=we.detail.text.clone()
                                    ruby=we.detail.ruby.clone()
                                    known_kanji=known
                                    highlight=(-1, -1)
                                    class=sentence_class
                                />
                            </div>
                        }
                        .into_any();
                    }
                    // Answer side: the token-translator sentence +
                    // divider + the translation (the LessonCardAnswer
                    // phrase etalon).
                    view! {
                        <div class="example-recall-ja" data-testid="lesson-example-ja">
                            <TranslatorText
                                text=we.detail.text.clone()
                                class=sentence_class
                                test_id=sentence_test_id
                            />
                        </div>
                        <div class="border-t border-[var(--border-light)] pt-4 mt-4">
                            <div class="max-w-max mx-auto">
                                <Text size=TextSize::Large variant=TypographyVariant::Primary>
                                    {translation}
                                </Text>
                            </div>
                        </div>
                    }
                    .into_any()
                 }}

                // The reveal belongs to the centered group (the
                // LessonCardShell etalon: content + reveal center
                // together, #822). A separate flex child of the Card
                // pinned the button to the bottom edge and dragged the
                // sentence off-center — the exact regression #856
                // reintroduced by an auto-merge; keep the wasm guard
                // (example reveal inside the centered container) green.
                <Show when=move || !show_answer.get() && !load_failed.get() && example.get().is_some()>
                    <div class="mt-4 flex justify-center">
                        <RevealAnswerButton
                            test_id="lesson-example-reveal"
                            label=Signal::derive(move || {
                                t_string!(i18n, lesson.example_reveal_translation).to_string()
                            })
                            on_click=on_show_answer
                        />
                    </div>
                </Show>
            </div>
        </Card>

        // Binary self-assessment BELOW the card — the RatingButtons
        // etalon: «didn't understand [1]» (default) on the left,
        // «understood [2]» (olive) on the right. Each choice rates the
        // example through `on_example_answer` (the same callback the
        // 1/2 keys fire, uwuwu#2992); that callback advances the lesson
        // after the rating lands — the buttons never advance directly.
        {move || {
            if load_failed.get() {
                return view! {
                    <Button
                        variant=Signal::derive(|| ButtonVariant::Filled)
                        on_click=Callback::new(move |_| on_advance.run(()))
                        test_id=Signal::derive(|| "lesson-example-next".to_string())
                        class=Signal::derive(|| "mt-4".to_string())
                    >
                        {t!(i18n, lesson.next)}
                    </Button>
                }
                .into_any();
            }
            if !show_answer.get() {
                return ().into_any();
            }
            view! {
                <div
                    class="grid grid-cols-2 gap-3 mt-4"
                    data-testid="lesson-example-recall-actions"
                >
                    <Button
                        variant=Signal::derive(|| ButtonVariant::Default)
                        on_click=Callback::new(move |_| on_example_answer.run(false))
                        disabled=disabled
                        test_id=Signal::derive(|| "lesson-example-not-understood".to_string())
                    >
                        {t!(i18n, lesson.example_recall_not_understood)}
                        <span class="kbd-hint">"[1]"</span>
                    </Button>
                    <Button
                        variant=Signal::derive(|| ButtonVariant::Olive)
                        on_click=Callback::new(move |_| on_example_answer.run(true))
                        disabled=disabled
                        test_id=Signal::derive(|| "lesson-example-understood".to_string())
                    >
                        {t!(i18n, lesson.example_recall_understood)}
                        <span class="kbd-hint">"[2]"</span>
                    </Button>
                </div>
            }
            .into_any()
        }}
    }
}

/// The translation line follows the app locale; the lesson context
/// carries it and is always present in the real lesson mount.
fn lesson_language() -> NativeLanguage {
    use_context::<super::LessonContext>()
        .map(|ctx| ctx.native_language.get_untracked())
        .unwrap_or(NativeLanguage::English)
}
