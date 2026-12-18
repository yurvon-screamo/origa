import assert from "node:assert/strict";
import { mock, test } from "node:test";

import type { Page } from "@playwright/test";

import type { ShotContext, ShotSink } from "../types.ts";

/**
 * The word detail examples section mounts before the dictionary warms
 * up: the container is visible while every Japanese sentence still
 * shows the "Загрузка словарей…" spinner. The pinned behaviour: the
 * scenario waits the spinner out across the whole examples container
 * and insists on visible tokens in the first sentence before any
 * frame — a frame taken on the merely visible container proves the
 * loading placeholder, not the screen (origa#2727).
 */
const calls: string[] = [];
let spinnerGone = true;
let tokensReady = true;

function reset(flags: { spinnerGone?: boolean; tokensReady?: boolean }): void {
  calls.length = 0;
  spinnerGone = flags.spinnerGone ?? true;
  tokensReady = flags.tokensReady ?? true;
}

mock.module("@playwright/test", {
  namedExports: {
    expect: (target: { label: string }) => ({
      toBeVisible: async (options: { timeout: number }): Promise<void> => {
        calls.push(`visible:${target.label}:${options.timeout}`);
        if (!tokensReady && target.label.includes(".token-")) {
          throw new Error("the first sentence carries no tokens");
        }
      },
      toHaveCount: async (
        count: number,
        options: { timeout: number },
      ): Promise<void> => {
        calls.push(`count:${target.label}:${count}:${options.timeout}`);
        if (!spinnerGone && target.label.includes("translator-dict-loading")) {
          throw new Error("the dictionary spinner is still up");
        }
      },
    }),
  },
});

const { wordExamplesScenario } = await import("./word-examples.ts");

function fakeLocator(label: string) {
  return {
    label,
    first: () => {
      calls.push(`first:${label}`);
      return fakeLocator(label);
    },
    getByTestId: (id: string) => fakeLocator(`${label}>${id}`),
    locator: (selector: string) => fakeLocator(`${label}>${selector}`),
    waitFor: async (options: {
      state: string;
      timeout: number;
    }): Promise<void> => {
      assert.equal(options.state, "visible");
      calls.push(`visible:${label}:${options.timeout}`);
    },
  };
}

function context(): ShotContext {
  return {
    page: {
      url: () => "/words",
      goto: async (route: string) => {
        calls.push(`goto:${route}`);
      },
      evaluate: async (fn: () => unknown) => {
        if (fn.toString().includes("fonts")) {
          calls.push("fonts-ready");
          return undefined;
        }
        throw new Error("unexpected evaluate in the word-examples fake");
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

test("the dictionary gates precede the frames, scoped to the container and the first sentence", async () => {
  reset({});
  const saved = process.env.SHOT_WORD;
  delete process.env.SHOT_WORD;
  try {
    await wordExamplesScenario.run(context(), sink());
  } finally {
    if (saved === undefined) delete process.env.SHOT_WORD;
    else process.env.SHOT_WORD = saved;
  }

  assert.ok(
    calls.includes(`goto:/words/${encodeURIComponent("地")}`),
    `the default word opens by default: ${calls.join(", ")}`,
  );
  const container = calls.indexOf("visible:id:word-detail-examples:30000");
  const spinner = calls.indexOf(
    "count:id:word-detail-examples>translator-dict-loading:0:45000",
  );
  const tokens = calls.indexOf(
    "visible:id:word-detail-examples>word-detail-example-sentence>.token-word, .token-plain:30000",
  );
  const fonts = calls.indexOf("fonts-ready");
  const full = calls.indexOf("shot:detail-full:word-detail-word:true");
  const viewport = calls.indexOf("shot:detail-viewport:word-detail-word:false");
  assert.ok(container >= 0, "the examples container wait is missing");
  assert.ok(
    spinner > container,
    "the spinner gate must follow the container wait",
  );
  assert.ok(tokens > spinner, "the token gate must follow the spinner gate");
  // The token proof is about the FIRST sentence and its FIRST token:
  // a locator over the whole collection would pass on any card.
  assert.ok(
    calls.includes(
      "first:id:word-detail-examples>word-detail-example-sentence",
    ),
    "the token gate targets the first sentence",
  );
  assert.ok(
    calls.includes(
      "first:id:word-detail-examples>word-detail-example-sentence>.token-word, .token-plain",
    ),
    "the token gate targets the first token",
  );
  assert.ok(fonts > tokens, "fonts must settle after the token gate");
  assert.ok(full > fonts, "the full-page frame must follow the fonts wait");
  assert.ok(
    viewport > full,
    "the viewport frame must follow the full-page frame",
  );
  assert.deepEqual(
    calls.filter((call) => call.startsWith("shot:")),
    [
      "shot:detail-full:word-detail-word:true",
      "shot:detail-viewport:word-detail-word:false",
    ],
    "the scenario is exactly the frame pair",
  );
});

test("SHOT_WORD overrides the word the gates open", async () => {
  reset({});
  const saved = process.env.SHOT_WORD;
  process.env.SHOT_WORD = "温い";
  try {
    await wordExamplesScenario.run(context(), sink());
  } finally {
    if (saved === undefined) delete process.env.SHOT_WORD;
    else process.env.SHOT_WORD = saved;
  }

  assert.ok(
    calls.includes(`goto:/words/${encodeURIComponent("温い")}`),
    `the override word opens: ${calls.join(", ")}`,
  );
  assert.ok(
    calls.indexOf(
      "count:id:word-detail-examples>translator-dict-loading:0:45000",
    ) >= 0,
    "the spinner gate still runs for the override word",
  );
});

test("a stuck dictionary spinner fails the run without a frame", async () => {
  reset({ spinnerGone: false });

  await assert.rejects(
    wordExamplesScenario.run(context(), sink()),
    /dictionary spinner is still up/,
  );

  assert.equal(
    calls.filter((call) => call.startsWith("shot:")).length,
    0,
    "no frame may be written while the spinner is up",
  );
});

test("a plain-text fallback fails the token gate without a frame", async () => {
  // The spinner gate alone passes on the plain fallback (the product
  // budget expired into plain text): the positive token proof is what
  // keeps the frame honest.
  reset({ tokensReady: false });

  await assert.rejects(
    wordExamplesScenario.run(context(), sink()),
    /carries no tokens/,
  );

  assert.equal(
    calls.filter((call) => call.startsWith("shot:")).length,
    0,
    "no frame may be written for a sentence without tokens",
  );
});
