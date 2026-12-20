import assert from "node:assert/strict";
import { mock, test } from "node:test";

import type { Page } from "@playwright/test";

import { requiredPin } from "../pin.ts";
import type { ShotContext, ShotSink } from "../types.ts";

/**
 * The grammar training frames mount before the dictionary warms up:
 * the front shows the "Загрузка словарей…" spinner (or its plain
 * fallback) while the answer side is already revealed. The pinned
 * behaviour: the scenario waits the spinner out inside
 * `acquaintance-training-front` and insists on visible tokens there
 * before each of the grammar frames — a frame taken after a blind
 * pause proves the loading placeholder, not the screen (origa#2836,
 * the remaining class of origa#2800).
 */

const PIN = requiredPin("lesson-acquaintance-grammar");
const PINNED_CARD = PIN.acquaintance?.grammarCardId ?? "";
const FOREIGN_CARD = "FOREIGN-CARD";

const calls: string[] = [];
let spinnerGone = true;
let tokensReady = true;
let rubyReady = true;
/** «Дальше» кликнули раз: presentation loop ends, training is on screen. */
let nextClicks = 0;
/** The card each stage container deals, by its test id. */
let dealtCardIds: Record<string, string> = {};

function reset(flags: {
  spinnerGone?: boolean;
  tokensReady?: boolean;
  rubyReady?: boolean;
  presentationCardId?: string;
  trainingCardId?: string;
}): void {
  calls.length = 0;
  spinnerGone = flags.spinnerGone ?? true;
  tokensReady = flags.tokensReady ?? true;
  rubyReady = flags.rubyReady ?? true;
  nextClicks = 0;
  dealtCardIds = {
    "acquaintance-slide": flags.presentationCardId ?? PINNED_CARD,
    "acquaintance-training": flags.trainingCardId ?? PINNED_CARD,
  };
}

mock.module("@playwright/test", {
  namedExports: {
    expect: (target: unknown, message?: string) => {
      const label =
        typeof target === "object" && target !== null && "label" in target
          ? String((target as { label: string }).label)
          : "";
      return {
        toBe: (expected: unknown): void => {
          calls.push(`toBe:${String(target)}:${String(expected)}`);
          assert.equal(target, expected, message);
        },
        toBeVisible: async (options: { timeout: number }): Promise<void> => {
          calls.push(`visible:${label}:${options.timeout}`);
          if (!tokensReady && label.includes(".token-")) {
            throw new Error("the grammar front carries no tokens");
          }
        },
        toHaveCount: async (
          count: number,
          options: { timeout: number },
        ): Promise<void> => {
          calls.push(`count:${label}:${count}:${options.timeout}`);
          if (!spinnerGone && label.includes("translator-dict-loading")) {
            throw new Error("the dictionary spinner is still up");
          }
        },
      };
    },
  },
});

const { lessonAcquaintanceGrammarScenario } = await import(
  "./lesson-acquaintance-grammar.ts"
);

function visible(label: string): boolean {
  switch (label) {
    case "id:acquaintance-training":
      // Training takes over after the first «Дальше» click.
      return nextClicks > 0;
    case "id:acquaintance-grammar-slide":
      return nextClicks === 0;
    case "id:acquaintance-completed":
      return false;
    default:
      return true;
  }
}

function fakeLocator(label: string) {
  return {
    label,
    first: () => {
      calls.push(`first:${label}`);
      return fakeLocator(label);
    },
    or: () => fakeLocator(label),
    getByTestId: (id: string) => fakeLocator(`${label}>${id}`),
    locator: (selector: string) => fakeLocator(`${label}>${selector}`),
    waitFor: async (options: {
      state: string;
      timeout: number;
    }): Promise<void> => {
      calls.push(`wait:${label}:${options.state}:${options.timeout}`);
      if (!rubyReady && label.includes("ruby")) {
        throw new Error("locator timeout (fake)");
      }
    },
    isVisible: async (): Promise<boolean> => visible(label),
    count: async (): Promise<number> => {
      calls.push(`count:${label}`);
      return 3;
    },
    getAttribute: async (name: string): Promise<string | null> => {
      calls.push(`attr:${label}:${name}`);
      const stage = Object.keys(dealtCardIds).find((testid) =>
        label.includes(testid),
      );
      return stage === undefined ? null : (dealtCardIds[stage] ?? null);
    },
    click: async (): Promise<void> => {
      calls.push(`click:${label}`);
      if (label === "id:acquaintance-next-btn") nextClicks += 1;
    },
  };
}

