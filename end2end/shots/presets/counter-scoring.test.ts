import assert from "node:assert/strict";
import { mock, test } from "node:test";

import type { Page } from "@playwright/test";
import type { PresetContext } from "./index.ts";

/**
 * The screen is reached by data, not by a 2500-click walk. The proof is
 * the bytes written into the stored user: one new counter card, a
 * non-terminal imported-set marker that keeps /onboarding on the scoring
 * step, and the reload that makes the app read them.
 */
const USER_KEY = "user:TEST";
const COUNTER_CARD_ID = "01JCBZ8QK0AX4W7YH2Z5P9T3GE";
const RESUMED_SET_ID = "__counter_scoring_preset__";

interface SeedStore {
  imported_sets?: string[];
  knowledge_set?: { study_cards?: Record<string, unknown> };
}

let store: SeedStore = {};
let writes: Array<{ key: string; value: SeedStore }> = [];
let calls: string[] = [];

mock.module("../seed.ts", {
  namedExports: {
    readStoredUser: async () => ({
      key: USER_KEY,
      value: JSON.stringify(store),
    }),
    writeStoredUser: async (_page: Page, key: string, value: string) => {
      writes.push({ key, value: JSON.parse(value) as SeedStore });
      calls.push(`write:${key}`);
      store = JSON.parse(value) as SeedStore;
    },
  },
});

const { counterScoring } = await import("./counter-scoring.ts");

function context(): PresetContext {
  const page = {
    reload: async (options: { waitUntil: string }) => {
      calls.push(`reload:${options.waitUntil}`);
    },
    waitForURL: async (pattern: RegExp, options: { timeout: number }) => {
      calls.push(`url:${String(pattern)}:${options.timeout}`);
    },
  } as unknown as Page;
  return { page, baseURL: "http://localhost:1490" };
}

function reset(): void {
  calls = [];
  writes = [];
  store = {
    imported_sets: ["__onboarding_skipped__"],
    knowledge_set: {
      study_cards: {
        "old-vocabulary-card": { card: { Vocabulary: {} }, memory_history: {} },
      },
    },
  };
}

test("seeds exactly one new counter card ahead of scoring", async () => {
  reset();

  await counterScoring(context());

  assert.deepEqual(calls, [
    `write:${USER_KEY}`,
    "reload:domcontentloaded",
    "url:/\\/onboarding$/:120000",
  ]);
  assert.equal(writes.length, 1);
  const written = writes[0].value;
  assert.deepEqual(written.imported_sets, [RESUMED_SET_ID]);
  const cards = written.knowledge_set?.study_cards ?? {};
  assert.deepEqual(Object.keys(cards), [COUNTER_CARD_ID]);
  const card = cards[COUNTER_CARD_ID] as {
    card_id: string;
    card: { Counter: { suffix: string; bindings: unknown[] } };
    memory_history: Record<string, unknown>;
  };
  assert.equal(card.card_id, COUNTER_CARD_ID);
  assert.equal(card.card.Counter.suffix, "つ");
  assert.deepEqual(card.card.Counter.bindings, []);
  assert.deepEqual(card.memory_history, {});
});

test("the marker never uses an onboarding terminal sentinel", async () => {
  // The two terminal values are defined in `origa/src/domain/user.rs`.
  // Naming them here pins the contract instead of guessing a prefix:
  // either one sends /onboarding straight to /home.
  const terminal = ["__onboarding_completed__", "__onboarding_skipped__"];

  reset();

  await counterScoring(context());

  const written = writes[0].value;
  assert.equal(written.imported_sets?.length, 1);
  assert.equal(terminal.includes(written.imported_sets?.[0] ?? ""), false);
});
