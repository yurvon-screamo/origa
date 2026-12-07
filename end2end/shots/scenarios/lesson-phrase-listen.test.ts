import assert from "node:assert/strict";
import { mock, test } from "node:test";

import type { Page } from "@playwright/test";

import type { ShotEntry } from "../manifest.ts";
import { requiredPin } from "../pin.ts";
import type { ShotSink } from "../types.ts";

// The scenario calls the seed guard, whose preset also imports the
// onboarding chain (a directory import Node cannot resolve in a unit
// test). The guard itself is checked in presets/phrase-listen.test.ts.
mock.module("../presets/phrase-listen.ts", {
  namedExports: {
    assertNoLoosePhraseCards: async () => undefined,
  },
});

const { captureListenHand, settledKind, settlePlayer } = await import(
  "./lesson-phrase-listen.ts"
);

/** The first seeded phrase — a two-line answer block with kanji in line one. */
const SEEDED_TEXT = "今年の夏は！海！";
const PIN = requiredPin("lesson-phrase-listen");
const AT_CARD = PIN.expect.atCard ?? 1;

/**
 * A sentence block with ruby-cut kanji in its first line. The clone
 * drops `rt`/`rp` nodes the same way the browser does; the remaining
 * text must be the full phrase text of the seeded pair.
 */
function fakeAnswerElement(base: string): unknown {
  const chars = [...base];
  const nodes = chars.flatMap((char, index) => {
    const node = () => ({
      tag: "",
      text: char,
      removed: false,
      remove() {
        this.removed = true;
      },
    });
    return index < 2
      ? [node(), { ...node(), tag: "rt", text: "reading" }]
      : [node()];
  });
  return {
    cloneNode() {
      const copy = nodes.map((node) => ({
        ...node,
        remove() {
          this.removed = true;
        },
      }));
      return {
        querySelectorAll(selector: string) {
          const tags = selector.split(",").map((tag) => tag.trim());
          return copy.filter((node) => tags.includes(node.tag));
        },
        get textContent(): string {
          return copy
            .filter((node) => !node.removed)
            .map((node) => node.text)
            .join("");
        },
      };
    },
  };
}

/**
 * A page that knows four things: whether the player spinner exists,
 * which card markers are on screen, the answer text of the listen card,
 * and whether the audio elements were reset. Every wait resolves at
 * once — the timeouts under test are the rejections.
 */
class FakePlayerPage {
  spinner = false;
  markers = new Set<string>();
  answerText = SEEDED_TEXT;
  audioResets = 0;
  waits = 0;

  locator(selector: string) {
    return fakeLocator(this, selector);
  }

  /** Counts the resets; the page script itself needs a real DOM. Also
   * answers the IndexedDB read that proves the seed before the walk. */
  async evaluate(): Promise<unknown> {
    this.audioResets += 1;
    return {
      key: "user:TEST",
      value: JSON.stringify({ knowledge_set: { study_cards: {} } }),
    };
  }

  async waitForTimeout(): Promise<void> {}

  async goto(): Promise<void> {}

  getByTestId(testid: string) {
    return {
      waitFor: async () => undefined,
      isVisible: async () => testid === "lesson-page",
      click: async () => undefined,
      scrollIntoViewIfNeeded: async () => undefined,
    };
  }
}

/** A locator of the fake page: exists while its selector is on screen. */
function fakeLocator(page: FakePlayerPage, selector: string) {
  if (selector.includes("gap-1")) {
    return {
      first() {
        return this;
      },
      async waitFor(): Promise<void> {},
      async isVisible(): Promise<boolean> {
        return true;
      },
      async evaluate(callback: (element: unknown) => string): Promise<string> {
        return callback(fakeAnswerElement(page.answerText));
      },
    };
  }
  if (selector.includes("translator-dict-loading")) {
    return {
      first() {
        return this;
      },
      async waitFor(): Promise<void> {},
      async isVisible(): Promise<boolean> {
        return false;
      },
    };
  }
  const exists = (): boolean =>
    selector.includes("animate-spin")
      ? page.spinner
      : [...page.markers].some((testid) => selector.includes(testid));
  return {
    first() {
      return this;
    },
    async isVisible(): Promise<boolean> {
      return exists();
    },
    async waitFor(options: { state: string }): Promise<void> {
      page.waits += 1;
      if (options.state === "detached" && !exists()) return;
      throw new Error("Timeout");
    },
  };
}

