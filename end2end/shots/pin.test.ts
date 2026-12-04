import assert from "node:assert/strict";
import { test } from "node:test";

import {
  expectPinnedGoals,
  expectPinnedHand,
  pinnedLessonRoute,
  requiredPin,
  shouldStopWalk,
  type LessonKind,
  type LessonPin,
} from "./pin.ts";

const yesnoOrder: LessonPin["expect"] = { kind: "yesno", withinCards: 10 };
const normalGoal = new Set(["normal"]);

test("the lesson route carries the seed", () => {
  assert.equal(
    pinnedLessonRoute({ seed: 42, expect: yesnoOrder, note: "" }),
    "/lesson?seed=42",
  );
});

test("the ordered kind within the window passes", () => {
  expectPinnedHand(["normal", "quiz", "yesno"], yesnoOrder);
});

test("the ordered kind on the last card of the window passes", () => {
  const seen: LessonKind[] = Array.from({ length: 9 }, () => "normal");
  seen.push("yesno");

  expectPinnedHand(seen, yesnoOrder);
});

test("a scenario that orders no hand cannot run pinned", () => {
  // `lesson-yesno-result` exists in the catalog without a `lessonSeed`:
  // the pin guard must fail with its own message instead of walking an
  // unpinned hand.
  assert.throws(
    () => requiredPin("lesson-yesno-result"),
    /lesson-yesno-result requires a lesson pin/,
  );
});

test("every pinned lesson scenario carries a usable order", () => {
  for (const id of [
    "lesson-review-body",
    "lesson-reading-quiz",
    "lesson-phrase-listen",
  ]) {
    const pin = requiredPin(id);
    assert.ok(Number.isInteger(pin.seed), `${id}: seed is an integer`);
    assert.ok(pin.expect.withinCards >= 1, `${id}: window is positive`);
  }
});

test("the ordered kind past the window is a drift", () => {
  const seen: LessonKind[] = Array.from({ length: 10 }, () => "normal");
  seen.push("yesno");
  assert.throws(
    () => expectPinnedHand(seen, yesnoOrder),
    (error: unknown) =>
      error instanceof Error &&
      error.message.startsWith(
        "pinned lesson drifted: expected yesno within 10 cards",
      ) &&
      error.message.includes("re-pin"),
  );
});

test("an empty walk is a drift", () => {
  assert.throws(
    () => expectPinnedHand([], yesnoOrder),
    /pinned lesson drifted/,
  );
});

test("every goal captured passes", () => {
  expectPinnedGoals(
    new Set(["lenient-quiz", "writing"]),
    new Set(["lenient-quiz", "writing"]),
    10,
  );
});

test("a missing goal is a drift naming it", () => {
  assert.throws(
    () =>
      expectPinnedGoals(
        new Set(["lenient-quiz"]),
        new Set(["lenient-quiz", "writing"]),
        10,
      ),
    /pinned lesson drifted: scenario goals \[writing\] not captured within 10 cards/,
  );
});

test("the walk stops only when the order and every goal are captured", () => {
  const stop = { expect: yesnoOrder, goals: normalGoal };
  assert.equal(shouldStopWalk(new Set(["normal"]), stop), false);
  assert.equal(shouldStopWalk(new Set(["yesno"]), stop), false);
  assert.equal(shouldStopWalk(new Set(["yesno", "normal"]), stop), true);
});

test("a walk without an order stops on its goals alone", () => {
  assert.equal(
    shouldStopWalk(new Set(["normal"]), { goals: normalGoal }),
    true,
  );
  assert.equal(shouldStopWalk(new Set(), { goals: new Set() }), true);
});
