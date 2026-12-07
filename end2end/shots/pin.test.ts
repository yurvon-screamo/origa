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

test("the ordered kind on its measured card passes", () => {
  const order: LessonPin["expect"] = {
    kind: "yesno",
    withinCards: 10,
    atCard: 3,
  };
  expectPinnedHand(["normal", "quiz", "yesno", "yesno"], order);
});

test("the ordered kind on another card is a drift, even inside the window", () => {
  const order: LessonPin["expect"] = {
    kind: "yesno",
    withinCards: 10,
    atCard: 3,
  };
  assert.throws(
    () => expectPinnedHand(["normal", "yesno", "quiz"], order),
    (error: unknown) =>
      error instanceof Error &&
      error.message.startsWith(
        "pinned lesson drifted: expected yesno on card 3",
      ) &&
      error.message.includes("re-pin"),
  );
});

test("a scenario that orders no hand cannot run pinned", () => {
  // An id nobody pinned: the guard must fail with its own message
  // instead of walking a hand the scenario never ordered. The branch
  // covers a live row losing its pin the same way — no catalog row is
  // borrowed, so pinning that row later cannot break this test.
  assert.throws(
    () => requiredPin("no-such-scenario"),
    /no-such-scenario requires a lesson pin/,
  );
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

test("the order is part of the stop rule — the goals-only walk is gone", () => {
  // Both walks carry a pin; a goal met without the order keeps the walk open.
  assert.equal(
    shouldStopWalk(new Set(["normal"]), {
      expect: yesnoOrder,
      goals: normalGoal,
    }),
    false,
  );
  assert.throws(
    // @ts-expect-error — a stop rule without the order does not typecheck.
    () => shouldStopWalk(new Set(["normal"]), { goals: normalGoal }),
    TypeError,
  );
});
