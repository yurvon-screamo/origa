import assert from "node:assert/strict";
import { existsSync } from "node:fs";
import { basename } from "node:path";
import { mock, test } from "node:test";

import type { Page } from "@playwright/test";

import type { ShotEntry } from "../manifest.ts";
import { requiredPin } from "../pin.ts";
import type { ShotSink } from "../types.ts";
import { settledKind } from "./review-body-detection.ts";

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

// The scenario asserts with the web-first `expect` (count gate on the
// dictionary spinner, string checks on the card/strip text). The fake
// locators carry their own `toHaveCount`; the mock delegates locator
// promises to them and answers the primitive assertions with assert.
mock.module("@playwright/test", {
  namedExports: {
    expect: (target: unknown, message?: string) => {
      if (
        target !== null &&
        typeof target === "object" &&
        "toHaveCount" in target
      ) {
        return {
          toHaveCount: (
            target as {
              toHaveCount: (
                count: number,
                options: { timeout: number },
              ) => Promise<void>;
            }
          ).toHaveCount,
        };
      }
      return {
        toBe: (expected: unknown): void => {
          assert.equal(target, expected, message);
        },
        not: {
          toBe: (expected: unknown): void => {
            assert.notEqual(target, expected, message);
          },
          toContain: (expected: string): void => {
            assert.ok(
              !(target as string).includes(expected),
              message ?? `${String(target)} must not contain ${expected}`,
            );
          },
        },
      };
    },
  },
});

const { captureListenHand, installPhraseAudio, settlePlayer } = await import(
  "./lesson-phrase-listen.ts"
);

/** The first seeded phrase — a two-line answer block with kanji in line one. */
const SEEDED_TEXT = "今年の夏は！海！";
/** The second seeded phrase — the other half of the pair the randomizer may deal. */
const OTHER_SEEDED_TEXT = "分かんないの、分かんないんだよ";
/** The caption the answer block shows while the dictionary warms up. */
const DICT_LOADING_CAPTION = "Загрузка словарей…";
const PIN = requiredPin("lesson-phrase-listen");
const AT_CARD = PIN.expect?.atCard ?? 1;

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
  evaluates = 0;
  waits = 0;
  audioHandlers: Array<(route: unknown) => Promise<void>> = [];

  locator(selector: string) {
    return fakeLocator(this, selector);
  }

  /** Counts page-script writes: a real player face needs none of them. */
  async evaluate(): Promise<void> {
    this.evaluates += 1;
  }

  async route(
    pattern: string,
    handler: (route: unknown) => Promise<void>,
  ): Promise<void> {
    assert.equal(pattern, "**/phrases/audio/*.opus");
    this.audioHandlers.push(handler);
    calls.push("route");
  }

  async waitForTimeout(): Promise<void> {}

  async waitForFunction(): Promise<void> {}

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

  assert.equal(page.evaluates, 0);
});

