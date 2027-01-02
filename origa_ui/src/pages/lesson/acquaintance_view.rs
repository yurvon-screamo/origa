use super::acquaintance_keyboard::{AcquaintanceKeyAction, resolve_key_action};
use super::acquaintance_slides::build_acquaintance_slides;
use super::acquaintance_state::{
    AcquaintanceContext, AcquaintanceSlideData, AcquaintanceStage, audio_button_visible,
    should_autoplay_word_audio,
};
use super::card_type::CardType as UiCardType;
use super::hand_progress_strip::{HandProgressStrip, presentation_fill};
use super::kanji_card_details::{ComponentDisplay, KanjiCardDetails};
use super::keyboard_handler::is_typing_target;
use super::training_view::TrainingBody;
use super::word_example_line::WordExampleLine;
use crate::i18n::*;
use crate::pages::grammar::nuances_section::NuancesSection;
use crate::ui_components::{
    AudioButtons, Button, ButtonVariant, Card, ConfirmModal, FuriganaText, KanjiAnimation,
    KanjiTileGlyph, MarkdownText, MarkdownVariant, ReadingItem, Tag, WordTranslations,
    example_fences_to_paragraphs, is_speech_supported, speak_word,
};
use leptos::prelude::*;
use leptos::task::spawn_local;
use leptos_use::use_event_listener;
use origa::dictionary::grammar::{CommonMistake, NuanceNote};
use origa::dictionary::kanji_components::StrokeTile;
use origa::domain::NativeLanguage;
use origa::traits::UserRepository;
use origa::use_cases::{MarkCardAsKnownUseCase, TakeAcquaintanceReplacementUseCase};
use std::collections::HashSet;
use ulid::Ulid;

/// Маппинг доменного типа карты на UI-тип с лейблом и цветом тега
/// (как в онбординге — CardType::label + tag_variant).
fn ui_card_type(card_type: origa::domain::CardType) -> UiCardType {
    match card_type {
        origa::domain::CardType::Vocabulary => UiCardType::Vocabulary,
        origa::domain::CardType::Kanji => UiCardType::Kanji,
        origa::domain::CardType::Grammar => UiCardType::Grammar,
        origa::domain::CardType::Phrase => UiCardType::Phrase,
        origa::domain::CardType::Counter => UiCardType::Counter,
        origa::domain::CardType::Example => UiCardType::Example,
    }
}