function slowPage(page: FakePlayerPage): Page {
  return page as unknown as Page;
}

test("a player already showing its face is left alone", async () => {
  const page = new FakePlayerPage();

  await settlePlayer(slowPage(page));

  assert.equal(page.audioResets, 0);
});

test("a player stuck on the spinner is settled through its source", async () => {
  const page = new FakePlayerPage();
  page.spinner = true;
  // The failed source does its job: the second wait finds no spinner.
  page.evaluate = async () => {
    page.audioResets += 1;
    page.spinner = false;
  };

  await settlePlayer(slowPage(page));

  assert.equal(page.audioResets, 1);
});

test("a player that never leaves the spinner fails the frame loudly", async () => {
  const page = new FakePlayerPage();
  page.spinner = true;

  await assert.rejects(
    settlePlayer(slowPage(page)),
    (error: unknown) =>
      error instanceof Error &&
      error.message === "the listen player never left its loading face",
  );
});

test("a card that names itself is reported on the first probe", async () => {
  const page = new FakePlayerPage();
  page.markers.add("yesno-yes-btn");

  assert.equal(await settledKind(slowPage(page)), "yesno");
  assert.equal(page.waits, 0);
});

test("a card that never mounts reads unknown after its probes", async () => {
  const page = new FakePlayerPage();

  assert.equal(await settledKind(slowPage(page)), "unknown");
});

/** A fake sink that records what the walk proved. */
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

test("the walk captures the listen frames when the player settles", async () => {
  const page = new QueuedPlayerPage();
  page.cards = [
    ...Array.from({ length: AT_CARD - 1 }, () => NORMAL_CARD),
    LISTEN_CARD,
  ];
  const { names, sink } = fakeSink();

  await captureListenHand(page as unknown as Page, sink);

  assert.deepEqual(names, ["phrase-listen-question", "phrase-listen-answer"]);
});

test("the walk fails before the frames when the player stays on its spinner", async () => {
  const page = new QueuedPlayerPage();
  page.cards = [
    ...Array.from({ length: AT_CARD - 1 }, () => NORMAL_CARD),
    LISTEN_CARD,
  ];
  page.spinner = true;
  page.clearSpinnerOnEvaluate = false;
  const { names, sink } = fakeSink();

  await assert.rejects(
    captureListenHand(page as unknown as Page, sink),
    /the listen player never left its loading face/,
  );
  assert.deepEqual(names, []);
});

test("a hand that never deals the listen view fails as a drift", async () => {
  // Every card is a known kind that the walk advances past; the player
  // never shows up — the window must close with the drift error, not a
  // silent short walk.
  const page = new FakePlayerPage();
  page.markers.add("yesno-yes-btn");
  const { names, sink } = fakeSink();

  await assert.rejects(
    captureListenHand(slowPage(page), sink),
    /pinned lesson drifted: expected phrase-listen/,
  );
  assert.deepEqual(names, []);
});

/** Markers of a plain review card: revealed and passed in one step. */
const NORMAL_CARD = new Set([
  "lesson-show-answer-btn",
  "lesson-rating-btn-again",
]);
/** Markers of the listen card: quiz options, the player and its answer-side controls. */
const LISTEN_CARD = new Set([
  "quiz-option-0",
  "phrase-audio-player",
  "quiz-dont-know-btn",
  "lesson-card-next-btn",
]);

/** The only controls that open the next card of a hand. */
const ADVANCE_IDS = new Set([
  "lesson-card-next-btn",
  "lesson-rating-btn-again",
  "quiz-submit-btn",
]);

/**
 * A hand of listed cards: a click on the card's advance control opens
 * the next one. Lets a test put the wanted view on an exact card of the
 * scenario's window.
 */