function context(): ShotContext {
  return {
    page: {
      url: () => "/lesson",
      goto: async (route: string) => {
        calls.push(`goto:${route}`);
      },
      evaluate: async () => [],
      waitForTimeout: async (ms: number) => {
        calls.push(`sleep:${ms}`);
      },
      getByTestId: (id: string) => fakeLocator(`id:${id}`),
      locator: (selector: string) => fakeLocator(`css:${selector}`),
    } as unknown as Page,
    context: {} as ShotContext["context"],
    baseURL: "http://localhost:1420",
    locale: "ru-RU",
    viewport: "desktop",
  };
}

function sink(): ShotSink {
  return {
    shot: async (
      name: string,
      options: { marker: string; fullPage?: boolean },
    ) => {
      calls.push(`shot:${name}:${options.marker}:${options.fullPage ?? false}`);
      return {} as ShotSink["entries"][number];
    },
    entries: [],
  } as unknown as ShotSink;
}

const FRONT = "id:acquaintance-training-front";
const SPINNER_GATE = `count:${FRONT}>translator-dict-loading:0:45000`;
const TOKEN_GATE = `visible:${FRONT}>.token-word, .token-plain:30000`;

test("the dictionary gates precede both grammar frames, scoped to the front", async () => {
  reset({});

  await lessonAcquaintanceGrammarScenario.run(context(), sink());

  const answer = calls.indexOf(
    "shot:grammar-answer:acquaintance-training:false",
  );
  const details = calls.indexOf(
    "shot:grammar-details:acquaintance-grammar-details:true",
  );
  const spinners = calls
    .map((call, index) => ({ call, index }))
    .filter(({ call }) => call === SPINNER_GATE);
  const tokens = calls
    .map((call, index) => ({ call, index }))
    .filter(({ call }) => call === TOKEN_GATE);

  assert.ok(
    calls.includes(`goto:/lesson?seed=${PIN.seed}`),
    `the pinned route must be opened: ${calls.join(", ")}`,
  );
  // The presentation slide waits out its furigana (ruby markup in
  // the examples block, count settled) before the frame: without it
  // the example block reflows by a line between runs (#2844).
  const presentation = calls.indexOf(
    "shot:grammar-presentation:acquaintance-view:true",
  );
  const slideRuby = calls.indexOf(
    "wait:id:acquaintance-grammar-slide>acquaintance-grammar-examples>p>ruby:visible:45000",
  );
  assert.ok(presentation >= 0, "the grammar-presentation frame is missing");
  assert.ok(
    slideRuby >= 0 && slideRuby < presentation,
    `the slide furigana wait must precede the presentation frame: ${calls.join(", ")}`,
  );

  assert.ok(answer >= 0, "the grammar-answer frame is missing");
  assert.ok(details > answer, "the grammar-details frame follows the answer");
  assert.equal(
    spinners.length,
    2,
    `the spinner gate runs before each frame: ${calls.join(", ")}`,
  );
  assert.equal(
    tokens.length,
    2,
    `the token gate runs before each frame: ${calls.join(", ")}`,
  );
  assert.ok(
    spinners[0].index < tokens[0].index,
    "the token gate must follow the spinner gate",
  );
  assert.ok(
    tokens[0].index < answer,
    "tokens must be proven before the grammar-answer frame",
  );
  // The front anchor precedes the count gate: until the front mounts,
  // the nested spinner locator matches nothing and `toHaveCount(0)`
  // would pass vacuously without spending its budget.
  const anchor = calls.indexOf(`visible:${FRONT}:30000`);
  assert.ok(
    anchor >= 0 && anchor < spinners[0].index,
    "the front anchor must precede the spinner count gate",
  );
  assert.ok(
    spinners[1].index > answer,
    "the spinner gate repeats before the grammar-details frame",
  );
  assert.ok(
    tokens[1].index < details,
    "tokens must be proven before the grammar-details frame",
  );
  // No blind 700 ms pause remains anywhere: every grammar frame is
  // gated on the dictionary (origa#2836 for the training front, #2844
  // for the presentation slide).
  assert.equal(
    calls.filter((call) => call === "sleep:700").length,
    0,
    `no blind settle pause may remain: ${calls.join(", ")}`,
  );
});