/// Префаза руки знакомства на странице урока: показ, тренировка.
/// Итогового экрана нет — закрытая рука сразу открывает ревью (F-итерация).
#[component]
pub fn AcquaintanceView() -> impl IntoView {
    let ctx_stored = StoredValue::new(expect_context::<AcquaintanceContext>());
    let i18n = use_i18n();

    let phase_label = Signal::derive(move || {
        let ctx = ctx_stored.get_value();
        match ctx.state.with(|state| state.stage) {
            AcquaintanceStage::Presentation => i18n
                .get_keys()
                .acquaintance()
                .phase_presentation()
                .inner()
                .to_string(),
            AcquaintanceStage::Training => i18n
                .get_keys()
                .acquaintance()
                .phase_training()
                .inner()
                .to_string(),
            AcquaintanceStage::Completed | AcquaintanceStage::Inactive => String::new(),
        }
    });

    // Тип текущей карты: в показе — слайд по индексу, в тренировке —
    // карта из отдельного сигнала контекста. Шапка показывает его вторым
    // тегом.
    let current_card_type = Signal::derive(move || {
        let ctx = ctx_stored.get_value();
        let state = ctx.state.get();
        let card_id = match state.stage {
            AcquaintanceStage::Presentation => ctx
                .slides
                .get()
                .get(state.slide_index)
                .map(|slide| slide.card_id()),
            _ => ctx.current_card.get(),
        }?;
        let hand = state.hand?;
        hand.entry(card_id).map(|entry| entry.card_type())
    });

    let card_type_tag = Signal::derive(move || current_card_type.get().map(ui_card_type));

    // Японское слово текущей карты и его часть речи — для POS-тега в
    // шапке (кнопка озвучки и автозвук живут в AcquaintanceHeaderStrip
    // и PresentationBody соответственно).
    let current_slide = Signal::derive(move || {
        let ctx = ctx_stored.get_value();
        let state = ctx.state.get();
        match state.stage {
            AcquaintanceStage::Presentation => ctx.slides.get().get(state.slide_index).cloned(),
            _ => ctx.current_card.get().and_then(|card_id| {
                ctx.slides
                    .get()
                    .iter()
                    .find(|s| s.card_id() == card_id)
                    .cloned()
            }),
        }
    });
    let pos_tag_label = Signal::derive(move || {
        current_slide
            .get()
            .and_then(|slide| slide.pos_label().map(str::to_string))
    });

    // Озвучка текущей карты: (вид, текст) — единый аксессор слайда.
    // В показе — слайд по индексу, в тренировке — карта из сигнала
    // контекста. Слово — у словарной карты, паттерн — у грамматики в
    // показе, фронт-пример — у грамматики в тренировке; беззвучные карты
    // дают None.
    let current_audio = Signal::derive(move || {
        let ctx = ctx_stored.get_value();
        let state = ctx.state.get();
        let card_id = match state.stage {
            AcquaintanceStage::Presentation => ctx
                .slides
                .get()
                .get(state.slide_index)
                .map(|slide| slide.card_id()),
            _ => ctx.current_card.get(),
        }?;
        ctx.slides
            .get()
            .iter()
            .find(|slide| slide.card_id() == card_id)
            .and_then(|slide| slide.audio(state.stage))
    });

    // Кнопка озвучки видна, когда японская строка карты не подсказывает
    // ответ: у слов Reverse-фронт и аудио-фронт Forward (до раскрытия)
    // прячут её; грамматика (JP-строка фронта) видна всегда — кнопка тоже;
    // беззвучные карты (кандзи/счётные) кнопку не получают.
    let audio_visible = Signal::derive(move || {
        let ctx = ctx_stored.get_value();
        let state = ctx.state.get();
        let Some((voiced, _)) = current_audio.get() else {
            return false;
        };
        audio_button_visible(
            state.stage,
            state.hand.as_ref().and_then(|hand| hand.subphase()),
            ctx.audio_front.get(),
            ctx.showing_answer.get(),
            Some(voiced),
        )
    });

    view! {
        <div data-testid="acquaintance-view" class="relative px-0.5 sm:px-1 py-1 sm:py-2 flex flex-col grow">
            <Show when=move || {
                let ctx = ctx_stored.get_value();
                ctx.state.get().stage != AcquaintanceStage::Completed
            }>
            <div class="flex items-center gap-2 flex-wrap min-w-0 mb-2">
                // Один плоский flex-wrap контейнер (паттерн LessonCardTags):
                // теги переносятся по одному, а не как один атомарный блок.
                // Кнопка озвучки живёт НЕ здесь — внутри карточки, правый
                // верхний угол (перенос строки ей больше не грозит).
                <Tag test_id=Signal::derive(|| "acquaintance-phase-tag".to_string())>
                    {move || phase_label.get()}
                </Tag>
                <Show when=move || card_type_tag.get().is_some()>
                    <Tag
                        variant=Signal::derive(move || {
                            card_type_tag.get().map(|t| t.tag_variant()).unwrap_or_default()
                        })
                        test_id=Signal::derive(|| "acquaintance-card-type-tag".to_string())
                    >
                        {move || {
                            card_type_tag
                                .get()
                                .map(|t| t.label(&i18n))
                                .unwrap_or_default()
                        }}
                    </Tag>
                </Show>
                <Show when=move || pos_tag_label.get().is_some()>
                    <Tag test_id=Signal::derive(|| "acquaintance-pos-tag".to_string())>
                        {move || pos_tag_label.get().unwrap_or_default()}
                    </Tag>
                </Show>
            </div>
            </Show>

            <Show when=move || {
                let ctx = ctx_stored.get_value();
                ctx.state.get().stage == AcquaintanceStage::Completed
            }>
                // anima-page-fade: экран завершения появляется мягким
                // входом, а не мгновенной заменой тренировочной карты
                // (юзер-репорт о резком появлении окна).
                <Card
                    class=Signal::derive(|| "p-6 mb-4 anima-page-fade".to_string())
                    test_id=Signal::derive(|| "acquaintance-completed-card".to_string())
                >
                    <TransitionScreen ctx=ctx_stored.get_value() />
                </Card>
            </Show>

            // Бумажная подложка — та же, что у карточек обычного урока
            // (LESSON_CARD_CLASS + card-shadow): рассинхрон стилей знакомства
            // и урока устранён, показ и тренировка выглядят одним продуктом.
            // На Completed не монтируется: карточек тел нет, иначе снизу
            // остается пустая подложка (баг-репорт о двух подложках).
            <Show when=move || {
                let ctx = ctx_stored.get_value();
                ctx.state.get().stage != AcquaintanceStage::Completed
            }>
                <Card
                    class=Signal::derive(|| super::LESSON_CARD_CLASS.to_string())
                    shadow=Signal::derive(|| true)
                    test_id=Signal::derive(|| "acquaintance-card-root".to_string())
                >
                    <Show when=move || {
                        let ctx = ctx_stored.get_value();
                        ctx.state.get().stage == AcquaintanceStage::Presentation
                    }>
                        <PresentationBody ctx=ctx_stored.get_value() />
                    </Show>
                    <Show when=move || {
                        let ctx = ctx_stored.get_value();
                        ctx.state.get().stage == AcquaintanceStage::Training
                    }>
                        <TrainingBody ctx=ctx_stored.get_value() />
                    </Show>

                    // Кнопка озвучки — правый верхний угол КАРТОЧКИ
                    // (владелец, 21.11: «внутрь карточки, правый верхний
                    // угол»). Прежний дом — ряд чипов над карточкой: там
                    // flex-wrap при нехватке ширины (мобайл) уносил кнопку
                    // на собственную строку над карточкой — вне связки с
                    // ней (баг-репорт 11.11). Видимость — тот же сигнал
                    // audio_visible: на аудио-фронте тренировки угловой
                    // кнопки нет (там своя центральная replay-кнопка), на
                    // стороне ответа она возвращается. Замыкание по тексту
                    // карты: AudioButtons берёт текст при монтировании,
                    // смена карты пересоздаёт кнопку (паттерн
                    // lesson_card_header).
                    {move || {
                        current_audio
                            .get()
                            .filter(|_| audio_visible.get())
                            .map(|(_, text)| {
                                view! {
                                    <div class="absolute top-2 right-2">
                                        <AudioButtons
                                            text=text
                                            audio_path=None
                                            test_id=Signal::derive(|| {
                                                "acquaintance-audio-btn".to_string()
                                            })
                                        />
                                    </div>
                                }
                            })
                    }}
                </Card>
            </Show>
        </div>
    }
}

