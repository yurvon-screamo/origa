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
import type { ShotSink } from "../types.ts";
import { clickControl, visibleNow } from "./step-locator.ts";

/** Clicks the first of the given test ids that is on screen. */
export async function clickFirstVisible(
  page: Page,
  testIds: readonly string[],
  timeout = 1_500,
): Promise<string | null> {
  for (const id of testIds) {
    const locator = page.getByTestId(id);
    // isVisible() returns immediately (ignores timeouts) — a mounting
    // card would read as absent. waitFor actually waits.
    const visible = await locator
      .waitFor({ state: "visible", timeout })
      .then(() => true)
      .catch(() => false);
    if (visible) {
      // WASM can re-render the card between the visibility probe and
      // the click. A lost click is a miss, not a failed capture — the
      // caller moves on to the next control.
      try {
        await locator.click({ timeout: 3_000 });
        return id;
      } catch {
        continue;
      }
    }
  }
  return null;
}

/**
 * The marker of the PhraseListen card. Checked inside an already matched
 * `quiz` — the card carries quiz option buttons too, and a first-position
 * probe would cost every other card the full miss timeout.
 */
const PHRASE_LISTEN_MARKER = '[data-testid="phrase-audio-player"]';

/** The question kinds of the review body, in the order the walk checks them. */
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
  ["writing", "[data-testid=\"kanji-constructor-bank\"]"],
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

/** Waits for a locator to be visible; a miss is not an assertion failure. */
export async function isVisible(
  locator: Locator,
  timeout: number,
): Promise<boolean> {
  try {
    await locator.waitFor({ state: "visible", timeout });
    return true;
  } catch {
    return false;
  }
}

