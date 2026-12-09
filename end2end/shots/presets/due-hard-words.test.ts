import assert from "node:assert/strict";
import { mock, test } from "node:test";

import type { Page } from "@playwright/test";
import type { PresetContext } from "./index.ts";

/**
 * The hard-vocabulary seed is the reachability mechanism of the
 * review-body targets: only high-difficulty review cards deal the
 * YesNo view, and only cards with memory state take the patch. Check
 * the written record with a fake store — no browser needed.
 */
const USER_KEY = "user:TEST";
const DAY = 24 * 60 * 60 * 1000;

interface MemoryState {
  stability?: { value?: number };
  difficulty?: { value?: number };
  next_review_date?: string;
}
interface SeedCard {
  card?: Record<string, unknown>;
  memory_history?: {
    current_state?: MemoryState | null;
    last_review_date?: string | null;
  } | null;
}
interface SeedStore {
  knowledge_set?: { study_cards?: Record<string, SeedCard> };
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
mock.module("./onboarded.ts", {
  namedExports: {
    onboarded: async () => {
      calls.push("onboarded");
    },
  },
});

const { dueHardWords } = await import("./due-hard-words.ts");

function card(kind: string, index: number, memory = true): SeedCard {
  const old = new Date(Date.now() - 5 * DAY).toISOString();
  return {
    card: {
      [kind]: { word: { text: `${kind}-${String(index).padStart(3, "0")}` } },
    },
    memory_history: memory
      ? {
          current_state: {
            stability: { value: 1 },
            difficulty: { value: 9 },
            next_review_date: old,
          },
          last_review_date: old,
        }
      : null,
  };
}

function cards(): Record<string, SeedCard> {
  return store.knowledge_set!.study_cards!;
}

function state(entry: SeedCard): MemoryState {
  return entry.memory_history!.current_state!;
}

function context(): PresetContext {
  const page = {
    reload: async (options: { waitUntil: string }) => {
      calls.push(`reload:${options.waitUntil}`);
    },
    waitForURL: async (pattern: RegExp, options: { timeout: number }) => {
      calls.push(`url:${String(pattern)}:${options.timeout}`);
    },
  } as unknown as Page;
  return { page, baseURL: "http://localhost:1489" };
}

function reset(vocabulary: number, withMemory = true): void {
  calls = [];
  writes = [];
  const study: Record<string, SeedCard> = {};
  for (let i = 0; i < vocabulary; i++) {
    study[`v-${i}`] = card("Vocabulary", i, withMemory);
  }
  study["k-0"] = card("Kanji", 0);
  study["v-no-memory"] = card("Vocabulary", 999, false);
  store = { knowledge_set: { study_cards: study } };
}

test("due-hard-words makes a bounded slice of Vocabulary cards due and hard", async () => {
  reset(26);
  const before = Date.now();

  await dueHardWords(context());

  assert.deepEqual(calls, [
    "onboarded",
    "write:user:TEST",
    "reload:domcontentloaded",
    "url:/\\/home$/:120000",
  ]);
  assert.equal(writes.length, 1);
  assert.equal(writes[0].key, USER_KEY);

  const all = cards();
  const due = Array.from({ length: 24 }, (_, i) => all[`v-${i}`]);
  const future = [all["v-24"], all["v-25"], all["k-0"]];
  for (const entry of due) {
    const review = Date.parse(state(entry).next_review_date!);
    assert.ok(review < before, "a due card must not sit in the future");
    assert.ok(review > before - 2 * DAY, "due date must be one day back");
    // Pinned against the Rust thresholds (memory/mod.rs: the difficulty
    // threshold and the stability cap are both 7.0): a shift there
    // silently returns the writing card to the hand.
    const stability = state(entry).stability!.value!;
    const difficulty = state(entry).difficulty!.value!;
    assert.equal(stability, 5.0);
    assert.equal(difficulty, 7.5);
    assert.ok(difficulty >= 7.0);
    assert.ok(stability < 7.0);
  }
  for (const entry of future) {
    assert.ok(
      Date.parse(state(entry).next_review_date!) > before + 29 * DAY,
      "a card outside the slice must stay out of the due core",
    );
  }

  for (const entry of [...due, ...future]) {
    const stamp = entry.memory_history!.last_review_date!;
    assert.match(stamp, /^\d{4}-\d\d-\d\dT\d\d:\d\d:\d\dZ$/);
    assert.ok(Math.abs(Date.parse(stamp) - before) < 60_000);
  }
  assert.equal(
    all["v-no-memory"].memory_history,
    null,
    "a card without state must be left alone",
  );
});

test("due-hard-words fails loudly when no Vocabulary card has memory state", async () => {
  reset(0);

  await assert.rejects(
    dueHardWords(context()),
    /due-hard-words: no Vocabulary card with memory state to patch/,
  );
  assert.deepEqual(calls, ["onboarded"]);
  assert.deepEqual(writes, []);
});