/// Полоса руки в общем хедере урока: во время знакомства LessonProgress
/// скрыт, его место занимает полоса руки — прогресс не съедает полезную
/// высоту карточки. Кнопка озвучки живёт НЕ здесь, а в ряду тегов
/// AcquaintanceView: появляясь рядом с полосой, она меняла ширину
/// контейнера и полоса прыгала между картами (баг-репорт).
#[component]
pub(crate) fn AcquaintanceHeaderStrip() -> impl IntoView {
    let i18n = use_i18n();
    let ctx_stored = StoredValue::new(expect_context::<AcquaintanceContext>());

    let total = Signal::derive(move || {
        let ctx = ctx_stored.get_value();
        ctx.state
            .with(|state| state.hand.as_ref().map(|h| h.len()).unwrap_or(0))
    });

    // Прогресс полосы — единственный индикатор во время знакомства:
    // в показе ячейки заполняются по пройденным слайдам, в тренировке —
    // успешными ответами каждой карты в текущей подфазе.
    let progress = Signal::derive(move || {
        let ctx = ctx_stored.get_value();
        let state = ctx.state.get();
        let Some(hand) = state.hand.as_ref() else {
            return Vec::new();
        };
        let subphase = hand.subphase();
        if state.stage == AcquaintanceStage::Presentation {
            return presentation_fill(hand.len(), state.slide_index)
                .into_iter()
                .zip(hand.presentation_order().iter())
                .map(|(fill, card_id)| {
                    // Выведенная («Уже знаю») карта схлопывает ячейку.
                    if hand.entry(*card_id).is_some_and(|entry| entry.is_retired()) {
                        u8::MAX
                    } else {
                        fill
                    }
                })
                .collect();
        }
        hand.presentation_order()
            .iter()
            .map(|card_id| match hand.entry(*card_id) {
                Some(entry) if entry.is_retired() => u8::MAX,
                Some(entry) => entry.progress_in(subphase),
                None => 0,
            })
            .collect()
    });

    // Видимая подпись полосы — только позиция показа на этапе
    // презентации; на тренировке ячейки говорят сами (uwuwu#3495).
    let strip_label = Signal::derive(move || {
        let ctx = ctx_stored.get_value();
        let state = ctx.state.get();
        let Some(hand) = state.hand.as_ref() else {
            return String::new();
        };
        let total = hand.len();
        let keys = i18n.get_keys().acquaintance();
        match state.stage {
            AcquaintanceStage::Presentation => format!(
                "{} {}/{}",
                keys.strip_presentation().inner(),
                (state.slide_index + 1).min(total.max(1)),
                total
            ),
            AcquaintanceStage::Training => String::new(),
            AcquaintanceStage::Completed | AcquaintanceStage::Inactive => String::new(),
        }
    });

    // Имя полосы для скринридера: на тренировке видимой подписи нет,
    // поэтому имя даёт отдельный сигнал (uwuwu#3495).
    let strip_aria = Signal::derive(move || match ctx_stored.get_value().state.get().stage {
        AcquaintanceStage::Presentation => strip_label.get(),
        AcquaintanceStage::Training => i18n
            .get_keys()
            .acquaintance()
            .strip_training()
            .inner()
            .to_string(),
        AcquaintanceStage::Completed | AcquaintanceStage::Inactive => String::new(),
    });

    view! {
        <HandProgressStrip total progress label=strip_label aria_label=strip_aria />
    }
}

