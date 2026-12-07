import assert from "node:assert/strict";
import test from "node:test";

import type { Page } from "@playwright/test";

import type { LessonKind, LessonPin } from "../pin.ts";
import { walkPinnedHand } from "./lesson-view-walk.ts";
import { QUESTION_MARKERS } from "./review-body.ts";

/** One card of the fake hand. */
interface FakeCard {
  kind: LessonKind | "complete";
  /** The reveal control is absent: the card holds only a next control. */
  nextOnly?: boolean;
  /** The reveal click detaches — a lost click, not a failed capture. */
  lostReveal?: boolean;
}

/** The reveal and advance controls a known kind carries once it is open. */
const CONTROLS: Partial<
  Record<LessonKind, { reveal: string; advance: string }>
> = {
  normal: {
    reveal: "lesson-show-answer-btn",
    advance: "lesson-rating-btn-again",
  },
  yesno: { reveal: "yesno-no-btn", advance: "lesson-card-next-btn" },
  quiz: { reveal: "quiz-option-0", advance: "quiz-submit-btn" },
  example: {
    reveal: "lesson-example-reveal",
    advance: "lesson-example-understood",
  },
};

class FakeHand {
  private cards: FakeCard[];
  private index = 0;
  private revealed = false;

  /** Every control the walk pressed, in order. */
  clicked: string[] = [];
  /** The kinds the walk stood on, in visit order. */
  visited: Array<LessonKind | "complete"> = [];

  constructor(cards: FakeCard[]) {
    this.cards = cards;
  }

  current(): FakeCard {
    return (
      this.cards[Math.min(this.index, this.cards.length - 1)] ?? {
        kind: "complete",
      }
    );
  }

  advance(): void {
    this.index += 1;
    this.revealed = false;
  }

  locator(selector: string) {
    const marker = QUESTION_MARKERS.find(
      ([name]) => name === this.current().kind,
    )?.[1];
    // The boot-splash wait of the walk resolves at once.
    const visible = selector === marker;
    return {
      first: () => ({
        isVisible: async () => visible,
      }),
      waitFor: async () => undefined,
    };
  }

  getByTestId(id: string) {
    const card = this.current();
    let visible = false;
    let onClick: (() => void) | null = null;
    if (id === "lesson-complete-screen") {
      visible = card.kind === "complete";
    } else if (card.kind !== "complete") {
      const controls = CONTROLS[card.kind];
      if (card.nextOnly) {
        if (id === "lesson-card-next-btn") {
          visible = true;
          onClick = () => {
            this.clicked.push(`advance:${id}`);
            this.advance();
          };
        }
      } else if (controls?.reveal === id && !this.revealed) {
        visible = true;
        onClick = () => {
          if (card.lostReveal) throw new Error("detached element");
          this.clicked.push(`reveal:${id}`);
          this.revealed = true;
        };
      } else if (controls?.advance === id && this.revealed) {
        visible = true;
        onClick = () => {
          this.clicked.push(`advance:${id}`);
          this.advance();
        };
      }
    }
    return {
      waitFor: async () => {
        if (!visible) throw new Error(`fake hand: ${id} is not visible`);
        return undefined;
      },
      isVisible: async () => visible,
      click: async () => {
        if (!visible || onClick === null) {
          throw new Error(`fake hand: ${id} is not clickable`);
        }
        onClick();
      },
    };
  }

  waitForTimeout(_ms: number): Promise<void> {
    return Promise.resolve();
  }
}

const PIN: LessonPin = {
  seed: 42,
  expect: { kind: "yesno", withinCards: 5 },
  note: "test pin",
};

function walk(
  hand: FakeHand,
  visit: (card: LessonKind | "complete") => readonly string[],
  overrides: Partial<LessonPin["expect"]> = {},
): Promise<void> {
  return walkPinnedHand(
    hand as unknown as Page,
    { ...PIN, expect: { ...PIN.expect, ...overrides } },
    {
      goals: new Set(["hit"]),
      advances: [
        "lesson-card-next-btn",
        "lesson-rating-btn-again",
        "quiz-submit-btn",
      ],
      visit: async () => {
        const card = hand.current();
        hand.visited.push(card.kind);
        return visit(card.kind);
      },
    },
  );
}

test("the walk stops as soon as the ordered kind and the goals are captured", async () => {
  const hand = new FakeHand([{ kind: "yesno" }]);

  await walk(hand, () => ["hit"]);

  assert.deepEqual(hand.visited, ["yesno"]);
  assert.deepEqual(hand.clicked, []);
});

test("the walk reveals and advances between visits", async () => {
  const hand = new FakeHand([
    { kind: "normal" },
    { kind: "normal" },
    { kind: "yesno" },
  ]);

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
  const hand = new FakeHand([{ kind: "complete" }]);

  await assert.rejects(
    walk(hand, () => []),
    /pinned lesson drifted: expected yesno/,
  );
  assert.deepEqual(hand.clicked, []);
});

test("a card without controls ends the walk and the goal miss is a drift", async () => {
  // The hand went on after the first card but the next screen carries no
  // control at all: the walk ends there and the missing goal is a drift.
  const hand = new FakeHand([{ kind: "normal" }, { kind: "unknown" }]);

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
  const hand = new FakeHand([
    { kind: "normal" },
    { kind: "normal", lostReveal: true },
  ]);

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
  const hand = new FakeHand([
    { kind: "unknown", nextOnly: true },
    { kind: "yesno" },
  ]);

  await walk(hand, (kind) => (kind === "yesno" ? ["hit"] : []), {});

  assert.deepEqual(hand.visited, ["unknown", "yesno"]);
  assert.deepEqual(hand.clicked, ["advance:lesson-card-next-btn"]);
});

test("an exhausted window is a drift naming the kinds it saw", async () => {
  const hand = new FakeHand([
    { kind: "normal" },
    { kind: "normal" },
    { kind: "normal" },
  ]);

  await assert.rejects(
    walk(hand, () => [], { kind: "yesno", withinCards: 3 }),
    /pinned lesson drifted: expected yesno within 3 cards, saw \[normal, normal, normal\]/,
  );
});
