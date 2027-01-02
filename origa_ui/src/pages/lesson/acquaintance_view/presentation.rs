//! Presentation body: transition screen and the per-kind slide
//! dispatch with word autoplay.

use super::super::acquaintance_state::{
    AcquaintanceContext, AcquaintanceSlideData, AcquaintanceStage, should_autoplay_word_audio,
};
use super::super::keyboard_handler::is_typing_target;
use super::action_bar::ActionBar;
use super::counter_slide::CounterSlide;
use super::grammar_slide::GrammarSlide;
use super::kanji_slide::KanjiSlide;
use super::word_slide::WordSlide;
use crate::i18n::*;
use crate::ui_components::{Button, ButtonVariant, is_speech_supported, speak_word};
use leptos::prelude::*;
use leptos_use::use_event_listener;

#[component]
pub(super) fn TransitionScreen(ctx: AcquaintanceContext) -> impl IntoView {
    let i18n = use_i18n();
    let ctx_stored = StoredValue::new(ctx);

    let continue_to_reviews = Callback::new(move |_: ()| {
        ctx_stored.get_value().state.update(|state| {
            state.stage = AcquaintanceStage::Inactive;
        });
    });

    // Space = «К повторению» (тот же хендл, что у кнопки).
    let kb_ctx = StoredValue::new(ctx_stored.get_value());
    let kb_continue = continue_to_reviews;
    let _ = use_event_listener(document(), leptos::ev::keydown, move |ev| {
        if is_typing_target(ev.target().as_ref()) {
            return;
        }
        let stage = kb_ctx.get_value().state.get_untracked().stage;
        if stage == AcquaintanceStage::Completed && ev.key() == " " {
            ev.prevent_default();
            kb_continue.run(());
        }
    });

    view! {
        <div
            data-testid="acquaintance-completed"
            class="min-h-[60vh] flex flex-col items-center justify-center text-center gap-4 py-10"
        >
            <div class="font-serif text-4xl text-[var(--fg-black)] leading-snug">
                {move || i18n.get_keys().acquaintance().completed_title().inner().to_string()}
            </div>
            <p class="font-body text-sm text-[var(--fg-muted)] max-w-md leading-relaxed">
                {move || {
                    i18n
                        .get_keys()
                        .acquaintance()
                        .completed_subtitle()
                        .inner()
                        .to_string()
                }}
            </p>
            <Button
                variant=Signal::derive(|| ButtonVariant::Filled)
                on_click=Callback::new(move |_| continue_to_reviews.run(()))
                test_id=Signal::derive(|| "acquaintance-to-reviews-btn".to_string())
            >
                <span>{move || i18n.get_keys().acquaintance().to_reviews().inner().to_string()}</span>
                <span class="kbd-hint">
                    {t!(i18n, lesson.space_key)}
                </span>
            </Button>
        </div>
    }
}

#[component]
pub(super) fn PresentationBody(ctx: AcquaintanceContext) -> impl IntoView {
    let ctx_stored = StoredValue::new(ctx);

    // Автозвук слайда — один на СМЕНУ карты, не на перемонтирование:
    // Memo по card_id не уведомляет подписчиков при том же значении,
    // поэтому связка «retire + замена» (два апдейта: state, затем slides)
    // звучит один раз — новой картой; retired карта не переигрывается
    // (баг-репорт: дубль звука после «Уже знаю»). Пересоздание слайдов
    // без смены карты (полный rebuild slides.set) тоже молчит.
    // Тот же канал, что и автозвук обычного урока (speak_word): сначала
    // CDN pitch-аудио файла, TTS — только fallback (юзер-репорт: в
    // знакомстве звучал TTS вместо аудиофайла). Озвучивается слово
    // словарной карты и паттерн грамматики (паритет с обычным уроком,
    // где вопрос grammar-карты = паттерн); кандзи/счётные беззвучны.
    let is_muted = use_context::<super::super::lesson_state::LessonContext>()
        .map(|lesson_ctx| lesson_ctx.is_muted);
    let autoplay_card_id = Memo::new(move |_| {
        let ctx = ctx_stored.get_value();
        let state = ctx.state.get();
        ctx.slides.get().get(state.slide_index).map(|s| s.card_id())
    });
    Effect::new(move |_| {
        let Some(card_id) = autoplay_card_id.get() else {
            return;
        };
        let ctx = ctx_stored.get_value();
        let muted = is_muted
            .as_ref()
            .map(|signal| signal.get_untracked())
            .unwrap_or(false);
        if !should_autoplay_word_audio(muted, is_speech_supported()) {
            return;
        }
        let text = ctx
            .slides
            .get_untracked()
            .iter()
            .find(|slide| slide.card_id() == card_id)
            .and_then(|slide| slide.audio(AcquaintanceStage::Presentation))
            .map(|(_, text)| text);
        if let Some(text) = text {
            speak_word(&text, 1.0);
        }
    });

    // Динамическая сборка слайда: пересоздаётся на каждом изменении индекса
    // (паттерн lesson_card_renderer).
    let render_slide = move || {
        let ctx = ctx_stored.get_value();
        let state = ctx.state.get();
        let slides = ctx.slides.get();
        let Some(slide) = slides.get(state.slide_index) else {
            return ().into_any();
        };
        match slide {
            AcquaintanceSlideData::Vocabulary {
                word, translations, ..
            } => view! {
                <WordSlide
                    word=word.clone()
                    translations=translations.clone()
                    known_kanji=ctx.known_kanji
                    native_language=ctx.native_language.get_untracked()
                />
            }
            .into_any(),
            AcquaintanceSlideData::Kanji {
                kanji,
                name,
                zones,
                components,
                example_words,
                on_readings,
                kun_readings,
                ..
            } => view! {
                <KanjiSlide
                    kanji=kanji.clone()
                    name=name.clone()
                    zones=zones.clone()
                    components=components.clone()
                    example_words=example_words.clone()
                    on_readings=on_readings.clone()
                    kun_readings=kun_readings.clone()
                    known_kanji=ctx.known_kanji
                    native_language=ctx.native_language.get_untracked()
                />
            }
            .into_any(),
            AcquaintanceSlideData::Grammar {
                pattern,
                short_description,
                how_to_form,
                examples,
                explanation,
                common_mistakes,
                notes,
                ..
            } => view! {
                <GrammarSlide
                    pattern=pattern.clone()
                    short_description=short_description.clone()
                    how_to_form=how_to_form.clone()
                    examples=examples.clone()
                    explanation=explanation.clone()
                    common_mistakes=common_mistakes.clone()
                    notes=notes.clone()
                    known_kanji=ctx.known_kanji
                />
            }
            .into_any(),
            AcquaintanceSlideData::Counter {
                suffix,
                meaning,
                table,
                ..
            } => view! {
                <CounterSlide
                    suffix=suffix.clone()
                    meaning=meaning.clone()
                    table=table.clone()
                />
            }
            .into_any(),
        }
    };

    view! {
        <div
            class="flex flex-col grow"
            data-testid="acquaintance-slide"
            data-card-id=move || {
                let ctx = ctx_stored.get_value();
                let state = ctx.state.get();
                ctx.slides
                    .get()
                    .get(state.slide_index)
                    .map(|slide| slide.card_id().to_string())
                    .unwrap_or_default()
            }
        >
            <div class="flex-1 flex flex-col justify-center py-4 sm:py-6">{render_slide}</div>
            <ActionBar ctx=ctx_stored.get_value() />
        </div>
    }
}
