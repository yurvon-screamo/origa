import { expect, type Page } from "@playwright/test";
import { Given, When, Then } from "../fixtures";
import { HomePage, LessonPage, WordsPage } from "../../pages";
import {
  answerTrainingForgot,
  answerTrainingRemember,
  awaitHandVisible,
  completeAcquaintanceHandIfPresent,
  completeLessonFlexible,
  completeTrainingUntilCriterion,
  runAcquaintancePresentation,
} from "../../helpers/lesson";
import { readStoredUser, writeStoredUser } from "../../shots/seed.ts";
import { measureWordLines, SMALL_KANA } from "../../helpers/kinsoku.ts";
import { expectCenteredInLessonCard } from "../../helpers/lesson-centering.ts";
import "./lesson.steps-part-a.ts";
import "./lesson.steps-part-b.ts";
import "./lesson.steps-part-c.ts";
import { rewriteSeededWord } from "./lesson.steps-part-d.ts";
import "./lesson.steps-part-d.ts";
import "./lesson.steps-part-e.ts";
import "./lesson.steps-part-f.ts";
import "./lesson.steps-part-g.ts";
import "./lesson.steps-part-h.ts";







































/** Rewrite the seeded Vocabulary card before the lesson builds its hand:
 *  a one-character word can never wrap, so it cannot falsify kinsoku. */






























// Пустое ревью после руки: урок завершается сразу экраном завершения
// («Следующий урок» / «На главную»), без переходного экрана руки.


// Short-state centering guard (uwuwu#2262) — see expectCenteredInLessonCard.




// --- Полный круг руки (миграция acquaintance_flow.spec.ts, S7) ---

// Тренировка до полного критерия — contrast с fast-path «Уже знаю»
// из шага «проходит руку знакомства»: честная ротация каждой карты.


// После перехода к повторению у свежего юзера ревью-карт нет —
// открывается обычный урок либо его штатное пустое состояние.


// Отмена подтверждения «Уже знаю»: модалка закрывается без побочных
// действий — карта не выбывает из руки и не заменяется. Видимость
// модалки ассертится отдельным Then (When = action, Then = assertion).








// --- Клавиатура: Пробел на экране перехода продолжает к повторению
// (тот же хендл, что у кнопки — acquaintance_view.rs §8.3) ---



// --- Клавиатура в тренировке: Space до раскрытия = «Показать ответ» на
// любом фронте — текстовом и аудио (единый паттерн урока,
// acquaintance_keyboard.rs). Повтор аудио на аудио-фронте — Enter. ---



// --- Клавиатура в тренировке: Пробел до раскрытия = «Показать ответ»
// (acquaintance_keyboard.rs: Training + Space → Reveal). ---












