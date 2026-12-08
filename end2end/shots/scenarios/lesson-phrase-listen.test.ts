import assert from "node:assert/strict";
import { mock, test } from "node:test";

import type { Page } from "@playwright/test";

import type { ShotEntry } from "../manifest.ts";
import { requiredPin } from "../pin.ts";
import type { ShotSink } from "../types.ts";
import { settledKind } from "./review-body.ts";

// The scenario calls the seed guard, whose preset also imports the
// onboarding chain (a directory import Node cannot resolve in a unit
// test). The guard's own read is checked in presets/phrase-listen.test.ts;
// here its position relative to `goto` is what matters.
let calls: string[] = [];
mock.module("../presets/phrase-listen.ts", {
  namedExports: {
    assertNoLoosePhraseCards: async () => {
      // A microtask boundary: without `await`, `goto` wins the order.
      await Promise.resolve();
      calls.push("guard");
    },
  },
});

const { captureListenHand, settlePlayer } = await import(
  "./lesson-phrase-listen.ts"
);

/** The first seeded phrase — a two-line answer block with kanji in line one. */
const SEEDED_TEXT = "今年の夏は！海！";
/** The second seeded phrase — the other half of the pair the randomizer may deal. */
const OTHER_SEEDED_TEXT = "分かんないの、分かんないんだよ";
/** The caption the answer block shows while the dictionary warms up. */
const DICT_LOADING_CAPTION = "Загрузка словарей…";
const PIN = requiredPin("lesson-phrase-listen");
const AT_CARD = PIN.expect.atCard ?? 1;

/**
 * A flat token list for the answer block: `textContent` concatenates
 * its lines with no separators, so one list reproduces the base text.
 * The first kanji characters carry ruby nodes; the clone drops `rt`/`rp`
 * the same way the browser does and the remaining text is compared.
 */
