/// Маппинг доменного типа карты на UI-тип с лейблом и цветом тега
/// (как в онбординге — CardType::label + tag_variant).
use self::presentation::{PresentationBody, TransitionScreen};
use super::acquaintance_state::{AcquaintanceContext, AcquaintanceStage, audio_button_visible};
use super::card_type::CardType as UiCardType;
use super::training_view::TrainingBody;
use crate::i18n::*;
use crate::ui_components::{AudioButtons, Card, Tag};
use leptos::prelude::*;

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
pub(crate) use header_strip::AcquaintanceHeaderStrip;
pub(super) use word_slide::word_headline_class;

mod action_bar;
mod counter_slide;
mod grammar_slide;
mod header_strip;
mod kanji_slide;
mod presentation;
mod word_slide;