async function firstVisible(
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

/**
 * The kind of a card by its markers — one rule for every detector: the
 * first marker of `QUESTION_MARKERS` that matches names the kind, and a
 * matched `quiz` is a `phrase-listen` when the listen player is on screen
 * too (the card carries quiz option buttons).
 */
async function kindFromMarkers(
  matches: (selector: string) => Promise<boolean>,
): Promise<LessonKind> {
  for (const [name, selector] of QUESTION_MARKERS) {
    if (!(await matches(selector))) continue;
    if (name !== "quiz") return name;
    return (await matches(PHRASE_LISTEN_MARKER)) ? "phrase-listen" : "quiz";
  }
  return "unknown";
}

/**
 * The kind of the current card, "unknown" when no marker matches. Waits
 * out a missing marker (2 s each) — for a card known to be mounted.
 */
export async function detectKind(page: Page): Promise<LessonKind> {
  return await kindFromMarkers(
    async (selector) => (await firstVisible(page, selector)) !== null,
  );
}

/**
 * The kind on screen right now, "unknown" when nothing matched — no
 * waiting: for walks that settle the card themselves and cannot afford
 * a miss timeout per marker.
 */
export async function detectKindNow(page: Page): Promise<LessonKind> {
  return await kindFromMarkers(async (selector) =>
    page
      .locator(selector)
      .first()
      .isVisible()
      .catch(() => false),
  );
}

/** The settle time before a fresh card is probed: it mounts a moment after the advance click. */
export const CARD_SETTLE_MS = 700;
/** Probes for a card that has not named itself yet: an unmounted card reads "unknown". */
const UNKNOWN_PROBES = 3;

/**
 * The kind of the mounted card; "unknown" only after the card had time to
 * mount. The shared detector of every pinned walk — a card that mounts a
 * moment after the advance click reads "unknown" for the first probe.
 */
export async function settledKind(page: Page): Promise<LessonKind> {
  for (let probe = 0; probe < UNKNOWN_PROBES; probe += 1) {
    await page.waitForTimeout(CARD_SETTLE_MS);
    const kind = await detectKindNow(page);
    if (kind !== "unknown") return kind;
  }
  return "unknown";
}

/**
 * The kinds framed on the question side, before the reveal click, with
 * the marker that must be on screen: a quiz reveals itself by clicking
 * an option, and the yesno and normal markers disappear on reveal.
 * Every other kind is revealed and advanced past without a frame:
 * audio-recall is proven by its own scenario, and an unknown card has
 * no row to prove.
 */
const QUESTION_SHOTS: Readonly<Partial<Record<LessonKind, string>>> = {
  "grammar-quiz": "lesson-grammar-base-word",
  example: "lesson-example-reveal",
  quiz: "lesson-page",
  yesno: "yesno-yes-btn",
  normal: "lesson-show-answer-btn",
};

/**
 * uwuwu#2250: when the card carries a stroke-order container, its
 * diagram (or the text fallback) must be settled before the frame —
 * never a blank pause slot. A container absent on most cards passes
 * instantly. But a container that is present and still empty after
 * the bounded wait fails loudly (test-review Low on #2250): silently
 * framing the empty slot would bake the missing-diagram symptom
 * into a baseline. Raw selector by sanction: the animation
 * container carries no data-testid. Exported for the unit pin.
 */
export async function waitForKanjiDiagram(page: Page): Promise<void> {
  if (typeof page.waitForFunction !== "function") return;
  try {
    await page.waitForFunction(
      () => {
        const container = document.querySelector(".kanji-animation-svg");
        return (
          container === null ||
          container.querySelector("svg") !== null ||
          container.querySelector(".kanji-fallback") !== null
        );
      },
      undefined,
      { timeout: 10_000 },
    );
    return;
  } catch {
    // Bounded wait exhausted: re-check the live state below. The
    // unit-test fake page has no evaluate — there the walk stays
    // best-effort, as before.
  }
  if (typeof page.evaluate !== "function") return;
  const state: string = await page.evaluate(() => {
    const container = document.querySelector(".kanji-animation-svg");
    if (container === null) return "absent";
    if (container.querySelector("svg") !== null) return "svg";
    if (container.querySelector(".kanji-fallback") !== null) return "fallback";
    return "empty";
  });
  if (state === "empty") {
    throw new Error(
      "kanji diagram container present but neither svg nor fallback settled within 10s — refusing to frame the empty slot (uwuwu#2250)",
    );
  }
}

/** Frames the question side of a card when its kind has a row proof; returns whether a frame landed. */
async function frameQuestion(
  page: Page,
  sink: ShotSink,
  kind: LessonKind,
  card: number,
): Promise<boolean> {
  // Kinds outside QUESTION_SHOTS carry no row proof — no frame.
  const questionMarker = QUESTION_SHOTS[kind];
  if (questionMarker === undefined) return false;
  await page.waitForTimeout(700);
  await waitForKanjiDiagram(page);
  const entry = await sink.shot(`review-body-${kind}-${card}`, {
    marker: questionMarker,
  });
  return entry.file !== "";
}

/** The control lists one step probes: the reveal side and the advance side. */
export interface StepControls {
  reveals: readonly string[];
  advances: readonly string[];
}

/**
 * Takes one step past the current card: reveal with the first live control
 * of `reveals`, then advance with the first live control of `advances`.
 *
 * - `advanced`: the hand went on to the next card;
 * - `next`: nothing to reveal here (a quiz result screen, or a card the
 *   visit already revealed) — the advance control moved the walk on;
 * - `stop`: no control moved the walk — the hand ended or its controls
 *   changed shape.
 *
 * Every caller reaches this point with the card settled (`settledKind` or
 * `detectKind` waited for it) and after the visit acted on it. The reveal
 * is therefore either on screen now or gone for good — a single-select
 * quiz the visit submitted, a card without a reveal control — so it is
 * read without waiting: a bounded probe would pay for its absence on every
 * such step. Only the answer side, which mounts after the reveal click,
 * gets a wait. A first card that cannot be revealed is a broken selector:
 * it fails loudly instead of silently shrinking the coverage.
 */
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

/** The sampling walk's step: every known control, the long probe budget. */
async function advancePastReveal(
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

interface CardStep {
  kind: LessonKind;
  framed: boolean;
  stop: boolean;
}

/**
 * Frames and advances one card. `null` means the hand ended — the walk
 * stops without a card to record.
 *
 * A screen without a kind but with an advance control (a quiz result, an
 * unavailable example card) takes a step and is not a drift: the walk must
 * get past it. A screen without a kind and without a control ends the walk,
 * and a first card in that shape fails loudly inside `advancePastReveal`.
 */
async function stepThroughCard(
  page: Page,
  sink: ShotSink,
  card: number,
  frameKind: (kind: LessonKind) => boolean,
): Promise<CardStep | null> {
  const completeShown = await page
    .getByTestId("lesson-complete-screen")
    .waitFor({ state: "visible", timeout: 2_000 })
    .then(() => true)
    .catch(() => false);
  if (completeShown) return null;

  const kind = await detectKind(page);
  console.log(`[shots] card ${card}: kind ${kind}`);
  // The kanji constructor (kind "writing") reveals by CHECKING the
  // placement: click the check button, then the next-card button —
  // the generic reveal probe can never pass it, so it is advanced
  // here directly, before the probe. No frame: the constructor has
  // its own scenario (lesson-kanji-triad).
  if (kind === "writing") {
    console.log(`[shots] card ${card}: kanji constructor, checking it`);
    await page
      .getByTestId("kanji-constructor-check")
      .click({ timeout: 4_000 })
      .catch(() => undefined);
    await page.waitForTimeout(500);
    await page
      .getByTestId("lesson-card-next-btn")
      .click({ timeout: 4_000 })
      .catch(() => undefined);
    await page.waitForTimeout(400);
    return { kind, framed: false, stop: false };
  }
  const framed = await frameWhenAllowed(
    frameKind(kind),
    () => frameQuestion(page, sink, kind, card),
    false,
  );
  // A card kind whose controls this walk does not know stops the walk,
  // not the capture — the exam grades what was collected (a pinned
  // walk reports it as a drift below).
  const advanced = await advancePastReveal(page, card);
  return { kind, framed, stop: advanced === "stop" };
}

/** What a pinned walk must meet: the ordered kind and the scenario's frames. */
export interface WalkTarget {
  /** The scenario whose pin this is — named in every drift error. */
  scenarioId: string;
  expect: NonNullable<LessonPin["expect"]>;
  goals: ReadonlySet<string>;
  /**
   * Frame only the first card of each goal kind and of the ordered kind;
   * cards of every other kind are walked past without a frame
   * (uwuwu#2863). The emitted set is then exactly the goal kinds plus the
   * ordered kind, one frame each — the inventory names them exactly.
   * Off by default: other walks keep framing every QUESTION_SHOTS card.
   */
  firstFrameOfKind?: boolean;
}

/**
 * Walks the review body of a pinned scenario: every card is revealed and
 * advanced; the question-side kinds (QUESTION_SHOTS) are also captured —
 * unless the target carries `firstFrameOfKind`, where only the first
 * card of each goal kind and of the ordered kind is framed and every
 * other kind is walked past without a frame (uwuwu#2863).
 *
 * The captures are named `review-body-<kind>-<card>` — the kind depends on
 * the lesson randomizer's draw, which is exactly the coverage the semantic
 * examiner grades (see the `review-body-*` wildcard in the exam model).
 *
 * Returns the kinds whose question-side frames settled (the marker wait
 * rejects a frame whose row source is not on screen).
 *
 * The walk goes on until the ordered kind and the scenario's goals are
 * captured, and a hand that dealt neither the order nor every goal fails as
 * a drift — a fixed hand has no rerolls. The pin is a required argument: a
 * scenario without one does not compile.
 */
export async function captureReviewBody(
  page: Page,
  sink: ShotSink,
  target: WalkTarget,
): Promise<Set<string>> {
  const capturedKinds = new Set<string>();
  const seenKinds: LessonKind[] = [];
  const frameKinds = firstFrameKinds(
    target.goals,
    target.expect.kind,
    target.firstFrameOfKind === true,
  );
  for (let card = 1; card <= target.expect.withinCards; card++) {
    const step = await stepThroughCard(page, sink, card, (kind) =>
      framesFirstOfKind(frameKinds, capturedKinds, kind),
    );
    if (step === null) break;
    seenKinds.push(step.kind);
    if (step.framed) capturedKinds.add(step.kind);
    if (step.stop) break;
    // The frames are the stop rule here: a kind named on screen but not
    // framed (an unsettled marker) must keep the walk open, or the frame
    // would be missing while the goal counted as met.
    if (shouldStopWalk(capturedKinds, target)) break;
  }
  expectPinnedHand(seenKinds, target.expect, target.scenarioId);
  // Every early exit above ends here: a goal left without its frame on a
  // fixed hand is a drift too, not a shorter walk.
  expectPinnedGoals(capturedKinds, target.goals, target.expect.withinCards);
  return capturedKinds;
}
