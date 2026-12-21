import assert from "node:assert/strict";
import { test } from "node:test";

import { seedDueCards } from "./seed.ts";

/**
 * The due-seed contract (uwuwu#2864): the product counts a Counter card
 * by its bindings (`CounterCard::is_review_due`, uwuwu#2487), never by
 * the semantic date alone, so the seed must neutralize Counter cards
 * structurally instead of recruiting them into the due target. These
 * pins were red against the pre-fix seed, which took Counter cards
 * into the first `dueTarget` by their semantic date and left their
 * bindings untouched.
 */

const DAY_MS = 24 * 60 * 60 * 1000;
const NOW = new Date("2026-12-21T12:00:00Z");
const NOW_STAMP = "2026-12-21T12:00:00Z";
const OLD_STAMP = "2020-01-01T00:00:00Z";

const iso = (ms: number): string =>
  new Date(ms).toISOString().replace(/\.\d{3}Z$/, "Z");
const pastDate = (): string => iso(Date.now() - DAY_MS);
const futureDate = (): string => iso(Date.now() + 30 * DAY_MS);

interface MemoryWire {
  current_state: { next_review_date: string } | null;
  last_review_date: string;
}

interface BindingWire {
  number: number;
  memory: MemoryWire;
}

interface CardWire {
  card: Record<string, unknown>;
  memory_history: MemoryWire;
}

interface UserWire {
  knowledge_set: { study_cards: Record<string, CardWire> };
}

function memory(nextReviewDate: string | null): MemoryWire {
  return {
    current_state:
      nextReviewDate === null ? null : { next_review_date: nextReviewDate },
    last_review_date: OLD_STAMP,
  };
}

function vocabCard(nextReviewDate: string | null): CardWire {
  return {
    card: { Vocabulary: { word: { text: "word" } } },
    memory_history: memory(nextReviewDate),
  };
}

function counterCard(
  semanticDate: string | null,
  bindings: Array<[number, string | null]>,
): CardWire {
  return {
    card: {
      Counter: {
        suffix: "本",
        bindings: bindings.map(([number, date]) => ({
          number,
          memory: memory(date),
        })),
      },
    },
    memory_history: memory(semanticDate),
  };
}

function userJson(cards: Record<string, CardWire>): string {
  return JSON.stringify({ knowledge_set: { study_cards: cards } });
}

function bindingsOf(card: CardWire): BindingWire[] {
  const counter = card.card.Counter as { bindings: BindingWire[] };
  return counter.bindings;
}

function dateMs(isoDate: string | undefined): number {
  assert.ok(isoDate, "expected a next_review_date");
  return new Date(isoDate).getTime();
}

test("seedDueCards excludes Counter cards from the due target and pushes their due bindings into the future", () => {
  // Arrange: the Counter comes first in stored order, so the pre-fix
  // seed recruited it into the target by its semantic date.
  const input = userJson({
    counter: counterCard(pastDate(), [
      [1, pastDate()],
      [2, null],
    ]),
    vocabA: vocabCard(pastDate()),
    vocabB: vocabCard(pastDate()),
    vocabC: vocabCard(pastDate()),
  });

  // Act
  const { json, due } = seedDueCards(input, NOW, 2);
  const out = (JSON.parse(json) as UserWire).knowledge_set.study_cards;
  const counter = out.counter as CardWire;

  // Assert
  assert.equal(due, 2);
  const nowMs = Date.now();
  assert.ok(
    dateMs(counter.memory_history.current_state?.next_review_date) > nowMs,
    "counter semantic date is parked in the future",
  );
  assert.equal(counter.memory_history.last_review_date, NOW_STAMP);
  const [dueBinding, newcomerBinding] = bindingsOf(counter) as [
    BindingWire,
    BindingWire,
  ];
  assert.ok(
    dateMs(dueBinding.memory.current_state?.next_review_date) > nowMs,
    "due binding is parked in the future",
  );
  assert.equal(dueBinding.memory.last_review_date, NOW_STAMP);
  assert.equal(
    newcomerBinding.memory.current_state,
    null,
    "a newcomer binding keeps having no review state",
  );
  assert.ok(
    dateMs(out.vocabA?.memory_history.current_state?.next_review_date) <
      nowMs,
    "first non-Counter card becomes due",
  );
  assert.ok(
    dateMs(out.vocabB?.memory_history.current_state?.next_review_date) <
      nowMs,
    "second non-Counter card becomes due",
  );
  assert.ok(
    dateMs(out.vocabC?.memory_history.current_state?.next_review_date) >
      nowMs,
    "third non-Counter card stays in the future",
  );
});

test("seedDueCards neutralizes bindings of a Counter card without a semantic review state", () => {
  // Arrange: a new Counter (no semantic state) whose binding is due —
  // the product counts it through the binding, so the seed must park
  // the binding without inventing a semantic state.
  const input = userJson({
    counter: counterCard(null, [[1, pastDate()]]),
    vocab: vocabCard(pastDate()),
  });

  // Act
  const { json, due } = seedDueCards(input, NOW, 1);
  const out = (JSON.parse(json) as UserWire).knowledge_set.study_cards;
  const counter = out.counter as CardWire;

  // Assert
  assert.equal(due, 1);
  assert.equal(
    counter.memory_history.current_state,
    null,
    "no semantic review state is invented",
  );
  const [binding] = bindingsOf(counter) as [BindingWire];
  assert.ok(
    dateMs(binding.memory.current_state?.next_review_date) > Date.now(),
    "the due binding is parked in the future",
  );
  assert.equal(binding.memory.last_review_date, NOW_STAMP);
  assert.ok(
    dateMs(out.vocab?.memory_history.current_state?.next_review_date) <
      Date.now(),
    "the single due slot goes to the Vocabulary card",
  );
});

test("seedDueCards counts only Vocabulary, Kanji and Grammar toward the due target", () => {
  // Arrange
  const kind = (name: string): CardWire => ({
    card: { [name]: {} },
    memory_history: memory(pastDate()),
  });
  const input = userJson({
    phrase: kind("Phrase"),
    example: kind("Example"),
    kanji: kind("Kanji"),
    grammar: kind("Grammar"),
    vocab: vocabCard(pastDate()),
  });

  // Act
  const { json, due } = seedDueCards(input, NOW, 2);
  const out = (JSON.parse(json) as UserWire).knowledge_set.study_cards;

  // Assert
  assert.equal(due, 2);
  const nowMs = Date.now();
  for (const id of ["phrase", "example", "vocab"]) {
    assert.ok(
      dateMs(out[id]?.memory_history.current_state?.next_review_date) >
        nowMs,
      `${id} stays in the future`,
    );
  }
  for (const id of ["kanji", "grammar"]) {
    assert.ok(
      dateMs(out[id]?.memory_history.current_state?.next_review_date) <
        nowMs,
      `${id} becomes due`,
    );
  }
});

test("seedDueCards bumps last_review_date on every patched card so the local seed wins the merge", () => {
  // Arrange
  const input = userJson({
    vocabA: vocabCard(futureDate()),
    vocabB: vocabCard(pastDate()),
  });

  // Act
  const { json } = seedDueCards(input, NOW, 1);
  const out = (JSON.parse(json) as UserWire).knowledge_set.study_cards;

  // Assert
  for (const id of ["vocabA", "vocabB"]) {
    assert.equal(
      out[id]?.memory_history.last_review_date,
      NOW_STAMP,
      `${id} carries the seed stamp`,
    );
  }
});
