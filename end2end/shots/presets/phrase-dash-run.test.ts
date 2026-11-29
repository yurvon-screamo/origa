import assert from "node:assert/strict";
import { mock, test } from "node:test";

import type { Page } from "@playwright/test";

import type { PresetContext } from "./index.ts";

/**
 * The seed is the regression signal for the whole task: two Grammar cards,
 * known word cards and fresh LWW stamps are what let the dirty prod phrase
 * survive boot and reach the lesson. A browser is not needed to check the
 * record the preset writes — the fake store stands in for IndexedDB.
 */
const PROD_PHRASE_ID = "00000000003YTM62ZWSHWQPHH5";
const GRAMMAR_RULES = [
  "01G0000000000000006W000000",
  "01G000000000000000JC000000",
];

interface MemoryState {
  stability: { value: number };
  difficulty: { value: number };
  next_review_date: string;
  card_state: string;
}
interface Memory {
  current_state: MemoryState;
  last_review_date: string;
}
interface SeedCard {
  card?: {
    Phrase?: { phrase_id?: string };
    Grammar?: { rule_id?: string };
    Vocabulary?: { word?: { text?: string } };
  };
  memory_history?: Memory;
  is_favorite?: boolean;
  favorite_changed_at?: string | null;
  perfect_streak_since_known?: number;
}
interface SeedStore {
  knowledge_set?: { study_cards?: Record<string, SeedCard> };
}

const calls: string[] = [];
let store: SeedStore = {};
let addedWords: string[] = [];

function reset(): void {
  calls.length = 0;
  store = {};
  addedWords = ["少し", "実"];
}

mock.module("../seed.ts", {
  namedExports: {
    readStoredUser: async () => ({
      key: "user:TEST",
      value: JSON.stringify(store),
    }),
    writeStoredUser: async (_page: Page, key: string, value: string) => {
      calls.push(`write:${key}`);
      store = JSON.parse(value) as SeedStore;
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
mock.module("./with-word.ts", {
  namedExports: {
    addWord: async (_context: PresetContext, text: string) => {
      calls.push(`addWord:${text}`);
      if (!addedWords.includes(text)) return;
      const knowledge = (store.knowledge_set ??= { study_cards: {} });
      const cards = (knowledge.study_cards ??= {});
      cards[`w-${text}`] = {
        card_id: `w-${text}`,
        card: { Vocabulary: { word: { text } } },
      } as SeedCard;
    },
  },
});

const { phraseDashRun } = await import("./phrase-dash-run.ts");

function context(): PresetContext {
  const home = {
    waitFor: async (options: { state: string; timeout: number }) => {
      calls.push(`home:${options.state}:${options.timeout}`);
    },
  };
  const page = {
    reload: async (options: { waitUntil: string }) => {
      calls.push(`reload:${options.waitUntil}`);
    },
    goto: async (url: string) => {
      calls.push(`goto:${url}`);
    },
    getByTestId: (id: string) => {
      assert.equal(id, "home-page");
      return home;
    },
  } as unknown as Page;
  return { page, baseURL: "http://localhost:1487" };
}

function cards(): Record<string, SeedCard> {
  return store.knowledge_set!.study_cards!;
}

function byCardField(
  field: "Phrase" | "Grammar" | "Vocabulary",
  value: string,
): [string, SeedCard][] {
  return Object.entries(cards()).filter(([, entry]) => {
    const payload = entry.card?.[field] as
      | { phrase_id?: string; rule_id?: string; word?: { text?: string } }
      | undefined;
    return (
      payload?.phrase_id === value ||
      payload?.rule_id === value ||
      payload?.word?.text === value
    );
  });
}

test("the seed keeps phrase, grammar and word cards boot-eligible", async () => {
  reset();
  await phraseDashRun(context());

  const phrase = byCardField("Phrase", PROD_PHRASE_ID);
  assert.equal(phrase.length, 1, "exactly one dirty prod phrase card");
  const grammar = GRAMMAR_RULES.map((rule) => byCardField("Grammar", rule));
  assert.ok(
    grammar.every((found) => found.length === 1),
    "both grammar rules need their own card",
  );

  const phraseCard = phrase[0][1];
  assert.equal(
    phraseCard.is_favorite,
    false,
    "no favorite marker in the frame",
  );
  assert.equal(phraseCard.favorite_changed_at, null);
  assert.equal(phraseCard.perfect_streak_since_known, 0);

  const memory = (entry: SeedCard): MemoryState =>
    entry.memory_history!.current_state;
  const stamp = phraseCard.memory_history!.last_review_date;
  assert.ok(Date.parse(stamp) > Date.parse("2020-01-01T00:00:00Z"));
  assert.ok(
    Date.parse(memory(phraseCard).next_review_date) < Date.now(),
    "the phrase must stay due",
  );

  // Every patched card carries the same fresh stamp: the sync merge resolves
  // last_review_date, so an old stamp loses the card at boot.
  const patched = [phraseCard, ...grammar.map((g) => g[0][1])];
  for (const word of addedWords) {
    patched.push(byCardField("Vocabulary", word)[0][1]);
  }
  for (const entry of patched) {
    assert.equal(
      entry.memory_history!.last_review_date,
      stamp,
      "LWW stamp diverges",
    );
    assert.equal(memory(entry).stability.value, 30);
    assert.equal(memory(entry).difficulty.value, 4);
    assert.equal(memory(entry).card_state, "Review");
  }

  // The anchor is due and enters the core; the other word and both grammar
  // cards stay out of the core with a future review date.
  const anchor = byCardField("Vocabulary", "少し")[0][1];
  const tail = byCardField("Vocabulary", "実")[0][1];
  assert.ok(Date.parse(memory(anchor).next_review_date) < Date.now());
  assert.ok(Date.parse(memory(tail).next_review_date) > Date.now());
  for (const g of grammar) {
    assert.ok(
      Date.parse(memory(g[0][1]).next_review_date) > Date.now(),
      "a grammar card in the core would change the lesson frame",
    );
  }

  assert.ok(calls.includes("fresh"));
  assert.ok(calls.includes("addWord:少し"));
  assert.ok(calls.includes("addWord:実"));
  assert.ok(calls.includes("reload:domcontentloaded"));
  assert.ok(calls.includes("goto:/home"));
  assert.ok(calls.includes("home:visible:120000"));
  assert.equal(
    calls.filter((call) => call.startsWith("write:")).length,
    1,
    "the seed writes one user record",
  );
});

test("a missing word card fails loudly instead of seeding a broken lesson", async () => {
  reset();
  addedWords = ["少し"];

  await assert.rejects(
    phraseDashRun(context()),
    /word card 実 was not created/,
  );
  assert.ok(
    !calls.some((call) => call.startsWith("write:")),
    "no partial record may reach the store",
  );
});
