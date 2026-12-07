import type { Page } from "@playwright/test";

import {
  expectPinnedGoals,
  expectPinnedHand,
  shouldStopWalk,
  type LessonKind,
  type LessonPin,
} from "../pin.ts";
import {
  advancePastReveal,
  settledKind,
  waitForNextCard,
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
 * Walks the pinned hand until the order and every goal of the scenario are
 * captured, never past the pin's window; a hand that dealt neither fails as
 * a drift — a fixed hand has no rerolls.
 *
 * The scenario opens the route and waits for the lesson page; the walk waits
 * out the corpus splash before the first card. A step is the question screen
 * of one card together with its reveal and advance; the answer side does not
 * take a step, while a screen without a kind but with an advance control
 * (a quiz result, an unavailable example) takes one and is not a drift — the
 * walk must get past it. A writing card reveals by drawing strokes and has
 * no advance control: the walk stops there.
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
    const kind = await settledKind(page);
    if (kind !== "unknown") seen.push(kind);
    for (const goal of await walk.visit(page)) captured.add(goal);
    const passed = new Set<string>([...seen, ...captured]);
    if (shouldStopWalk(passed, { expect: pin.expect, goals: walk.goals })) {
      break;
    }
    if (kind === "writing") break;
    const advanced = await advancePastReveal(page, card, walk.advances);
    if (advanced === "stop") break;
    if (!(await waitForNextCard(page))) break;
  }
  expectPinnedHand(seen, pin.expect);
  expectPinnedGoals(captured, walk.goals, pin.expect.withinCards);
}