function fakeAnswerElement(base: string): unknown {
  const chars = [...base];
  const nodes = chars.flatMap((char, index) => {
    const node = () => ({ tag: "", text: char, removed: false });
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
 * A minimal page for the standalone waits: whether the player spinner
 * exists, which card markers are on screen, and whether the audio was
 * reset. Every wait resolves at once — the timeouts under test are the
 * rejections. The full walk uses `QueuedPlayerPage` below.
 */
class FakePlayerPage {
  spinner = false;
  markers = new Set<string>();
  audioResets = 0;
  waits = 0;

  locator(selector: string) {
    return fakeLocator(this, selector);
  }

  /** Counts the resets; the page script itself needs a real DOM. */
  async evaluate(): Promise<void> {
    this.audioResets += 1;
  }

  async waitForTimeout(): Promise<void> {}

  async goto(): Promise<void> {}

  getByTestId(testid: string) {
    return {
      waitFor: async () => undefined,
      isVisible: async () => testid === "lesson-page",
      click: async () => undefined,
    };
  }
}

/** A locator of the fake page: exists while its selector is on screen. */
function fakeLocator(page: FakePlayerPage, selector: string) {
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
function fakeSink(page?: { spinner: boolean }): {
  names: string[];
  spinners: boolean[];
  sink: ShotSink;
} {
  const names: string[] = [];
  const spinners: boolean[] = [];
  return {
    names,
    spinners,
    sink: {
      entries: [],
      shot: async (name: string) => {
        names.push(name);
        if (page !== undefined) spinners.push(page.spinner);
        return { file: "fake.png", screen: name } as unknown as ShotEntry;
      },
    },
  };
}

test("the walk captures the listen frames when the player settles", async () => {
  const page = handWithListenAt(0);
  const { names, sink } = fakeSink();

  await captureListenHand(page as unknown as Page, sink);

  assert.deepEqual(names, ["phrase-listen-question", "phrase-listen-answer"]);
});

test("the seed guard reads the stored hand before the lesson route", async () => {
  calls = [];
  const page = handWithListenAt(0);
  const { sink } = fakeSink();

  await captureListenHand(page as unknown as Page, sink);

  assert.deepEqual(calls.slice(0, 2), ["guard", "goto"]);
});

test("the walk fails before the frames when the player stays on its spinner", async () => {
  const page = handWithListenAt(0);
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
  /** The dictionary caption stands in the sentence block until it is waited out. */
  dictLoading = false;
  spinner = false;
  audioResets = 0;
  clearSpinnerOnEvaluate = true;

  current(): Set<string> {
    return this.cards[this.index] ?? new Set<string>();
  }

  locator(selector: string) {
    if (selector.includes("gap-1")) {
      return {
        async waitFor(): Promise<void> {},
        evaluate: async (callback: (element: unknown) => string) =>
          callback(
            fakeAnswerElement(
              this.dictLoading ? DICT_LOADING_CAPTION : this.answerText,
            ),
          ),
      };
    }
    if (selector.includes("translator-dict-loading")) {
      return {
        waitFor: async (): Promise<void> => {
          // The caption is gone once the scenario has waited for it.
          this.dictLoading = false;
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
        if (!this.current().has(testid)) return;
        // The answer side re-mounts the player; a headless browser may
        // leave it on its spinner, so the answer step must settle it.
        if (testid === "quiz-dont-know-btn") this.spinner = true;
        if (!ADVANCE_IDS.has(testid)) return;
        if (this.index < this.cards.length - 1) this.index += 1;
      },
      evaluate: async () => undefined,
    };
  }

  async evaluate(): Promise<void> {
    this.audioResets += 1;
    if (this.clearSpinnerOnEvaluate) this.spinner = false;
  }
  async waitForTimeout(): Promise<void> {}
  async goto(): Promise<void> {
    calls.push("goto");
  }
}

/**
 * A hand whose listen view opens `offset` cards away from the measured
 * position: 0 is the pinned card, −1 and +1 are the two drifts.
 */
function handWithListenAt(offset: number): QueuedPlayerPage {
  const page = new QueuedPlayerPage();
  page.cards = [
    ...Array.from({ length: AT_CARD - 1 + offset }, () => NORMAL_CARD),
    LISTEN_CARD,
  ];
  return page;
}

test("the measured card frames the listen view and the answer after the player settles", async () => {
  // The pin names the exact card: the listen view must be dealt on that
  // number, not merely somewhere inside the wide window.
  const page = handWithListenAt(0);
  // The player mounts on its spinner, as it does on a headless browser.
  page.spinner = true;
  const { names, spinners, sink } = fakeSink(page);

  await captureListenHand(page as unknown as Page, sink);

  assert.deepEqual(names, ["phrase-listen-question", "phrase-listen-answer"]);
  // The player re-mounts with a spinner on reveal; the answer frame is
  // taken only after the second settlement.
  assert.deepEqual(spinners, [false, false]);
});

test("the other seeded phrase also proves the paired answer", async () => {
  // The randomizer may deal either card of the pair. Dropping one marker
  // from the answer check would pass a hand that deals the other phrase
  // only in the live capture, not in this suite.
  const page = handWithListenAt(0);
  page.answerText = OTHER_SEEDED_TEXT;
  const { names, sink } = fakeSink();

  await captureListenHand(page as unknown as Page, sink);

  assert.deepEqual(names, ["phrase-listen-question", "phrase-listen-answer"]);
});

test("a listen view one card past the measured position is a drift", async () => {
  const page = handWithListenAt(1);
  const { names, sink } = fakeSink();

  await assert.rejects(
    captureListenHand(page as unknown as Page, sink),
    /pinned lesson drifted: expected phrase-listen on card /,
  );
  assert.deepEqual(names, []);
});

test("a listen card showing a different phrase fails before its answer frame", async () => {
  const page = handWithListenAt(0);
  page.answerText = "違うphrase";
  const { names, sink } = fakeSink();

  await assert.rejects(
    captureListenHand(page as unknown as Page, sink),
    /phrase-listen: answer text .* is not one of the seeded phrases/,
  );
  assert.deepEqual(names, ["phrase-listen-question"]);
});

test("an answer block carrying more than the seeded phrase fails before its answer frame", async () => {
  const page = handWithListenAt(0);
  page.answerText = `${SEEDED_TEXT}別の文`;
  const { names, sink } = fakeSink();

  await assert.rejects(
    captureListenHand(page as unknown as Page, sink),
    /phrase-listen: answer text .* is not one of the seeded phrases/,
  );
  assert.deepEqual(names, ["phrase-listen-question"]);
});

test("a listen view one card before the measured position is a drift", async () => {
  const page = handWithListenAt(-1);
  const { names, sink } = fakeSink();

  await assert.rejects(
    captureListenHand(page as unknown as Page, sink),
    /pinned lesson drifted: expected phrase-listen on card /,
  );
  assert.deepEqual(names, []);
});

test("the answer text is read only after the dictionary caption is gone", async () => {
  // The dictionary mounts in phases: while it warms up, the sentence
  // block shows a loading caption instead of the phrase. A read inside
  // that window fails a healthy hand as a drift.
  const page = handWithListenAt(0);
  page.spinner = true;
  page.dictLoading = true;
  const { names, sink } = fakeSink();

  await captureListenHand(page as unknown as Page, sink);

  assert.deepEqual(names, ["phrase-listen-question", "phrase-listen-answer"]);
});
