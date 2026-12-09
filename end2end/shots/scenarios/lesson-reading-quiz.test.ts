import assert from "node:assert/strict";
import { test } from "node:test";

import type { BrowserContext, Page } from "@playwright/test";

import type { ShotEntry } from "../manifest.ts";
import type { ShotContext, ShotSink } from "../types.ts";

import { lessonReadingQuizScenario } from "./lesson-reading-quiz.ts";

/** A quiz card: the walk answers it and moves on. */
const QUIZ_CARD = new Set(["quiz-submit-btn", "lesson-card-next-btn"]);
/** A plain review card the kanji walk answers and passes. */
const NORMAL_CARD = new Set([
  "lesson-show-answer-btn",
  "lesson-rating-btn-again",
]);

/** Cards advance on the control that ends a card, not on the reveal. */
const ADVANCE_IDS = new Set([
  "lesson-card-next-btn",
  "lesson-rating-btn-again",
  "quiz-submit-btn",
]);

/**
 * A lesson hand of listed cards. Every card names its markers; a walk
 * click on the card's own advance control opens the next card. The page
 * answers as "no dictionary": the quiz is submitted blind, which keeps
 * the walk off the network and exercises the scenario's own checks.
 */
class FakeQuizPage {
  cards: Set<string>[] = [];
  index = 0;
  /** How many advance controls the walk pressed — its card count. */
  advances = 0;
  /** The lesson chrome, on screen for the whole walk. */
  chrome = new Set(["lesson-page"]);

  /** Whether a test id is on screen: the chrome or the current card. */
  shows(testid: string): boolean {
    return this.chrome.has(testid) || this.current().has(testid);
  }

  locator(selector: string) {
    return fakeLocator(this, selector);
  }

  getByTestId(testid: string) {
    return {
      waitFor: async () => {
        if (!this.shows(testid)) throw new Error("fake: not visible");
      },
      isVisible: async () => this.shows(testid),
      click: async () => this.advance(testid),
      textContent: async () => (testid === "lesson-quiz-kanji" ? "鳥" : ""),
    };
  }

  /** No dictionary: an empty list is a real answer, not a miss. */
  async evaluate(): Promise<unknown[]> {
    return [];
  }

  async waitForTimeout(): Promise<void> {}
  async goto(): Promise<void> {}

  current(): Set<string> {
    return this.cards[this.index] ?? new Set<string>();
  }

  private advance(testid: string): void {
    if (!ADVANCE_IDS.has(testid)) return;
    if (!this.current().has(testid)) return;
    this.advances += 1;
    if (this.index < this.cards.length - 1) this.index += 1;
  }
}

/** The locator of one selector over the current card's markers. */
function fakeLocator(page: FakeQuizPage, selector: string) {
  const parse = (): { prefix: boolean; value: string } | null => {
    const match = selector.match(/\[data-testid(\^?)="([^"]+)"\]/);
    return match === null
      ? null
      : { prefix: match[1] === "^", value: match[2] };
  };
  const exists = (): boolean => {
    const parsed = parse();
    if (parsed === null) {
      if (selector === "canvas.kanji-drawing-canvas") {
        return page.current().has("canvas");
      }
      throw new Error(`fake page: unsupported selector "${selector}"`);
    }
    const ids = [...page.chrome, ...page.current()];
    return parsed.prefix
      ? ids.some((id) => id.startsWith(parsed.value))
      : ids.includes(parsed.value);
  };
  return {
    first() {
      return this;
    },
    async waitFor(): Promise<void> {
      if (!exists()) throw new Error("fake: not visible");
    },
    async isVisible(): Promise<boolean> {
      return exists();
    },
    async count(): Promise<number> {
      const parsed = parse();
      if (parsed === null) throw new Error("fake page: unsupported count");
      return [...page.current()].filter((id) => id.startsWith(parsed.value))
        .length;
    },
  };
}

/** A sink that counts the frames a walk produced. */
function fakeSink(): { names: string[]; sink: ShotSink } {
  const names: string[] = [];
  return {
    names,
    sink: {
      entries: [],
      shot: async (name: string) => {
        names.push(name);
        return { file: "fake.png", screen: name } as unknown as ShotEntry;
      },
    },
  };
}

function scenarioContext(page: FakeQuizPage): ShotContext {
  return {
    page: page as unknown as Page,
    context: {} as unknown as BrowserContext,
    baseURL: "http://localhost:1420",
    locale: "ru-RU",
    viewport: "desktop",
  } as unknown as ShotContext;
}

test("a hand that never deals a quiz fails as a drift, frames kept", async () => {
  const page = new FakeQuizPage();
  page.cards = Array.from({ length: 10 }, () => NORMAL_CARD);
  const { names, sink } = fakeSink();

  await assert.rejects(
    lessonReadingQuizScenario.run(scenarioContext(page), sink),
    /pinned lesson drifted: expected quiz within 10 cards/,
  );
  assert.deepEqual(names, [], "a normal card proves no reading-quiz row");
});

test("a hand without the lenient quiz and the writing card fails its goals", async () => {
  const page = new FakeQuizPage();
  page.cards = Array.from({ length: 10 }, () => QUIZ_CARD);
  const { names, sink } = fakeSink();

  await assert.rejects(
    lessonReadingQuizScenario.run(scenarioContext(page), sink),
    /pinned lesson drifted: scenario goals \[lenient-quiz, writing\] not captured within 10 cards/,
  );
  assert.deepEqual(names, []);
});

test("a quiz one card past the window is a drift, no frame", async () => {
  // Ten cards is the window: a hand that would satisfy the order on the
  // eleventh is outside the pin and must not produce a frame.
  const page = new FakeQuizPage();
  page.cards = [...Array.from({ length: 10 }, () => NORMAL_CARD), QUIZ_CARD];
  const { names, sink } = fakeSink();

  await assert.rejects(
    lessonReadingQuizScenario.run(scenarioContext(page), sink),
    /pinned lesson drifted: expected quiz within 10 cards/,
  );
  assert.deepEqual(names, []);
  assert.equal(page.advances, 10, "the walk never reads past the window");
});
