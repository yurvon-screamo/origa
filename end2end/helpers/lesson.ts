import { expect, type Page } from "@playwright/test";
import { HomePage, LessonPage, WordsPage } from "../pages";
import { skipOnboarding } from "./navigation";
import {
  MAX_LESSON_ITERATIONS,
  ACTION_TIMEOUT,
  answerTrainingRating,
} from "./lesson-part-a.ts";
import { rateCardUntilDone, completeLessonFlexible } from "./lesson-part-b.ts";
import {
  awaitHandVisible,
  answerTrainingRemember,
  answerTrainingForgot,
  completeTrainingUntilCriterion,
  setupLessonWithCards,
} from "./lesson-part-c.ts";
import {
  runAcquaintancePresentation,
  completeAcquaintanceHandIfPresent,
} from "./lesson-part-d.ts";
export { runAcquaintancePresentation, completeAcquaintanceHandIfPresent };

export {
  awaitHandVisible,
  answerTrainingRemember,
  answerTrainingForgot,
  completeTrainingUntilCriterion,
  setupLessonWithCards,
};

export { rateCardUntilDone, completeLessonFlexible };

export { MAX_LESSON_ITERATIONS, ACTION_TIMEOUT };

// Bounded timeout for individual card actions. Without it a click on a
// card-control element races with WASM re-renders: Playwright keeps
// retrying the DETACHED element handle until the whole test times out
// ("element was detached from the DOM, retrying" forever). A bounded
// action timeout turns that hang into a fast failure, and the loop's
// next iteration re-resolves the locators against the fresh DOM.
// LessonPage re-exports this as CARD_ACTION_TIMEOUT for its methods.

/// Ожидает появления руки (locator.isVisible не ждёт — только waitFor).

/// Рука знакомства: проходит показ кнопкой «Дальше» до тренировки.
/// Каждый клик ограничен по времени: WASM ре-рендеры гоняются с кликом,
/// и неограниченный click зависает на DETACHED-элементе (см. ACTION_TIMEOUT).

/// Один ответ тренировки: жмёт «Показать» → кнопку рейтинга `button`,
/// пока ответ не запишется. Признак записи — панель ответа скрылась
/// (ре-рендер после do_rate смонтировал фронт следующей карты): если
/// клик проиграл гонку WASM ре-рендеру, панель остаётся видимой и
/// попытка повторяется.
/// Финальный ответ — особый случай: карточка замораживается с открытым
/// ответом (кнопки рейтинга скрыты окном финиша), и флоу завершает
/// экран «Знакомство завершено»/завершения урока — повторные клики
/// по замороженной карте не нужны.

/// Один ответ тренировки «Помню» (см. `answerTrainingRating`).

/// Один ответ тренировки «Не помню» (см. `answerTrainingRating`).

/// Полный тренировочный круг руки: отвечает «Помню» на каждую карту,
/// пока критерий не закроет тренировку. Концовка зависит от ревью:
/// непустое — переходный экран «теперь к повторению»
/// (acquaintance-completed), пустое — рука закрывает урок сразу
/// экраном завершения (lesson-complete-screen, без двух слайдов подряд).
/// Замена happy-path из удалённого acquaintance_flow.spec.ts: без
/// fast-path «Уже знаю» — честная ротация reveal→rating, как это делает
/// пользователь (фрагменты круга проверяют «Порядок круга» и «Смена
/// стороны», но не полный проход).

/// Завершает руку знакомства, если она показана: на каждом слайде показа
/// нажимает «Уже знаю» (спека: рука исчезает без тренировки и траты
/// лимита). Быстрый путь для BDD-сценариев — полный тренировочный флоу
/// покрывает сценарий «Полный круг руки: показ, тренировка до критерия,
/// завершение урока» в lesson.feature. Возвращает true, когда рука была.
