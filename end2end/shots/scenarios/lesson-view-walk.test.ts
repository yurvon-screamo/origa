import assert from "node:assert/strict";
import test from "node:test";

import type { LessonKind, LessonPin } from "../pin.ts";
import { FakeHand, asPage, type FakeCard } from "./fake-hand.ts";
import { walkPinnedHand } from "./lesson-view-walk.ts";

const PIN: LessonPin = {
  seed: 42,
  expect: { kind: "yesno", withinCards: 5 },
  note: "test pin",
};

const ADVANCES = [
  "lesson-card-next-btn",
  "lesson-rating-btn-again",
  "quiz-submit-btn",
];

function walk(
  hand: FakeHand,
  visit: (card: LessonKind | "complete") => readonly string[],
  overrides: Partial<LessonPin["expect"]> = {},
): Promise<void> {
  return walkPinnedHand(
    asPage(hand),
    { ...PIN, expect: { ...PIN.expect, ...overrides } },
    {
      goals: new Set(["hit"]),
      advances: ADVANCES,
      visit: async () => {
        const card = hand.current();
        hand.visited.push(card.kind);
        return visit(card.kind);
      },
    },
  );
}

const cards = (...entries: FakeCard[]): FakeHand => new FakeHand(entries);

test("the walk stops as soon as the ordered kind and the goals are captured", async () => {
  const hand = cards({ kind: "yesno" });

  await walk(hand, () => ["hit"]);

  assert.deepEqual(hand.visited, ["yesno"]);
  assert.deepEqual(hand.clicked, []);
});

test("the walk reveals and advances between visits", async () => {
  const hand = cards({ kind: "normal" }, { kind: "normal" }, { kind: "yesno" });

  await walk(hand, (kind) => (kind === "yesno" ? ["hit"] : []));

  assert.deepEqual(hand.visited, ["normal", "normal", "yesno"]);
  assert.deepEqual(hand.clicked, [
    "reveal:lesson-show-answer-btn",
    "advance:lesson-rating-btn-again",
    "reveal:lesson-show-answer-btn",
    "advance:lesson-rating-btn-again",
  ]);
});

test("the completion screen ends the walk without a click and the miss is a drift", async () => {
  const hand = cards({ kind: "complete" });

  await assert.rejects(
    walk(hand, () => []),
    /pinned lesson drifted: expected yesno/,
  );
  assert.deepEqual(hand.clicked, []);
});

test("a card without controls ends the walk and the goal miss is a drift", async () => {
  // The hand went on after the first card but the next screen carries no
  // control at all: the walk ends there and the missing goal is a drift.
  const hand = cards({ kind: "normal" }, { kind: "unknown" });

  await assert.rejects(
    walk(hand, () => [], { kind: "normal" }),
    /scenario goals \[hit\] not captured within 5 cards/,
  );
  assert.deepEqual(hand.visited, ["normal"]);
  assert.deepEqual(hand.clicked, [
    "reveal:lesson-show-answer-btn",
    "advance:lesson-rating-btn-again",
  ]);
});

test("a lost reveal click leaves no advance — the miss is a drift", async () => {
  // The reveal of the second card detaches: no rating follows, the hand
  // ends, and the goal it owed is a drift (a lost click is not a reroll).
  const hand = cards({ kind: "normal" }, { kind: "normal", lostReveal: true });

  await assert.rejects(
    walk(hand, () => [], { kind: "normal" }),
    /scenario goals \[hit\] not captured/,
  );
  assert.deepEqual(hand.visited, ["normal", "normal"]);
  assert.deepEqual(hand.clicked, [
    "reveal:lesson-show-answer-btn",
    "advance:lesson-rating-btn-again",
  ]);
});

test("a screen without a kind but with an advance control takes a step and is not a drift", async () => {
  const hand = cards({ kind: "unknown", nextOnly: true }, { kind: "yesno" });

  await walk(hand, (kind) => (kind === "yesno" ? ["hit"] : []), {});

  assert.deepEqual(hand.visited, ["unknown", "yesno"]);
  assert.deepEqual(hand.clicked, ["advance:lesson-card-next-btn"]);
});

test("the walk passes the result screen its own submit produced", async () => {
  // The product unmounts the quiz options on submit and holds the learner on
  // the result screen (`quiz-feedback-strip` + `lesson-card-next-btn`): no
  // reveal marker, one advance control. That screen takes a step instead of
  // ending the walk with a false drift.
  const hand = cards(
    { kind: "quiz", multi: true },
    { kind: "unknown", nextOnly: true },
    { kind: "yesno" },
  );

  await walk(hand, (kind) => (kind === "yesno" ? ["hit"] : []));

  assert.deepEqual(hand.visited, ["quiz", "unknown", "yesno"]);
  assert.deepEqual(hand.clicked, [
    "reveal:quiz-option-0",
    "advance:quiz-submit-btn",
    "advance:lesson-card-next-btn",
  ]);
});

test("a step probes its own controls, not the whole reveal list", async () => {
  // A blind scan of six reveal ids and seven advance ids is 18-37 s of
  // timeouts on one card; the step knows its kind, so it probes that kind.
  const hand = cards({ kind: "yesno" }, { kind: "yesno" });
  let visits = 0;

  await walk(
    hand,
    () => {
      visits += 1;
      return visits === 2 ? ["hit"] : [];
    },
    { kind: "yesno" },
  );

  // The step probes the kind's own pair first; the rest of the list is the
  // next-card wait, not a reveal scan.
  assert.deepEqual(hand.probed.slice(0, 2), [
    "yesno-no-btn",
    "lesson-card-next-btn",
  ]);
  for (const foreign of [
    "audio-recall-reveal-btn",
    "lesson-example-reveal",
    "counter-binding-show-answer-btn",
  ]) {
    assert.ok(
      !hand.probed.includes(foreign),
      `probed a foreign control: ${foreign}`,
    );
  }
});

test("an exhausted window is a drift naming the kinds it saw", async () => {
  const hand = cards(
    { kind: "normal" },
    { kind: "normal" },
    { kind: "normal" },
  );

  await assert.rejects(
    walk(hand, () => [], { kind: "yesno", withinCards: 3 }),
    /pinned lesson drifted: expected yesno within 3 cards, saw \[normal, normal, normal\]/,
  );
});
