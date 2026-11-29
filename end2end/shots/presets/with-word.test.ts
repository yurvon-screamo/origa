import assert from "node:assert/strict";
import { mock, test } from "node:test";

import type { Page } from "@playwright/test";

import type { PresetContext } from "./index.ts";

/**
 * `addWord` is the shared step behind the phrase seed and the demo preset.
 * The regression it pins: a sentence analyzes into several rows while a
 * single word yields one, so the demo path must not demand a single row.
 */
const calls: string[] = [];
let gridCount = 0;

function reset(): void {
  calls.length = 0;
  gridCount = 2;
}

mock.module("@playwright/test", {
  namedExports: {
    expect: (target: { label: string }) => ({
      toHaveCount: async (expected: number, options: { timeout: number }) => {
        calls.push(`count:${target.label}:${expected}:${options.timeout}`);
      },
    }),
  },
});

mock.module("../../pages/words.page.ts", {
  namedExports: {
    WordsPage: class {
      wordsPage = {
        waitFor: async (options: { timeout: number }) => {
          calls.push(`page:wait:${options.timeout}`);
        },
      };
      wordsGrid = {
        getByTestId: (id: string) => ({
          label: `grid:${id}`,
          count: async () => {
            calls.push(`count-before:${id}`);
            return gridCount;
          },
        }),
      };
      analyzedWordItems = {
        first: () => ({
          label: "row:first",
          waitFor: async (options: { state: string; timeout: number }) => {
            calls.push(`row:first:${options.state}:${options.timeout}`);
          },
        }),
      };
      async openAddModal(): Promise<void> {
        calls.push("modal:open");
      }
      async enterText(text: string): Promise<void> {
        calls.push(`enter:${text}`);
      }
      async analyzeText(): Promise<void> {
        calls.push("analyze");
      }
      async expectSingleAnalyzedWord(): Promise<void> {
        calls.push("row:single");
      }
      async selectFirstWord(): Promise<void> {
        calls.push("row:select-first");
      }
      async addSelectedWords(): Promise<void> {
        calls.push("row:add");
      }
    },
  },
});

mock.module("./fresh.ts", {
  namedExports: {
    fresh: async () => {
      calls.push("fresh");
    },
  },
});

const { addWord, withWord } = await import("./with-word.ts");

function context(): PresetContext {
  return {
    page: {
      goto: async (url: string) => calls.push(`goto:${url}`),
    } as unknown as Page,
    baseURL: "http://localhost:1487",
  };
}

test("the demo sentence keeps the first-row path of the demo preset", async () => {
  reset();

  await withWord(context());

  assert.ok(calls.includes("fresh"));
  assert.ok(calls.includes("goto:/words"));
  assert.ok(calls.includes("enter:私は本を読みます"));
  assert.ok(
    calls.includes("row:first:visible:10000"),
    "the three-row sentence must wait for the first row only",
  );
  assert.ok(
    !calls.includes("row:single"),
    "demanding one row would break words-grid, lesson-example and words-add",
  );
  assert.ok(calls.includes("row:select-first"));
  assert.ok(calls.includes("row:add"));
  assert.ok(
    calls.includes("count:grid:words-card-item:3:20000"),
    "the grid must prove the card was persisted",
  );
});

test("a single-word seed demands exactly one analyzed row", async () => {
  reset();

  await addWord(context(), "少し");

  assert.ok(calls.includes("enter:少し"));
  assert.ok(calls.includes("row:single"));
  assert.ok(
    !calls.some((call) => call.startsWith("row:first:")),
    "the single-word path must not wait on the multi-row branch",
  );
  assert.ok(calls.includes("count:grid:words-card-item:3:20000"));
});
