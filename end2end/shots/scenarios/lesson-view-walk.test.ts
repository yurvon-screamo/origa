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
const PIN_EXPECT: NonNullable<LessonPin["expect"]> = {
  kind: "yesno",
  withinCards: 5,
};

const ADVANCES = [
  "lesson-card-next-btn",
  "lesson-rating-btn-again",
  "quiz-submit-btn",
];

function walk(
  hand: FakeHand,
  visit: (card: LessonKind | "complete") => readonly string[],
  overrides: Partial<NonNullable<LessonPin["expect"]>> = {},
): Promise<void> {
  return walkPinnedHand(
    asPage(hand),
    "lesson-view-walk-test",
    { ...PIN, expect: { ...PIN_EXPECT, ...overrides } },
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
  // The screen still takes a visit — its controls are what proves the hand
  // ended, and the visit is harmless on a screen with no action.
  const hand = cards({ kind: "normal" }, { kind: "unknown" });

  await assert.rejects(
    walk(hand, () => [], { kind: "normal" }),
    /scenario goals \[hit\] not captured within 5 cards/,
  );
  assert.deepEqual(hand.visited, ["normal", "unknown"]);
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
  // The product turns the quiz options into non-clickable result tiles on
  // submit and holds the learner on the result screen (`quiz-result-body` +
  // `lesson-card-next-btn`): no reveal marker, one advance control. That screen takes a step instead of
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

test("a card that finishes loading during the visit steps by its own controls", async () => {
  // The example card renders its root alone until the sentence chunk
  // resolves (`example_recall_card.rs`): no reveal, no notice, no next
  // control, so the step entry reads "unknown". The visit waits for the
  // speaker, so the card names itself while the visit runs. The step must
  // use that card's controls — the kindless pair would fail the walk with
  // a false "stale selectors" on an intact hand.
  const hand = cards({ kind: "example", loading: true }, { kind: "yesno" });
  let visits = 0;

  await walk(
    hand,
    (kind) => {
      visits += 1;
      if (visits === 1) {
        hand.finishLoad();
        return [];
      }
      return kind === "yesno" ? ["hit"] : [];
    },
    { kind: "example", withinCards: 3 },
  );

  assert.deepEqual(hand.visited, ["example", "yesno"]);
  assert.deepEqual(hand.clicked, [
    "reveal:lesson-example-reveal",
    "advance:lesson-example-understood",
  ]);
});

test("a step probes its own controls, not the whole reveal list", async () => {
  // A blind scan of six reveal ids and seven advance ids is 18-37 s of
  // timeouts on one card; the step knows its kind, so it reads that kind's
  // own reveal without waiting and probes only its own advance control.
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

  // One wait for the whole walk: the answer side of the first card, which
  // mounts after the reveal. The second card is the goal, so the walk stops
  // on the visit without advancing it.
  assert.deepEqual(hand.probed, ["lesson-card-next-btn"]);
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