/// Переходный экран «Знакомство завершено → к повторению»: одно понятное
/// действие между тренировкой и ревью. Space — тот же хендл, что кнопка
/// с kbd-хинтом на кнопке.
#[component]
fn TransitionScreen(ctx: AcquaintanceContext) -> impl IntoView {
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
fn PresentationBody(ctx: AcquaintanceContext) -> impl IntoView {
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
    let is_muted =
        use_context::<super::lesson_state::LessonContext>().map(|lesson_ctx| lesson_ctx.is_muted);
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

/// Headline size for a presented word (uwuwu#3104, tester fail): a long
/// single-token word such as 朝鮮民主主義人民共和国 at text-5xl is wider
/// than the card on a phone width and its ruby cannot wrap
/// (`.furigana-ruby` nowrap, #2564), so it ran past the card edge. On
/// narrow screens the size steps down with word length so the whole word
/// fits; on wider screens the display size stays, where long words wrap
/// between tokens instead (the lesson BDD pins that wrap from 640px up).
fn word_headline_size(word: &str) -> &'static str {
    match word.chars().count() {
        0..=5 => "text-5xl",
        6..=7 => "text-5xl max-sm:text-4xl",
        8..=10 => "text-5xl max-sm:text-3xl",
        11..=14 => "text-5xl max-sm:text-2xl",
        _ => "text-5xl max-sm:text-xl",
    }
}

/// Class line of a presented word headline: serif, the length-based size
/// and the shared word-presentation rules.
pub(super) fn word_headline_class(word: &str) -> String {
    format!(
        "font-serif {} text-[var(--fg-black)] word-presentation",
        word_headline_size(word)
    )
}

#[component]
fn WordSlide(
    word: String,
    translations: Vec<String>,
    known_kanji: RwSignal<HashSet<char>>,
    native_language: NativeLanguage,
) -> impl IntoView {
    let word_stored = StoredValue::new(word.clone());
    let translations_stored = StoredValue::new(translations.clone());
    let i18n = use_i18n();

    view! {
        <div class="text-center space-y-4" data-testid="acquaintance-word-slide">
            <p class=format!("{} leading-tight", word_headline_class(&word))>
                <FuriganaText
                    text=word_stored.get_value()
                    known_kanji=known_kanji.get_untracked()
                    native_language=native_language
                    with_kanji_tooltip=true
                />
            </p>
            <div class="pt-2">
                <Show
                    when=move || !translations_stored.get_value().is_empty()
                    fallback=move || {
                        view! {
                            <p
                                class="font-body text-sm text-[var(--fg-black)]"
                                data-testid="acquaintance-no-translation"
                            >
                                {t!(i18n, common.no_translation)}
                            </p>
                        }
                    }
                >
                    <WordTranslations
                        translations=Signal::derive(move || translations_stored.get_value())
                        test_id=Signal::derive(|| "acquaintance-translations".to_string())
                    />
                </Show>
            </div>
            <WordExampleLine
                word=word_stored.get_value()
                prominent=true
                known_kanji=known_kanji.get_untracked()
                native_language=native_language
            />
        </div>
    }
}

#[allow(clippy::too_many_arguments)]
#[component]
fn KanjiSlide(
    kanji: String,
    name: String,
    zones: Vec<StrokeTile>,
    components: Option<Vec<ComponentDisplay>>,
    example_words: Option<Vec<(String, String)>>,
    on_readings: Option<Vec<ReadingItem>>,
    kun_readings: Option<Vec<ReadingItem>>,
    known_kanji: RwSignal<HashSet<char>>,
    native_language: NativeLanguage,
) -> impl IntoView {
    view! {
        <div class="text-center" data-testid="acquaintance-kanji-slide">
            // Статичный знак рядом с анимацией черт: на
            // сложных кандзи анимация не даёт зафиксировать форму —
            // статичная версия остаётся для фокуса, анимация показывает
            // порядок черт. Колонки не стекаются: глиф + анимация (109px)
            // + зазор влезают в мобильную ширину карточки.
            <div class="flex items-center justify-center gap-6 sm:gap-10">
                <p
                    class="font-serif text-6xl sm:text-8xl text-[var(--fg-black)] leading-none"
                    data-testid="acquaintance-kanji-static"
                >
                    {kanji.clone()}
                </p>
                <KanjiAnimation
                    kanji=kanji.clone()
                    fallback=None
                    test_id=Signal::derive(|| "acquaintance-kanji-animation".to_string())
                />
            </div>
            // uwuwu #3481: the tiles the constructor step will ask for,
            // each in its place and size — shown here so it never asks cold.
            <Show when={let zone_count = zones.len(); move || zone_count >= 2}>
                <div
                    data-testid="acquaintance-kanji-zones"
                    class="flex items-stretch justify-center gap-2 mt-4"
                >
                    {zones
                        .iter()
                        .map(|tile| {
                            view! {
                                <div
                                    data-testid="acquaintance-kanji-zone"
                                    class="border-2 border-dashed border-[var(--fg-muted)] p-2 flex items-center justify-center"
                                >
                                    <KanjiTileGlyph
                                        strokes=tile.strokes.clone()
                                        frame=tile.frame
                                        class="w-9 h-9 text-[var(--fg-black)]"
                                    />
                                </div>
                            }
                        })
                        .collect::<Vec<_>>()}
                </div>
            </Show>
            <KanjiCardDetails
                kanji
                name
                components
                example_words
                on_readings
                kun_readings
                known_kanji=known_kanji.get_untracked()
                native_language=native_language
            />
        </div>
    }
}

#[component]
#[allow(clippy::too_many_arguments)]
fn GrammarSlide(
    pattern: String,
    short_description: String,
    how_to_form: String,
    examples: String,
    explanation: String,
    common_mistakes: Vec<CommonMistake>,
    notes: Vec<NuanceNote>,
    known_kanji: RwSignal<HashSet<char>>,
) -> impl IntoView {
    let stored_pattern = StoredValue::new(pattern);
    let stored_short = StoredValue::new(short_description);
    let stored_how_to = StoredValue::new(how_to_form);
    let stored_examples = StoredValue::new(examples);
    let stored_explanation = StoredValue::new(explanation);
    let stored_mistakes = StoredValue::new(common_mistakes);
    let stored_notes = StoredValue::new(notes);
    let kk = known_kanji.get_untracked();
    let kk_for_how_to = kk.clone();
    let kk_for_examples = kk.clone();
    let kk_for_explanation = kk.clone();
    let kk_for_nuances = kk.clone();
    view! {
        <div class="space-y-4" data-testid="acquaintance-grammar-slide">
            // Паттерн — визуальный якорь слайда (тот же вес, что слово на
            // WordSlide): крупный serif. Локализованное описание — вторичная
            // mono-строка (K-итерация: раньше заголовок-описание был
            // text-3xl, а японский знак под ним — неразборным text-sm).
            <p class="font-serif text-4xl text-[var(--fg-black)] leading-snug word-presentation">
                {stored_pattern.get_value()}
            </p>
            <p class="font-body text-lg text-[var(--fg-muted)]">
                {stored_short.get_value()}
            </p>
            // Определение (explanation) идёт сразу за коротким описанием:
            // таблицы образования и примеры до объяснения не давали
            // понять, что за конструкция (юзер-репорт). Порядок блоков —
            // фиксирован тестом.
            <Show when=move || !stored_explanation.get_value().is_empty()>
                <div data-testid="acquaintance-grammar-explanation">
                    <MarkdownText
                        content=Signal::derive(move || stored_explanation.get_value())
                        known_kanji=kk_for_explanation.clone()
                        variant=Signal::derive(|| MarkdownVariant::Default)
                    />
                </div>
            </Show>
            <Show when=move || !stored_how_to.get_value().is_empty()>
                <div
                    class="border border-[var(--border-light)] bg-[var(--bg-warm)] p-4"
                    data-testid="acquaintance-grammar-how-to-form"
                >
                    <MarkdownText
                        content=Signal::derive(move || stored_how_to.get_value())
                        known_kanji=kk_for_how_to.clone()
                        variant=Signal::derive(|| MarkdownVariant::Compact)
                        class=Signal::derive(|| "markdown-table-scroll".to_string())
                    />
                </div>
            </Show>
            <Show when=move || !stored_examples.get_value().is_empty()>
                <div data-testid="acquaintance-grammar-examples">
                    <MarkdownText
                        content=Signal::derive(move || {
                            example_fences_to_paragraphs(&stored_examples.get_value())
                        })
                        known_kanji=kk_for_examples.clone()
                        variant=Signal::derive(|| MarkdownVariant::Default)
                    />
                </div>
            </Show>
            <Show
                when=move || {
                    !stored_mistakes.get_value().is_empty() || !stored_notes.get_value().is_empty()
                }
            >
                <NuancesSection
                    common_mistakes=stored_mistakes.get_value()
                    notes=stored_notes.get_value()
                    known_kanji=kk_for_nuances.clone()
                    test_id=Signal::derive(|| "acquaintance-grammar-nuances".to_string())
                />
            </Show>
        </div>
    }
}

/// Action bar фазы показа: слева «Уже знаю» (Ghost → общий ConfirmModal),
/// справа «Дальше».
#[component]
fn ActionBar(ctx: AcquaintanceContext) -> impl IntoView {
    let i18n = use_i18n();
    let confirm_open = RwSignal::new(false);

    let advance = Callback::new(move |_: ()| {
        ctx.state.update(|state| {
            if state.advance_presentation() {
                state.stage = AcquaintanceStage::Training;
            }
        });
    });

    let mark_known_and_advance = {
        let ctx = ctx.clone();
        Callback::new(move |card_id: Ulid| {
            let mut complete_now = false;
            ctx.state.update(|state| {
                state.skipped_ids.insert(card_id);
                // Карта выбывает из руки: критерий считается выполненным,
                // тренировка и подфазы её больше не ждут.
                if let Some(hand) = state.hand.as_mut() {
                    hand.retire_card(card_id);
                }
                if state.advance_presentation() {
                    // Активных карт не осталось — рука закрывается без тренировки:
                    // сценарий «все карты отмечены известными».
                    complete_now = !state.hand.as_ref().is_some_and(|hand| {
                        hand.presentation_order()
                            .iter()
                            .any(|id| hand.entry(*id).is_some_and(|e| !e.is_retired()))
                    });
                    if !complete_now {
                        state.stage = AcquaintanceStage::Training;
                    }
                }
            });
            if complete_now {
                ctx.complete_hand();
            }
        })
    };

    let repo_stored = StoredValue::new(ctx.repository.clone());
    // Защита от двойного клика «Да, знаю» на время асинхронной записи.
    let known_in_flight = RwSignal::new(false);
    // Dispose-сентинел ActionBar: true после смерти owner'а этого монтирования
    // (паттерн content.rs / ocr ctx.disposed).
    let disposed = StoredValue::new(());
    let on_yes_know = {
        let ctx_for_replace = ctx.clone();
        let i18n_for_replace = i18n;
        Callback::new(move |_: ()| {
            if known_in_flight.get_untracked() {
                return;
            }
            let index = ctx.state.get_untracked().slide_index;
            let Some(card_id) = ctx
                .slides
                .get_untracked()
                .get(index)
                .map(|slide| slide.card_id())
            else {
                return;
            };
            known_in_flight.set(true);
            let repo = repo_stored.get_value();
            // Split-lifetime task (disposed-signal fix): the mark-known
            // use case is user intent and must commit even if the user
            // leaves the lesson mid-save — so the task stays unscoped.
            // Everything after the first await is UI for THIS mount only;
            // each `disposed` guard below fences the post-await signal
            // reads (state/native_language) that used to panic with
            // "Tried to access a reactive value that has already been
            // disposed" when the task outlived the page.
            spawn_local(async move {
                // «Уже знаю» идёт существующим механизмом mark-as-known и не
                // тратит дневной лимит.
                if let Err(e) = MarkCardAsKnownUseCase::new(&repo).execute(card_id).await {
                    tracing::error!("Mark-as-known failed for {card_id}: {e}");
                }

                // Дальше — только UI этого монтирования: замена карты в руке
                // и пересборка слайдов. Страница умерла — выходим до чтений.
                if disposed.is_disposed() {
                    return;
                }

                // Замена: слот выбывшей карты занимает новая карта из пула —
                // рука не уменьшается («Уже знаю»).
                let exclude: Vec<Ulid> = ctx_for_replace
                    .state
                    .get_untracked()
                    .hand
                    .as_ref()
                    .map(|hand| hand.presentation_order())
                    .unwrap_or_default();
                let jlpt_content = crate::loaders::get_jlpt_content();
                let replacement = match TakeAcquaintanceReplacementUseCase::new(&repo)
                    .execute(jlpt_content, &exclude)
                    .await
                {
                    Ok(replacement) => replacement,
                    // Деградация до «пула пуст» обязана оставлять след:
                    // иначе прод-инцидент «замена не работает» недиагностируем.
                    Err(e) => {
                        tracing::error!("Acquaintance replacement lookup failed: {e}");
                        None
                    },
                };

                if disposed.is_disposed() {
                    return;
                }

                let Some((new_id, new_type)) = replacement else {
                    // Пул пуст: прежнее поведение — карта выбывает, рука
                    // уменьшается.
                    mark_known_and_advance.run(card_id);
                    known_in_flight.set(false);
                    return;
                };

                // update() (не try_update): Memo-гейт шапки уже защищает от
                // перемонтирования, а подписчики (полоса/теги) получают
                // уведомление о замене честно.
                ctx_for_replace.state.update(|state| {
                    let outcome = state
                        .hand
                        .as_mut()
                        .map(|hand| hand.offer_replacement(card_id, new_id, new_type));
                    if let Some(Err(e)) = outcome {
                        tracing::error!("Acquaintance replacement rejected: {e}");
                    }
                });
                let replaced = ctx_for_replace.state.with_untracked(|state| {
                    state
                        .hand
                        .as_ref()
                        .is_some_and(|hand| hand.entry(new_id).is_some())
                });
                if !replaced {
                    mark_known_and_advance.run(card_id);
                    known_in_flight.set(false);
                    return;
                }

                // Слайд новой карты — на месте выбывшей: юзер остаётся на
                // позиции и знакомится с новой картой сразу.
                if let Ok(Some(user)) = repo.get_current_user().await {
                    if disposed.is_disposed() {
                        return;
                    }
                    let order = ctx_for_replace
                        .state
                        .get_untracked()
                        .hand
                        .map(|hand| hand.presentation_order())
                        .unwrap_or_default();
                    let slides = build_acquaintance_slides(
                        &user,
                        &order,
                        ctx_for_replace.native_language.get_untracked(),
                        &i18n_for_replace,
                    );
                    ctx_for_replace.slides.set(slides);
                }
                known_in_flight.set(false);
            });
            confirm_open.set(false);
        })
    };

    // Space = «Дальше» в показе.
    let kb_ctx = StoredValue::new(ctx.clone());
    // Окно финиша (все карты выведены, рука закрывается): кнопки показа
    // скрыты, Space не листает — иначе advance при пустой активной руке
    // уводил бы в пустую тренировку поверх ждущего экрана завершения.
    let hand_finishing = Signal::derive(move || {
        let ctx = kb_ctx.get_value();
        ctx.state.with(|state| state.hand_finishing)
    });
    let _ = use_event_listener(document(), leptos::ev::keydown, move |ev| {
        if is_typing_target(ev.target().as_ref()) {
            return;
        }
        let ctx = kb_ctx.get_value();
        if ctx.state.with_untracked(|state| state.hand_finishing) {
            return;
        }
        let stage = ctx.state.get().stage;
        // Аудио-фронта в показе не бывает (он — только Reverse-подфаза
        // тренировки): флаг всегда false.
        if resolve_key_action(stage, false, false, &ev.key())
            == Some(AcquaintanceKeyAction::Advance)
        {
            ev.prevent_default();
            advance.run(());
        }
    });

    view! {
        // Контейнер гейтится целиком: в окне финиша внизу слайда не должна
        // висеть пустая полоса с отступом (ревью PR #498).
        <Show when=move || !hand_finishing.get()>
            <div
                class="mt-4 flex items-center justify-between gap-3"
                data-testid="acquaintance-action-bar"
            >
                <Button
                    variant=Signal::derive(|| ButtonVariant::Ghost)
                    on_click=Callback::new(move |_| confirm_open.set(true))
                    test_id=Signal::derive(|| "acquaintance-know-btn".to_string())
                >
                    {t!(i18n, acquaintance.already_know)}
                </Button>

                <Button
                    variant=Signal::derive(|| ButtonVariant::Filled)
                    on_click=Callback::new(move |_| advance.run(()))
                    test_id=Signal::derive(|| "acquaintance-next-btn".to_string())
                >
                    <span>{t!(i18n, lesson.next)}</span>
                    <span class="kbd-hint">
                        {t!(i18n, lesson.space_key)}
                    </span>
                </Button>
            </div>
        </Show>

        <ConfirmModal
            test_id=Signal::derive(|| "acquaintance-know-confirm".to_string())
            is_open=confirm_open
            is_busy=known_in_flight.into()
            title=Signal::derive(move || {
                i18n
                    .get_keys()
                    .acquaintance()
                    .confirm_known()
                    .inner()
                    .to_string()
            })
            message=Signal::derive(move || {
                i18n
                    .get_keys()
                    .acquaintance()
                    .confirm_known_message()
                    .inner()
                    .to_string()
            })
            confirm_label=Signal::derive(move || {
                i18n.get_keys().acquaintance().yes_i_know().inner().to_string()
            })
            on_confirm=on_yes_know
            on_close=Callback::new(move |_| confirm_open.set(false))
        />
    }
}

/// Слайд показа счётного суффикса (issue #415): знак крупно, глосс, вся
/// таблица чтений (нерегулярные подсвечены). Слайд скроллится — паттерн
/// слайда грамматики (min-h, владелец выбрал полную таблицу на показе).
#[component]
fn CounterSlide(
    suffix: String,
    meaning: String,
    table: Vec<(String, String, bool)>,
) -> impl IntoView {
    use super::counter_readings_table::{CounterReadingRow, CounterReadingsTable};
    let rows: Vec<CounterReadingRow> = table
        .into_iter()
        .map(|(number_label, reading, irregular)| CounterReadingRow {
            number: 0, // в таблице показа подсветки строк нет — число не нужно
            number_label,
            reading,
            irregular,
        })
        .collect();
    let stored_suffix = StoredValue::new(suffix);
    let stored_meaning = StoredValue::new(meaning);
    view! {
        <div class="space-y-4" data-testid="acquaintance-counter-slide">
            <p class=stored_suffix.with_value(|suf| {
                if suf.chars().count() > 1 {
                    "font-serif text-6xl text-center text-[var(--fg-black)] whitespace-nowrap"
                } else {
                    "font-serif text-6xl text-center text-[var(--fg-black)]"
                }
                    .to_string()
            })>
                {stored_suffix.get_value()}
            </p>
            <p class="font-body text-lg text-[var(--fg-muted)] text-center">
                {stored_meaning.get_value()}
            </p>
            <CounterReadingsTable
                rows=rows
                suffix=stored_suffix.get_value()
                test_id=Signal::derive(|| "acquaintance-counter-slide-table".to_string())
            />
        </div>
    }
}

#[cfg(test)]
mod word_headline_size_tests {
    use super::{word_headline_class, word_headline_size};

    #[test]
    fn short_words_keep_the_display_size_everywhere() {
        assert_eq!(word_headline_size("猫"), "text-5xl");
        assert_eq!(word_headline_size("毎朝"), "text-5xl");
    }

    #[test]
    fn long_words_step_down_only_on_narrow_screens() {
        // 朝鮮民主主義人民共和国 — the word from the tester fail frame.
        assert_eq!(
            word_headline_size("朝鮮民主主義人民共和国"),
            "text-5xl max-sm:text-2xl"
        );
        assert_eq!(
            word_headline_size("あいうえおか"),
            "text-5xl max-sm:text-4xl"
        );
        assert_eq!(
            word_headline_size("あいうえおかきくけこ"),
            "text-5xl max-sm:text-3xl"
        );
        assert_eq!(
            word_headline_size("あいうえおかきくけこさしすせそ"),
            "text-5xl max-sm:text-xl"
        );
    }

    #[test]
    fn headline_class_carries_the_size_and_the_shared_rules() {
        let class = word_headline_class("国際オリンピック委員会");
        assert_eq!(
            class,
            "font-serif text-5xl max-sm:text-2xl text-[var(--fg-black)] word-presentation"
        );
    }
}
