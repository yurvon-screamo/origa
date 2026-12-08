import type { Page } from "@playwright/test";

import type { LessonKind } from "../pin.ts";
import { QUESTION_MARKERS } from "./review-body.ts";

/**
 * One card of a fake lesson hand.
 *
 * The model follows the product's step shape: a question side with one
 * reveal control, an answer side with the card's own advance control, then
 * the next card. A `nextOnly` entry is a screen without a kind that carries
 * a single advance control — a quiz result, an unavailable example card. A
 * `multi` quiz submits through `quiz-submit-btn` (the submit lands on the
 * result screen, it does not move the hand).
 */
export interface FakeCard {
  kind: LessonKind | "complete";
  /** The card holds only a next control: no reveal, no answer side. */
  nextOnly?: boolean;
  /** A multi-choice quiz: the submit button is its advance control. */
  multi?: boolean;
  /** The reveal click detaches — a lost click, not a failed capture. */
  lostReveal?: boolean;
}

/** The reveal control of a kind and the ids its answer side carries. */
const CONTROLS: Partial<
  Record<
    LessonKind,
    { reveal: string; answer: readonly string[]; advance: string }
  >
> = {
  normal: {
    reveal: "lesson-show-answer-btn",
    // The answer side holds the rating only: no next button on a normal card.
    answer: ["lesson-rating-btn-again"],
    advance: "lesson-rating-btn-again",
  },
  yesno: {
    reveal: "yesno-no-btn",
    answer: [
      "yesno-full-card-expand",
      "kanji-details-toggle",
      "lesson-card-next-btn",
    ],
    advance: "lesson-card-next-btn",
  },
  quiz: {
    reveal: "quiz-option-0",
    answer: [
      "quiz-feedback-strip",
      "kanji-details-toggle",
      "lesson-card-next-btn",
    ],
    advance: "lesson-card-next-btn",
  },
  example: {
    reveal: "lesson-example-reveal",
    answer: ["lesson-example-understood"],
    advance: "lesson-example-understood",
  },
  "audio-recall": {
    reveal: "audio-recall-reveal-btn",
    answer: ["audio-recall-know-btn"],
    advance: "audio-recall-know-btn",
  },
};

/**
 * A fake lesson hand the walks can drive: every click is modelled, the
 * question side names itself through `QUESTION_MARKERS`, the answer side
 * carries the card's controls.
 */
export class FakeHand {
  private cards: FakeCard[];
  private index = 0;
  private revealed = false;

  /** Every control the walk pressed, in order. */
  clicked: string[] = [];
  /** Every test id the walk probed (a wait), in order. */
  probed: string[] = [];
  /** Every URL the scenario opened. */
  urls: string[] = [];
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

  goto(url: string): Promise<unknown> {
    this.urls.push(url);
    this.index = 0;
    this.revealed = false;
    return Promise.resolve();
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
    const controls = card.kind === "complete" ? undefined : CONTROLS[card.kind];
    let visible = false;
    let onClick: (() => void) | null = null;

    const reveal = () => {
      this.clicked.push(`reveal:${id}`);
      this.revealed = true;
    };
    const advance = () => {
      this.clicked.push(`advance:${id}`);
      this.advance();
    };

    if (id === "lesson-page") {
      // The page shell is on screen for every card.
      visible = true;
    } else if (id === "lesson-complete-screen") {
      visible = card.kind === "complete";
    } else if (card.kind !== "complete" && card.nextOnly) {
      if (id === "lesson-card-next-btn") {
        visible = true;
        onClick = advance;
      }
    } else if (card.kind !== "complete" && card.multi) {
      if (id === "quiz-option-0" && !this.revealed) {
        visible = true;
        onClick = reveal;
      } else if (id === "quiz-submit-btn") {
        visible = true;
        onClick = advance;
      }
    } else if (controls !== undefined) {
      if (controls.reveal === id && !this.revealed) {
        visible = true;
        onClick = () => {
          if (card.lostReveal) throw new Error("detached element");
          reveal();
        };
      } else if (controls.answer.includes(id) && this.revealed) {
        visible = true;
        onClick = id === controls.advance ? advance : null;
      }
    }

    return {
      waitFor: async () => {
        this.probed.push(id);
        if (!visible) throw new Error(`fake hand: ${id} is not visible`);
        return undefined;
      },
      isVisible: async () => visible,
      click: async () => {
        if (!visible) throw new Error(`fake hand: ${id} is not clickable`);
        if (onClick !== null) onClick();
        else this.clicked.push(`control:${id}`);
      },
      // The example question container owns the text-ruby wrapper.
      locator: (_selector: string) => ({
        first: () => ({ isVisible: async () => false }),
      }),
    };
  }

  waitForTimeout(_ms: number): Promise<void> {
    return Promise.resolve();
  }

  /** The shipped yes/no action-row margins the gap probe asserts. */
  evaluate(): Promise<{ noRow: string; dontKnow: string; gap: number }> {
    return Promise.resolve({ noRow: "16px", dontKnow: "16px", gap: 16 });
  }
}

/** The fake hand cast to the page the scenarios expect. */
export function asPage(hand: FakeHand): Page {
  return hand as unknown as Page;
}
