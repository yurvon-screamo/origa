// Part of `review-body.ts`, extracted without behavior change (uwuwu#3493).
import { type Locator, type Page } from "@playwright/test";
import {
  expectPinnedGoals,
  expectPinnedHand,
  firstFrameKinds,
  frameWhenAllowed,
  framesFirstOfKind,
  shouldStopWalk,
  type LessonKind,
  type LessonPin,
} from "../pin.ts";
import { clickControl, visibleNow } from "./step-locator.ts";
import {
  clickFirstVisible,
  isVisible,
  waitForKanjiDiagram,
} from "./review-body-part-a.ts";
import type { StepControls } from "./review-body";

export const PHRASE_LISTEN_MARKER = '[data-testid="phrase-audio-player"]';

export const QUESTION_MARKERS: ReadonlyArray<readonly [LessonKind, string]> = [
  // A grammar quiz renders the same quiz option buttons as a plain quiz;
  // its base-word line is the discriminator, so it must be probed first.
  ["grammar-quiz", '[data-testid="lesson-grammar-base-word"]'],
  // The example recall card owns its reveal control and advances with its
  // own binary self-assessment — no other kind carries these markers.
  ["example", '[data-testid="lesson-example-reveal"]'],
  ["quiz", 'button[data-testid^="quiz-option-"]'],
  ["yesno", '[data-testid="yesno-yes-btn"]'],
  ["audio-recall", '[data-testid="audio-recall-play-btn"]'],
  ["counter-bindings", '[data-testid="counter-binding-front"]'],
  ["normal", '[data-testid="lesson-show-answer-btn"]'],
  // Last: a known interactive kind must win when selectors overlap, so
  // every non-writing card pays no extra probe — a writing card alone
  // waits out the seven misses above (~14 s) before its own hit. Class
  // selector: the drawing practice mounts without a test_id
  // (KanjiDrawingPractice defaults to an empty test_id and
  // WritingCard passes none), so the canvas carries no testid — the
  // same marker lesson-reading-quiz uses.
  ["writing", '[data-testid="kanji-constructor-bank"]'],
];

export const REVEALS = [
  "lesson-show-answer-btn",
  "quiz-option-0",
  "yesno-no-btn",
  "audio-recall-reveal-btn",
  "lesson-example-reveal",
  "counter-binding-show-answer-btn",
];

export const ADVANCES = [
  "lesson-card-next-btn",
  "quiz-submit-btn",
  "lesson-rating-btn-again",
  // Phrase cards rate with their own controls; the yes/no buttons are
  // question-side only, so they belong in REVEALS, not here.
  "lesson-phrase-rating-understood",
  "lesson-phrase-rating-did-not-understand",
  "audio-recall-know-btn",
  "lesson-example-understood",
  "lesson-example-next",
];

export async function firstVisible(
  page: Page,
  selector: string,
  timeout = 2_000,
): Promise<Locator | null> {
  const locator = page.locator(selector).first();
  const visible = await locator
    .waitFor({ state: "visible", timeout })
    .then(() => true)
    .catch(() => false);
  return visible ? locator : null;
}

export const CARD_SETTLE_MS = 700;

export const UNKNOWN_PROBES = 3;

export const QUESTION_SHOTS: Readonly<Partial<Record<LessonKind, string>>> = {
  "grammar-quiz": "lesson-grammar-base-word",
  example: "lesson-example-reveal",
  quiz: "lesson-page",
  yesno: "yesno-yes-btn",
  normal: "lesson-show-answer-btn",
};

export async function advanceStep(
  page: Page,
  card: number,
  controls: StepControls,
  timeout = 1_500,
): Promise<"advanced" | "next" | "stop"> {
  const reveal = await visibleNow(page, controls.reveals);
  if (reveal !== null) {
    if (!(await clickControl(page, reveal))) {
      if (card === 1) {
        throw new Error(
          "the review body did not reveal its first card — the walk selectors are stale",
        );
      }
      return "stop";
    }
    // The answer side always carries an advance control while the hand
    // goes on; reaching one without means the hand ended on the lesson
    // complete screen or the controls changed shape.
    const advanced = await clickFirstVisible(page, controls.advances, timeout);
    return advanced ? "advanced" : "stop";
  }
  // A quiz result screen carries no reveal control — only the next button.
  // Advancing here keeps the walk in the lesson instead of shedding the
  // rest of the hand after every quiz.
  const moveOn = await visibleNow(page, controls.advances);
  if (moveOn !== null && (await clickControl(page, moveOn))) return "next";
  if (card === 1) {
    throw new Error(
      "the review body did not reveal its first card — the walk selectors are stale",
    );
  }
  return "stop";
}

export async function advancePastReveal(
  page: Page,
  card: number,
): Promise<"advanced" | "next" | "stop"> {
  return await advanceStep(
    page,
    card,
    { reveals: REVEALS, advances: ADVANCES },
    3_000,
  );
}
