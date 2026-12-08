import assert from "node:assert/strict";
import { mock, test } from "node:test";

import type { Page } from "@playwright/test";
import type { PresetContext } from "./index.ts";

/**
 * The pair's hand is fixed by the stored state, not by the preset's own
 * memory. Check the bytes written into the fake IndexedDB record: a
 * phrase left new or due enters the lesson tail and moves the pair.
 */
const USER_KEY = "user:TEST";
const PAIRED = [
  "01JQ0000000000000000000001",
  "01JQ0000000000000000000002",
] as const;
const PAIR_DATES = ["2020-01-01T00:00:00Z", "2020-01-03T00:00:00Z"] as const;

interface MemoryState {
  stability?: { value?: number };
  difficulty?: { value?: number };
  next_review_date?: string;
  card_state?: string;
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
    readStoredUser: async () => {
      calls.push("read");
      return {
        key: USER_KEY,
        value: JSON.stringify(store),
      };
    },
    writeStoredUser: async (_page: Page, key: string, value: string) => {
      writes.push({ key, value: JSON.parse(value) as SeedStore });
      calls.push(`write:${key}`);
      store = JSON.parse(value) as SeedStore;
    },
  },
});
mock.module("./due-words.ts", {
  namedExports: {
    dueWords: async () => {
      calls.push("due-words");
    },
  },
});

const { assertNoLoosePhraseCards, phraseListen } = await import(
  "./phrase-listen.ts"
);

function phraseCard(id: string, memory = true): SeedCard {
  return {
    card: { Phrase: { phrase_id: `corpus-${id}` } },
    memory_history: memory
      ? {
          current_state: {
            stability: { value: 1 },
            difficulty: { value: 9 },
            next_review_date: "2020-01-02T00:00:00Z",
            card_state: "Review",
          },
          last_review_date: "2020-01-02T00:00:00Z",
        }
      : null,
  };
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
  return { page, baseURL: "http://localhost:1468" };
}

function reset(): void {
  calls = [];
  writes = [];
  store = {
    knowledge_set: {
      study_cards: {
        "p-with-state": phraseCard("with-state"),
        "p-new": phraseCard("new", false),
        v: { card: { Vocabulary: { word: { text: "word" } } } },
      },
    },
  };
}

function cards(): Record<string, SeedCard> {
  return store.knowledge_set!.study_cards!;
}

function state(entry: SeedCard): MemoryState {
  return entry.memory_history!.current_state!;
}

test("phrase-listen moves every corpus phrase out of the new and due tails", async () => {
  reset();
  const before = Date.now();

  await phraseListen(context());

  // The guard reads the record AFTER the final reload and /home wait,
  // not the preset's own memory before them.
  assert.deepEqual(calls, [
    "due-words",
    "read",
    "write:user:TEST",
    "reload:domcontentloaded",
    "url:/\\/home$/:120000",
    "read",
  ]);
  assert.equal(writes.length, 1);

  for (const id of ["p-with-state", "p-new"]) {
    assert.equal(
      state(cards()[id]).next_review_date,
      "2099-01-01T00:00:00Z",
      `${id} must not be new or due`,
    );
    assert.equal(state(cards()[id]).stability?.value, 6);
    assert.equal(state(cards()[id]).difficulty?.value, 5);
    assert.equal(state(cards()[id]).card_state, "Review");
    const stamp = cards()[id].memory_history!.last_review_date!;
    assert.match(stamp, /^\d{4}-\d\d-\d\dT\d\d:\d\d:\d\dZ$/);
    assert.ok(Math.abs(Date.parse(stamp) - before) < 60_000);
  }
  assert.equal(
    state(cards()["p-new"]).next_review_date,
    state(cards()["p-with-state"]).next_review_date,
    "both patched phrases share the same future date",
  );
  assert.equal(cards().v.memory_history, undefined, "words are untouched");

  const stamp = cards()["p-new"].memory_history!.last_review_date;
  for (const [index, id] of PAIRED.entries()) {
    const entry = cards()[id];
    assert.equal(state(entry).next_review_date, PAIR_DATES[index]);
    assert.equal(
      entry.memory_history!.last_review_date,
      stamp,
      "the local LWW stamp of the pair matches the patched phrases",
    );
  }

  await assertNoLoosePhraseCards(context().page);
});

test("a phrase left new or due is named by the guard", async () => {
  reset();
  await phraseListen(context());
  store.knowledge_set!.study_cards!["p-stray"] = phraseCard("stray", false);

  await assert.rejects(
    assertNoLoosePhraseCards(context().page),
    /phrase-listen: 1 phrase card\(s\) outside the pair are new or due: p-stray/,
  );
});

test("a due phrase with a review state is named by the guard", async () => {
  // `new` alone is not the loose case: a card with a stale next_review_date
  // still enters the lesson tail and moves the seeded pair.
  reset();
  await phraseListen(context());
  store.knowledge_set!.study_cards!["p-due"] = phraseCard("due", true);

  await assert.rejects(
    assertNoLoosePhraseCards(context().page),
    /phrase-listen: 1 phrase card\(s\) outside the pair are new or due: p-due/,
  );
});

test("the preset itself rejects when the stored hand turned loose after the reload", async () => {
  reset();
  const ctx = context();
  const reload = ctx.page.reload.bind(ctx.page);
  ctx.page.reload = async (options) => {
    const response = await reload(options);
    // A writer after the preset's write re-introduces a loose phrase.
    store.knowledge_set!.study_cards!["p-stray"] = phraseCard("stray", false);
    return response;
  };

  await assert.rejects(
    phraseListen(ctx),
    /phrase-listen: 1 phrase card\(s\) outside the pair are new or due: p-stray/,
  );
});

test("a phrase whose state carries no review date is named by the guard", async () => {
  reset();
  await phraseListen(context());
  const undated = phraseCard("undated", true);
  delete undated.memory_history!.current_state!.next_review_date;
  store.knowledge_set!.study_cards!["p-undated"] = undated;

  await assert.rejects(
    assertNoLoosePhraseCards(context().page),
    /phrase-listen: 1 phrase card\(s\) outside the pair are new or due: p-undated/,
  );
});
