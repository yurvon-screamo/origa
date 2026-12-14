import assert from "node:assert/strict";
import { mock, test } from "node:test";

import type { Page } from "@playwright/test";

import type { PresetContext } from "./index.ts";

/**
 * `addWord` is the shared step behind the phrase seed and the demo preset.
 * The regression it pins: a sentence analyzes into several rows while a
 * single word yields one, so the demo path must not demand a single row.
 *
 * The fake grid models the app persisting one card; `toHaveCount` fails when
 * the preset asks for anything else. The real persistence fact belongs to
 * the live capture — the unit only pins the requested count and step order.
 */
const calls: string[] = [];
let gridCount = 0;
let gridAfterAdd = 0;

function reset(): void {
  calls.length = 0;
  gridCount = 2;
  gridAfterAdd = 3;
}

mock.module("@playwright/test", {
  namedExports: {
    expect: (target: { label: string }) => ({
      toHaveCount: async (expected: number, options: { timeout: number }) => {
        calls.push(`count:${target.label}:${expected}:${options.timeout}`);
        assert.equal(
          expected,
          gridAfterAdd,
          "the count assertion must match the grid after the card is added",
        );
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

  assert.deepEqual(calls, [
    "fresh",
    "goto:/words",
    "page:wait:30000",
    "count-before:words-card-item",
    "modal:open",
    "enter:私は本を読みます。中",
    "analyze",
    "row:first:visible:10000",
    "row:select-first",
    "row:add",
    "count:grid:words-card-item:3:20000",
  ]);
});

test("a single-word seed demands exactly one analyzed row", async () => {
  reset();

  await addWord(context(), "少し");

  assert.deepEqual(calls, [
    "goto:/words",
    "page:wait:30000",
    "count-before:words-card-item",
    "modal:open",
    "enter:少し",
    "analyze",
    "row:single",
    "row:select-first",
    "row:add",
    "count:grid:words-card-item:3:20000",
  ]);
});
