import assert from "node:assert/strict";
import { mock, test } from "node:test";

import type { Page } from "@playwright/test";
import type { PresetContext } from "./index.ts";

/**
 * `due-corpus` is the seed of the reading-quiz scenario: the lesson
 * orders cards by review date, so the due kanji must take their dates
 * from the kanji text, not from the stored map — otherwise one pinned
 * seed would build a different hand on a different profile.
 */
const USER_KEY = "user:TEST";
const DAY = 24 * 60 * 60 * 1000;

interface SeedCard {
  card?: Record<string, unknown>;
  memory_history?: {
    current_state?: { next_review_date?: string } | null;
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

const { dueCorpus } = await import("./due-corpus.ts");
const { DUE_DATE_STEP_MS } = await import("./due-words.ts");

function withMemory(card: Record<string, unknown>): SeedCard {
  const old = new Date(Date.now() - 5 * DAY).toISOString();
  return {
    card,
    memory_history: {
      current_state: { next_review_date: old },
      last_review_date: old,
    },
  };
}

function kanji(text: string): SeedCard {
  return withMemory({ Kanji: { kanji: { text } } });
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

function reviewDate(entry: SeedCard): number {
  return Date.parse(entry.memory_history!.current_state!.next_review_date!);
}

function cards(): Record<string, SeedCard> {
  return store.knowledge_set!.study_cards!;
}

/** Three kanji of known code-point order: 学 < 桜 < 雨. */
const KANJI_ORDER = ["学", "桜", "雨"] as const;

function reset(): void {
  calls = [];
  writes = [];
  store = {
    knowledge_set: {
      study_cards: {
        // The stored map is in the reverse of the code-point order.
        "k-rain": kanji("雨"),
        "k-sakura": kanji("桜"),
        "k-school": kanji("学"),
        "v-one": withMemory({ Vocabulary: { word: { text: "一" } } }),
        "g-no-memory": { card: { GrammarRule: { rule_id: "n5-1" } } },
      },
    },
  };
}

test("due-corpus dates the due kanji by their text, not by the stored map", async () => {
  reset();
  const before = Date.now();

  await dueCorpus(context());

  // The shape of the run, not its timeouts or message text: the corpus
  // first, then the seeded profile, then a reload that lands on home.
  assert.equal(calls[0], "onboarded", "the corpus is imported first");
  assert.ok(calls.includes("write:user:TEST"), "the seeded profile is written");
  assert.ok(
    calls.some((call) => call.startsWith("reload:")),
    "the page reloads",
  );
  assert.ok(
    calls.some((call) => call.startsWith("url:/\\/home$/")),
    "the reload lands on home",
  );
  assert.equal(writes.length, 1);
  assert.equal(writes[0].key, USER_KEY);

  const dates = KANJI_ORDER.map((text) => {
    const id = Object.entries(cards()).find(
      ([, entry]) =>
        (entry.card?.Kanji as { kanji?: { text?: string } } | undefined)?.kanji
          ?.text === text,
    )![0];
    return reviewDate(cards()[id]);
  });
  assert.equal(
    new Set(dates).size,
    KANJI_ORDER.length,
    "dates must be distinct",
  );
  for (let i = 0; i < dates.length; i += 1) {
    assert.ok(
      Math.abs(before - DAY - i * DUE_DATE_STEP_MS - dates[i]) < 60_000,
      `${KANJI_ORDER[i]} takes date ${i} of the code-point order`,
    );
  }
});

test("due-corpus leaves a card without a memory state alone", async () => {
  reset();

  await dueCorpus(context());

  assert.equal(cards()["g-no-memory"].memory_history, undefined);
});

test("due-corpus pushes everything else a month out", async () => {
  reset();
  const before = Date.now();

  await dueCorpus(context());

  assert.ok(
    reviewDate(cards()["v-one"]) > before + 29 * DAY,
    "a non-kanji card must not stay due",
  );
});

test("due-corpus bumps the stamp so the local seed wins the LWW merge", async () => {
  reset();
  const before = Date.now();

  await dueCorpus(context());

  for (const entry of Object.values(cards())) {
    const stamp = entry.memory_history?.last_review_date;
    if (stamp === undefined) continue;
    assert.ok(
      stamp !== null && Date.parse(stamp) >= before - 1_000,
      "every patched card carries a fresh review stamp",
    );
  }
});
