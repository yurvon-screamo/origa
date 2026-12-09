import type { Page } from "@playwright/test";

import {
  expectPinnedGoals,
  expectPinnedHand,
  shouldStopWalk,
  type LessonKind,
  type LessonPin,
} from "../pin.ts";
import {
  REVEALS,
  advanceStep,
  detectKindNow,
  settledKind,
  type StepControls,
} from "./review-body.ts";

/** What the scenario contributes to a pinned walk. */
export interface PinnedWalk {
  /** Frame names the walk must capture — a miss is a drift. */
  goals: ReadonlySet<string>;
  /**
   * Controls that move the hand on. Required, not defaulted: `phrase-dash-run`
   * rates the anchor word Good on purpose (the shared list clicks Again and
   * re-queues it).
   */
  advances: readonly string[];
  /**
   * Acts on and frames the current card — never advances it; the walk owns
   * the advance, so the next card is never skipped blindly. Returns the goal
   * names the visit actually captured (a frame whose marker did not settle
   * is not a goal).
   */
  visit(page: Page): Promise<readonly string[]>;
}

/**
 * The reveal control of a known kind. A step knows its kind, so it probes
 * that one control instead of the whole list: the miss timeouts of a blind
 * scan cost more than every other part of a step together.
 */
const REVEAL_BY_KIND: Readonly<Partial<Record<LessonKind, string>>> = {
  normal: "lesson-show-answer-btn",
  yesno: "yesno-no-btn",
  quiz: "quiz-option-0",
  "grammar-quiz": "quiz-option-0",
  example: "lesson-example-reveal",
  "audio-recall": "audio-recall-reveal-btn",
  "counter-bindings": "counter-binding-show-answer-btn",
};

/**
 * The advance controls a known kind owns. `normal` is absent on purpose: its
 * rating order belongs to the scenario (Good vs Again), so the walk passes
 * the scenario's own rating controls through — see `advanceControls`.
 */
const ADVANCES_BY_KIND: Readonly<
  Partial<Record<LessonKind, readonly string[]>>
> = {
  yesno: ["lesson-card-next-btn"],
  quiz: ["quiz-submit-btn", "lesson-card-next-btn"],
  "grammar-quiz": ["quiz-submit-btn", "lesson-card-next-btn"],
  example: ["lesson-example-understood", "lesson-example-next"],
  "audio-recall": ["audio-recall-know-btn"],
  "counter-bindings": ["lesson-card-next-btn"],
};

/**
 * A screen without a kind carries no reveal control, and its advance is one
 * of the two next controls: a quiz result comes with `lesson-card-next-btn`,
 * an unavailable example card with `lesson-example-next`.
 */
const KINDLESS: StepControls = {
  reveals: [],
  advances: ["lesson-card-next-btn", "lesson-example-next"],
};

/**
 * A step's wait for the answer side, which mounts after the reveal click: the
 * card itself is already settled, so a miss means the control is absent.
 */
const STEP_TIMEOUT = 1_500;

/** The rating controls of the scenario's advance list, in its own order. */
const RATINGS = ["lesson-rating-btn-good", "lesson-rating-btn-again"] as const;

function advanceControls(
  kind: LessonKind,
  advances: readonly string[],
): readonly string[] {
  if (kind !== "normal") return ADVANCES_BY_KIND[kind] ?? advances;
  // A normal card advances by its rating; which rating (Good vs Again) is
  // the scenario's call, so its own list decides the order.
  const chosen = advances.filter((id) =>
    RATINGS.some((rating) => rating === id),
  );
  return chosen.length > 0 ? chosen : RATINGS;
}

function stepControls(
  kind: LessonKind,
  advances: readonly string[],
): StepControls {
  if (kind === "unknown") return KINDLESS;
  const reveal = REVEAL_BY_KIND[kind];
  return {
    reveals: reveal === undefined ? REVEALS : [reveal],
    advances: advanceControls(kind, advances),
  };
}

/** What the visit left behind: the goals it framed and the card's kind. */
interface VisitedStep {
  kind: LessonKind;
  goals: readonly string[];
}

/**
 * Visits the step and names a card that was still loading on entry: the
 * visit waits for the card (the example speaker), so it may name itself by
 * the time the visit returns — the step then belongs to that card.
 */
async function visitStep(
  page: Page,
  card: number,
  kind: LessonKind,
  visit: PinnedWalk["visit"],
  seen: LessonKind[],
): Promise<VisitedStep> {
  const goals = await visit(page);
  if (kind !== "unknown") return { kind, goals };
  const named = await detectKindNow(page);
  if (named === "unknown") return { kind, goals };
  seen.push(named);
  // The re-pin procedure reads this log: a drift names the goals, only
  // the log names the kinds the hand actually dealt.
  console.log(`[shots] card ${card}: kind ${named} after the visit`);
  return { kind: named, goals };
}

/**
 * Walks the pinned hand until the order and every goal of the scenario are
 * captured, never past the pin's window; a hand that dealt neither fails as
 * a drift — a fixed hand has no rerolls.
 *
 * The scenario opens the route and waits for the lesson page; the walk waits
 * out the corpus splash before the first card. A step is the question screen
 * of one card together with its reveal and advance; the answer side does not
 * take a step, while a screen without a kind but with an advance control
 * (a quiz result — including the one the walk itself submitted, an
 * unavailable example card) takes one and is not a drift: the walk must get
 * past it. A writing card reveals by drawing strokes and has no advance
 * control: the walk stops there.
 */
export async function walkPinnedHand(
  page: Page,
  pin: LessonPin,
  walk: PinnedWalk,
): Promise<void> {
  // The corpus boot can outlast the ten-second helper on a busy machine;
  // a walk that starts on the splash sees no cards at all.
  await page
    .locator("#origa-boot-splash")
    .waitFor({ state: "detached", timeout: 180_000 })
    .catch(() => undefined);
  const seen: LessonKind[] = [];
  const captured = new Set<string>();
  for (let card = 1; card <= pin.expect.withinCards; card++) {
    const complete = await page
      .getByTestId("lesson-complete-screen")
      .isVisible()
      .catch(() => false);
    if (complete) break;
    // The settle wait of the next card lives here, not after the advance
    // click: a probe of every control after each click costs its absence
    // on every step, and this loop needs the kind anyway.
    const kindAtEntry = await settledKind(page);
    if (kindAtEntry !== "unknown") seen.push(kindAtEntry);
    // The re-pin procedure reads this log: a drift names the goals, only
    // the log names the kinds the hand actually dealt.
    console.log(`[shots] card ${card}: kind ${kindAtEntry}`);
    // A card still loading its sentence when the step entered (the example
    // card renders its root alone until the chunk resolves) names itself
    // during the visit — the visit waits for the speaker, not the walk. The
    // step then belongs to that card: its own controls, not the kindless
    // pair, and the stop rule may see the kind it dealt.
    const step = await visitStep(page, card, kindAtEntry, walk.visit, seen);
    for (const goal of step.goals) captured.add(goal);
    const kind = step.kind;
    const passed = new Set<string>([...seen, ...captured]);
    if (shouldStopWalk(passed, { expect: pin.expect, goals: walk.goals })) {
      break;
    }
    if (kind === "writing") break;
    const advanced = await advanceStep(
      page,
      card,
      stepControls(kind, walk.advances),
      STEP_TIMEOUT,
    );
    if (advanced === "stop") break;
  }
  expectPinnedHand(seen, pin.expect);
  expectPinnedGoals(captured, walk.goals, pin.expect.withinCards);
}
