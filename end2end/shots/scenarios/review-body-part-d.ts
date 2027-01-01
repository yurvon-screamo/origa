// Part of `review-body.ts`, extracted without behavior change (uwuwu#3493).
import { type Page } from "@playwright/test";
import {
  expectPinnedGoals,
  expectPinnedHand,
  firstFrameKinds,
  framesFirstOfKind,
  shouldStopWalk,
  type LessonKind,
} from "../pin.ts";
import type { ShotSink } from "../types.ts";
import { CARD_SETTLE_MS, UNKNOWN_PROBES } from "./review-body-part-b.ts";
import { detectKindNow, stepThroughCard } from "./review-body-part-c.ts";
import type { WalkTarget } from "./review-body";

export async function settledKind(page: Page): Promise<LessonKind> {
  for (let probe = 0; probe < UNKNOWN_PROBES; probe += 1) {
    await page.waitForTimeout(CARD_SETTLE_MS);
    const kind = await detectKindNow(page);
    if (kind !== "unknown") return kind;
  }
  return "unknown";
}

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