test("a stuck player is never rewritten with an empty source", async () => {
  const page = new FakePlayerPage();
  page.spinner = true;
  // Even a page script that would clear the spinner must not be called:
  // the frame may only show the face the real clip produced.
  page.evaluate = async () => {
    page.evaluates += 1;
    page.spinner = false;
  };

  await assert.rejects(
    settlePlayer(slowPage(page)),
    (error: unknown) =>
      error instanceof Error &&
      error.message === "the listen player never left its loading face",
  );
  assert.equal(page.evaluates, 0);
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
function fakeSink(page?: { spinner: boolean; events?: string[] }): {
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
        if (page !== undefined) {
          spinners.push(page.spinner);
          page.events?.push(`shot:${name}`);
        }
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

test("the seed guard and the real audio route run before the lesson navigation", async () => {
  calls = [];
  const page = handWithListenAt(0);
  const { sink } = fakeSink();

  await captureListenHand(page as unknown as Page, sink);

  assert.deepEqual(calls.slice(0, 3), ["guard", "route", "goto"]);
  assert.equal(page.audioHandlers.length, 1);
});

test("every phrase audio request is answered with a real clip file", async () => {
  const page = new FakePlayerPage();
  await installPhraseAudio(slowPage(page));
  const handler = page.audioHandlers[0];
  if (handler === undefined) throw new Error("no audio route installed");

  // The lesson asks for clips of cards outside the seeded pair too: the
  // player's face must not depend on which phrase id the hand drew.
  for (const id of [
    "00000000000011FR8YW9DXRPTJ",
    "000000000000HYDFHQ4CPQBA7G",
  ]) {
    let fulfilled: { path?: string; contentType?: string } = {};
    await handler({
      request: () => ({ url: () => `http://cdn/phrases/audio/${id}.opus` }),
      fulfill: async (options: { path: string; contentType: string }) => {
        fulfilled = options;
      },
    });
    assert.equal(basename(fulfilled.path ?? ""), "phrase-listen.opus");
    assert.ok(existsSync(fulfilled.path ?? ""));
    assert.equal(fulfilled.contentType, "audio/ogg");
  }
});

test("the walk fails before the frames when the player stays on its spinner", async () => {
  const page = handWithListenAt(0);
  // The real clip never settles: no frame may be taken on a loading face.
  page.spinner = true;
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
/** Markers of the listen card: quiz options, the player, the result body and the next control. */
const LISTEN_CARD = new Set([
  "quiz-result-body",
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
  /** uwuwu#2251 assertion reads the answer block: the translation of the right option. */
  stripText = "Перевод фразы";
  /** The dictionary caption stands in the sentence block until it is waited out. */
  dictLoading = false;
  /** The dictionary spinner never leaves: the wait times out (origa#2836). */
  dictStuck = false;
  /** The answer block carries ready tokens, not the plain fallback. */
  tokensReady = true;
  /** Ordered record of the dictionary/token waits and the frames. */
  events: string[] = [];
  spinner = false;
  evaluates = 0;
  /** Боксы шапки урока для пробы uwuwu#2249: все внутри вьюпорта. */
  headerBoxes = [
    "lesson-header",
    "lesson-back-btn",
    "lesson-mute-btn",
    "lesson-report-btn",
  ].map((id) => ({ id, top: 0, bottom: 28, width: 32, innerHeight: 800 }));
  audioHandlers: Array<(route: unknown) => Promise<void>> = [];

  current(): Set<string> {
    return this.cards[this.index] ?? new Set<string>();
  }

  locator(selector: string) {
    // The ✓ result tile carrying the right option (uwuwu#2994).
    if (selector.includes("phrase-translation")) {
      return { innerText: async (): Promise<string> => this.stripText };
    }
    if (selector.includes("gap-1")) {
      return {
        async waitFor(): Promise<void> {},
        locator: (tokenSelector: string) => ({
          first: () => ({
            waitFor: async (options?: {
              state?: string;
              timeout?: number;
            }): Promise<void> => {
              this.events.push(
                `tokens-wait:${tokenSelector}:${options?.timeout}`,
              );
              if (!this.tokensReady) {
                throw new Error("Timeout: the answer block carries no tokens");
              }
            },
          }),
        }),
        evaluate: async (callback: (element: unknown) => string) =>
          callback(
            fakeAnswerElement(
              this.dictLoading ? DICT_LOADING_CAPTION : this.answerText,
            ),
          ),
      };
    }
    // The dict-loading and sentence selectors are scoped under
    // lesson-card-root, so they must win over the card-root branch.
    if (selector.includes("translator-dict-loading")) {
      // No `waitFor` here on purpose: the seeded phrase renders TWO
      // sentence translators, so a strict-mode `waitFor(detached)`
      // throws on the first poll instead of waiting (origa#2836 round
      // 2). The scenario must use the count gate.
      return {
        toHaveCount: async (
          count: number,
          options?: { timeout?: number },
        ): Promise<void> => {
          this.events.push(`dict-count:${count}:${options?.timeout}`);
          if (this.dictStuck) {
            throw new Error(
              "Timeout 45000ms exceeded: translator-dict-loading count never reached 0",
            );
          }
          // The caption is gone once the scenario has waited for it.
          this.dictLoading = false;
        },
      };
    }
    if (selector.includes("lesson-card-root")) {
      return {
        // The card root spans the phrase AND its translation (the answer
        // block names the translation of the right option, uwuwu#2994).
        innerText: async (): Promise<string> =>
          `${this.answerText}\n${this.stripText}`,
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
        if (!ADVANCE_IDS.has(testid)) return;
        if (this.index < this.cards.length - 1) this.index += 1;
      },
      evaluate: async () => undefined,
    };
  }

  async route(
    pattern: string,
    handler: (route: unknown) => Promise<void>,
  ): Promise<void> {
    assert.equal(pattern, "**/phrases/audio/*.opus");
    this.audioHandlers.push(handler);
    calls.push("route");
  }

  async evaluate(): Promise<unknown> {
    this.evaluates += 1;
    // Проба боксов шапки (uwuwu#2249): браузерный колбэк не исполняется,
    // мок отдаёт заготовленные боксы.
    return this.headerBoxes;
  }
  async waitForTimeout(): Promise<void> {}
  async waitForFunction(): Promise<void> {}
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

test("the measured card frames the listen view and the answer with the player's own face", async () => {
  // The pin names the exact card: the listen view must be dealt on that
  // number, not merely somewhere inside the wide window.
  const page = handWithListenAt(0);
  // The real clip settles the player through its own lifecycle; no test
  // hook or page script clears the spinner.
  const { names, spinners, sink } = fakeSink(page);

  await captureListenHand(page as unknown as Page, sink);

  assert.deepEqual(names, ["phrase-listen-question", "phrase-listen-answer"]);
  assert.deepEqual(spinners, [false, false]);
  // Единственный page.evaluate за весь проход — проба боксов шапки
  // (uwuwu#2249); settlePlayer не добавляет ни одного.
  assert.equal(page.evaluates, 1);
});

test("a lesson header scrolled out of the frame fails before its answer frame", async () => {
  const page = handWithListenAt(0);
  // Шапка целиком выше вьюпорта после центрирования кнопки «Далее» —
  // ровно красный замер живого захвата до липкой шапки.
  page.headerBoxes = page.headerBoxes.map((box) =>
    box.id === "lesson-header" ? { ...box, top: -46, bottom: -18 } : box,
  );
  const { names, sink } = fakeSink();

  await assert.rejects(
    captureListenHand(page as unknown as Page, sink),
    /lesson header control "lesson-header" outside the viewport/,
  );
  assert.deepEqual(names, ["phrase-listen-question"]);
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
  page.dictLoading = true;
  const { names, sink } = fakeSink();

  await captureListenHand(page as unknown as Page, sink);

  assert.deepEqual(names, ["phrase-listen-question", "phrase-listen-answer"]);
});

test("the dictionary waits precede the answer frame: spinner budget, then tokens", async () => {
  const page = handWithListenAt(0);
  page.dictLoading = true;
  const { names, sink } = fakeSink(page);

  await captureListenHand(page as unknown as Page, sink);

  assert.deepEqual(names, ["phrase-listen-question", "phrase-listen-answer"]);
  const dictWait = page.events.indexOf("dict-count:0:45000");
  const tokenWait = page.events.indexOf(
    "tokens-wait:.token-word, .token-plain:30000",
  );
  const answerShot = page.events.indexOf("shot:phrase-listen-answer");
  assert.ok(
    dictWait >= 0,
    `the 45 s spinner count gate is missing: ${page.events.join(", ")}`,
  );
  assert.ok(
    tokenWait > dictWait,
    "the token proof must follow the spinner wait",
  );
  assert.ok(
    answerShot > tokenWait,
    "tokens must be proven before the answer frame",
  );
});

test("a dictionary spinner that never leaves fails loudly before the answer frame", async () => {
  // The swallowed timeout (origa#2836): a `.catch` on the spinner wait
  // let the run continue blind — here the timeout itself must surface.
  const page = handWithListenAt(0);
  page.dictLoading = true;
  page.dictStuck = true;
  const { names, sink } = fakeSink(page);

  await assert.rejects(
    captureListenHand(page as unknown as Page, sink),
    /Timeout 45000ms exceeded/,
  );

  assert.deepEqual(names, ["phrase-listen-question"]);
  assert.ok(
    page.events.includes("dict-count:0:45000"),
    "the spinner count gate carries the budget above the product's 30 s",
  );
});

test("a plain-text fallback without tokens fails before the answer frame", async () => {
  // The plain fallback renders the seeded base text, so the text check
  // alone passes it — the positive token proof is what rejects it.
  const page = handWithListenAt(0);
  page.tokensReady = false;
  const { names, sink } = fakeSink(page);

  await assert.rejects(
    captureListenHand(page as unknown as Page, sink),
    /carries no tokens/,
  );

  assert.deepEqual(names, ["phrase-listen-question"]);
});