test("a stuck dictionary spinner fails the run without the training frames", async () => {
  reset({ spinnerGone: false });

  await assert.rejects(
    lessonAcquaintanceGrammarScenario.run(context(), sink()),
    /dictionary spinner is still up/,
  );

  assert.deepEqual(
    calls.filter((call) => call.startsWith("shot:")),
    ["shot:grammar-presentation:acquaintance-view:true"],
    "no training frame may be written while the spinner is up",
  );
});

test("a plain-text fallback fails the token gate without the training frames", async () => {
  // The spinner gate alone passes on the plain fallback (the product
  // budget expired into plain text): the positive token proof is what
  // keeps the frames honest.
  reset({ tokensReady: false });

  await assert.rejects(
    lessonAcquaintanceGrammarScenario.run(context(), sink()),
    /carries no tokens/,
  );

  assert.deepEqual(
    calls.filter((call) => call.startsWith("shot:")),
    ["shot:grammar-presentation:acquaintance-view:true"],
    "no training frame may be written for a front without tokens",
  );
});

test("a foreign grammar card in the presentation fails the pin before any frame", async () => {
  // The seed deals another grammar card first: the frame must not be
  // written at all — the drift names both cards and the re-pin.
  reset({ presentationCardId: FOREIGN_CARD });

  await assert.rejects(
    lessonAcquaintanceGrammarScenario.run(context(), sink()),
    (error: unknown) =>
      error instanceof Error &&
      error.message.includes("pinned lesson drifted") &&
      error.message.includes(FOREIGN_CARD) &&
      error.message.includes(PINNED_CARD) &&
      error.message.includes("re-pin"),
  );

  assert.deepEqual(
    calls.filter((call) => call.startsWith("shot:")),
    [],
    "no frame may be written for a hand the pin did not order",
  );
});

test("a foreign grammar card in the training fails the pin before the grammar frames", async () => {
  // Presentation dealt the pinned card, the rotation deals a foreign
  // one first: the presentation frame stands, no training frame does.
  reset({ trainingCardId: FOREIGN_CARD });

  await assert.rejects(
    lessonAcquaintanceGrammarScenario.run(context(), sink()),
    /pinned lesson drifted/,
  );

  assert.deepEqual(
    calls.filter((call) => call.startsWith("shot:")),
    ["shot:grammar-presentation:acquaintance-view:true"],
    "no training frame may be written for a foreign card",
  );
});

test("a card without ruby in the first example paragraph fails naming the assumption", async () => {
  // The first-ruby wait times out deterministically for such a pin:
  // the error names the assumption instead of Playwright's locator
  // timeout, and no frame is written.
  reset({ rubyReady: false });

  await assert.rejects(
    lessonAcquaintanceGrammarScenario.run(context(), sink()),
    /no furigana-able text there \(re-pin assumption/,
  );

  assert.deepEqual(
    calls.filter((call) => call.startsWith("shot:")),
    [],
    "no frame may be written when the slide gate cannot prove readiness",
  );
});