class QueuedPlayerPage {
  cards: Set<string>[] = [];
  index = 0;
  chrome = new Set(["lesson-page"]);
  answerText = SEEDED_TEXT;
  spinner = false;
  audioResets = 0;
  clearSpinnerOnEvaluate = true;

  current(): Set<string> {
    return this.cards[this.index] ?? new Set<string>();
  }

  locator(selector: string) {
    if (selector.includes("gap-1")) {
      return {
        first() {
          return this;
        },
        async waitFor(): Promise<void> {},
        async isVisible(): Promise<boolean> {
          return true;
        },
        evaluate: async (callback: (element: unknown) => string) =>
          callback(fakeAnswerElement(this.answerText)),
      };
    }
    if (selector.includes("translator-dict-loading")) {
      return {
        first() {
          return this;
        },
        async waitFor(): Promise<void> {},
        async isVisible(): Promise<boolean> {
          return false;
        },
      };
    }
    const exists = (): boolean => {
      if (selector.includes("animate-spin")) return this.spinner;
      const match = selector.match(/\[data-testid(\^?)="([^"]+)"\]/);
      if (match === null) {
        throw new Error(`fake page: unsupported selector "${selector}"`);
      }
      const [, caret, value] = match;
      const ids = [...this.chrome, ...this.current()];
      return caret === "^"
        ? ids.some((id) => id.startsWith(value))
        : ids.includes(value);
    };
    return {
      first() {
        return this;
      },
      async waitFor(options?: { state?: string }): Promise<void> {
        const detached = options?.state === "detached";
        if (detached ? exists() : !exists()) {
          throw new Error("fake: not visible");
        }
      },
      async isVisible(): Promise<boolean> {
        return exists();
      },
    };
  }

  getByTestId(testid: string) {
    return {
      waitFor: async () => {
        if (!this.chrome.has(testid) && !this.current().has(testid)) {
          throw new Error("fake: not visible");
        }
      },
      isVisible: async () =>
        this.chrome.has(testid) || this.current().has(testid),
      click: async () => {
        if (!ADVANCE_IDS.has(testid)) return;
        if (!this.current().has(testid)) return;
        if (this.index < this.cards.length - 1) this.index += 1;
      },
      scrollIntoViewIfNeeded: async () => undefined,
    };
  }

  async evaluate(): Promise<unknown> {
    this.audioResets += 1;
    if (this.clearSpinnerOnEvaluate) this.spinner = false;
    return {
      key: "user:TEST",
      value: JSON.stringify({ knowledge_set: { study_cards: {} } }),
    };
  }
  async waitForTimeout(): Promise<void> {}
  async goto(): Promise<void> {}
}

test("the listen view on its measured card is captured", async () => {
  // The pin names the exact card: a view dealt one earlier still meets
  // the wide window, but the catalog would be lying about the hand.
  const page = new QueuedPlayerPage();
  page.cards = [
    ...Array.from({ length: AT_CARD - 1 }, () => NORMAL_CARD),
    LISTEN_CARD,
  ];
  const { names, sink } = fakeSink();

  await captureListenHand(page as unknown as Page, sink);

  assert.deepEqual(names, ["phrase-listen-question", "phrase-listen-answer"]);
});

test("a listen view one card past the measured position is a drift", async () => {
  const page = new QueuedPlayerPage();
  page.cards = [
    ...Array.from({ length: AT_CARD }, () => NORMAL_CARD),
    LISTEN_CARD,
  ];
  const { names, sink } = fakeSink();

  await assert.rejects(
    captureListenHand(page as unknown as Page, sink),
    /pinned lesson drifted: expected phrase-listen on card /,
  );
  assert.deepEqual(names, []);
});

test("a listen card showing a different phrase fails before its answer frame", async () => {
  const page = new QueuedPlayerPage();
  page.cards = [
    ...Array.from({ length: AT_CARD - 1 }, () => NORMAL_CARD),
    LISTEN_CARD,
  ];
  page.answerText = "違うphrase";
  const { names, sink } = fakeSink();

  await assert.rejects(
    captureListenHand(page as unknown as Page, sink),
    /phrase-listen: answer text .* is not one of the seeded phrases/,
  );
  assert.deepEqual(names, ["phrase-listen-question"]);
});
