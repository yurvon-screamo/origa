import assert from "node:assert/strict";
import { mock, test } from "node:test";

import type { Page } from "@playwright/test";
import type { PresetContext } from "./index.ts";

/**
 * AudioRecall is drawn from due Vocabulary cards. The seed is the whole
 * reachability mechanism of the scenario: a card left in the future or
 * with a stale LWW stamp silently produces a different lesson view.
 * Check the written record with a fake store — no browser needed.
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

const { DUE_DATE_STEP_MS, dueWords, selectDueSlice } = await import(
  "./due-words.ts"
);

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

test("due-words makes a bounded slice of known Vocabulary cards due", async () => {
  reset(26);
  const before = Date.now();

  await dueWords(context());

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
    assert.equal(state(entry).stability!.value, 30);
    assert.equal(state(entry).difficulty!.value, 4);
  }
  for (const entry of future) {
    assert.ok(
      Date.parse(state(entry).next_review_date!) > before + 29 * DAY,
      "a card outside the slice must stay out of the due core",
    );
  }

  // The local seed wins the LWW merge with the server snapshot only when
  // every patched card carries a fresh stamp without milliseconds.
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

test("due-words fails loudly when no Vocabulary card has memory state", async () => {
  reset(0);

  await assert.rejects(
    dueWords(context()),
    /due-words: no Vocabulary card with memory state to patch/,
  );
  assert.deepEqual(calls, ["onboarded"]);
  assert.deepEqual(writes, []);
});

test("due-words gives every due card its own date, later cards earlier", async () => {
  reset(26);

  await dueWords(context());

  const all = cards();
  const dates = Array.from({ length: 24 }, (_, i) =>
    Date.parse(state(all[`v-${i}`]).next_review_date!),
  );
  assert.equal(new Set(dates).size, 24, "due dates must be distinct");
  for (let i = 1; i < dates.length; i += 1) {
    assert.equal(
      dates[i - 1] - dates[i],
      DUE_DATE_STEP_MS,
      "the due dates step by one constant",
    );
  }
});

test("the due slice follows the word text, not the stored order", async () => {
  reset(26);
  await dueWords(context());
  const dueWordsForward = dueWordTexts();

  const study = store.knowledge_set!.study_cards!;
  const reversed = Object.fromEntries(Object.entries(study).reverse());
  store = { knowledge_set: { study_cards: reversed } } as SeedStore;

  await dueWords(context());

  assert.deepEqual(dueWordTexts(), dueWordsForward);
});

test("the due slice itself is ordered by word text, then by card id", () => {
  const vocab = (word: string): SeedCard => ({
    card: { Vocabulary: { word: { text: word } } },
  });
  const ids = (stored: Record<string, SeedCard>): string[] =>
    selectDueSlice(stored, 2).map(([id]) => id);

  // apple < banana by code point; the stored map is in another order.
  assert.deepEqual(ids({ m: vocab("banana"), a: vocab("apple") }), ["a", "m"]);
  // Equal words fall back to the card id — the same slice on every map walk.
  assert.deepEqual(ids({ b: vocab("apple"), a: vocab("apple") }), ["a", "b"]);
});

function dueWordTexts(): string[] {
  return Object.values(cards())
    .filter((entry) => entry.memory_history?.current_state?.next_review_date)
    .filter((entry) => {
      const review = Date.parse(
        entry.memory_history!.current_state!.next_review_date!,
      );
      return review < Date.now();
    })
    .map(
      (entry) =>
        (entry.card!.Vocabulary as { word: { text: string } }).word.text,
    )
    .sort();
}
