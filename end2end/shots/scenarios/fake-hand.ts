import type { Page } from "@playwright/test";

import type { LessonKind } from "../pin.ts";
import { QUESTION_MARKERS } from "./review-body-detection.ts";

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
  /**
   * The card starts loading: the product renders its root alone until the
   * sentence chunk resolves (`example_recall_card.rs`), so it names no kind.
   * `finishLoad` switches it to its loaded shape.
   */
  loading?: boolean;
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
      "yesno-statement",
      "yesno-full-card-expand",
      "kanji-details-toggle",
      "lesson-card-next-btn",
    ],
    advance: "lesson-card-next-btn",
  },
  quiz: {
    reveal: "quiz-option-0",
    answer: [
      "quiz-result-body",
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

/** One test id's state on the fake screen. */
interface FakeControl {
  visible: boolean;
  /** `null` — the control is on screen but does nothing. */
  onClick: (() => void) | null;
}

const HIDDEN: FakeControl = { visible: false, onClick: null };

/**
 * A fake lesson hand the walks can drive: every click is modelled, the
 * question side names itself through `QUESTION_MARKERS`, the answer side
 * carries the card's controls.
 */
export class FakeHand {
  private cards: FakeCard[];
  private index = 0;
  private revealed = false;
  private loaded = false;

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

  /** The current card still renders its loading root. */
  private get loadingNow(): boolean {
    return this.current().loading === true && !this.loaded;
  }

  /** The sentence chunk resolved: the card shows its loaded shape. */
  finishLoad(): void {
    this.loaded = true;
  }

  advance(): void {
    this.index += 1;
    this.revealed = false;
    this.loaded = false;
  }

  goto(url: string): Promise<unknown> {
    this.urls.push(url);
    this.index = 0;
    this.revealed = false;
    this.loaded = false;
    return Promise.resolve();
  }

  locator(selector: string) {
    const marker = QUESTION_MARKERS.find(
      ([name]) => name === this.current().kind,
    )?.[1];
    // The boot-splash wait of the walk resolves at once. A loading card
    // names no kind: its marker is not on screen yet.
    const visible = !this.loadingNow && selector === marker;
    return {
      first: () => ({
        isVisible: async () => visible,
      }),
      waitFor: async () => undefined,
    };
  }

  getByTestId(id: string) {
    const { visible, onClick } = this.control(id);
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

  /** Where one test id stands on the current screen. */
  private control(id: string): FakeControl {
    // The page shell is on screen for every card.
    if (id === "lesson-page") return { visible: true, onClick: null };
    if (this.loadingNow) return this.loadingControl(id);
    if (id === "lesson-complete-screen") {
      return { visible: this.current().kind === "complete", onClick: null };
    }
    const card = this.current();
    if (card.kind === "complete") return HIDDEN;
    if (card.nextOnly === true) return this.nextOnlyControl(id);
    if (card.multi === true) return this.multiControl(id);
    return this.kindControl(card, id);
  }

  /** The loading card renders its root alone: no reveal, no notice, no next. */
  private loadingControl(id: string): FakeControl {
    return { visible: id === "lesson-example-recall-card", onClick: null };
  }

  private nextOnlyControl(id: string): FakeControl {
    if (id !== "lesson-card-next-btn") return HIDDEN;
    return { visible: true, onClick: () => this.advanceClick(id) };
  }

  private multiControl(id: string): FakeControl {
    if (id === "quiz-option-0" && !this.revealed) {
      return { visible: true, onClick: () => this.revealClick(id) };
    }
    if (id === "quiz-submit-btn") {
      return { visible: true, onClick: () => this.advanceClick(id) };
    }
    return HIDDEN;
  }

  private kindControl(card: FakeCard, id: string): FakeControl {
    const controls = card.kind === "complete" ? undefined : CONTROLS[card.kind];
    if (controls === undefined) return HIDDEN;
    if (controls.reveal === id && !this.revealed) {
      return {
        visible: true,
        onClick: () => {
          if (card.lostReveal === true) throw new Error("detached element");
          this.revealClick(id);
        },
      };
    }
    if (controls.answer.includes(id) && this.revealed) {
      return {
        visible: true,
        onClick: id === controls.advance ? () => this.advanceClick(id) : null,
      };
    }
    return HIDDEN;
  }

  private revealClick(id: string): void {
    this.clicked.push(`reveal:${id}`);
    this.revealed = true;
  }

  private advanceClick(id: string): void {
    this.clicked.push(`advance:${id}`);
    this.advance();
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
