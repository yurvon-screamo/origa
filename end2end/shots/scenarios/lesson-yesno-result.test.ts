import assert from "node:assert/strict";
import { test } from "node:test";

import type { Page } from "@playwright/test";

import type { ShotEntry } from "../manifest.ts";
import { expectPinnedGoals } from "../pin.ts";
import type { ShotSink } from "../types.ts";
import { GOALS, visitCard } from "./lesson-yesno-result.ts";

/**
 * The pinned hand of `lesson-yesno-result` is kanji-only; these fakes pin
 * which result surfaces the visit frames and that a hand without the
 * single-select quiz leaves its goal open (the drift, not a silent skip).
 */
type Screen = "yesno" | "yesno-result" | "quiz" | "quiz-result" | "multi";

/** The test ids on screen — the DOM shape each state renders. */
const VISIBLE: Record<Screen, readonly string[]> = {
  yesno: ["yesno-no-btn"],
  "yesno-result": ["yesno-full-card-expand", "kanji-details-toggle"],
  quiz: ["quiz-option-0"],
  "quiz-result": ["quiz-feedback-strip", "kanji-details-toggle"],
  multi: ["quiz-submit-btn", "quiz-option-0"],
};

/** The screen a click moves to. */
const CLICKS: Partial<Record<string, Screen>> = {
  "yesno-no-btn": "yesno-result",
  "quiz-option-0": "quiz-result",
};

function fakePage(start: Screen): Page {
  let screen = start;
  const locator = (id: string) => ({
    async waitFor(_options: { state: string; timeout?: number }) {
      if (!VISIBLE[screen].includes(id))
        throw new Error(`${id} is not visible`);
      return true;
    },
    async isVisible() {
      return VISIBLE[screen].includes(id);
    },
    async click() {
      if (!VISIBLE[screen].includes(id)) {
        throw new Error(`${id} is not clickable`);
      }
      screen = CLICKS[id] ?? screen;
    },
  });
  return {
    getByTestId: (id: string) => locator(id),
    waitForTimeout: () => Promise.resolve(),
    // The gap probe of uwuwu#937: the shipped margins the scenario asserts.
    evaluate: () =>
      Promise.resolve({ noRow: "16px", dontKnow: "16px", gap: 16 }),
  } as unknown as Page;
}

function fakeSink(): ShotSink & {
  markers: Array<{ name: string; marker: string }>;
} {
  const markers: Array<{ name: string; marker: string }> = [];
  return {
    markers,
    entries: [],
    shot: async (name: string, options: { marker: string }) => {
      markers.push({ name, marker: options.marker });
      return { screen: name, file: "fake.png" } as unknown as ShotEntry;
    },
  } as unknown as ShotSink & {
    markers: Array<{ name: string; marker: string }>;
  };
}

test("the yes/no result frames the plain and the expanded card", async () => {
  const sink = fakeSink();

  const captured = await visitCard(fakePage("yesno"), sink, new Set());

  assert.deepEqual(captured, ["yesno", "yesno-expanded"]);
  assert.deepEqual(sink.markers, [
    { name: "yesno-result", marker: "yesno-full-card-expand" },
    { name: "yesno-result-expanded", marker: "kanji-details-toggle" },
  ]);
});

test("the single-select quiz result is framed on its feedback strip", async () => {
  const sink = fakeSink();

  const captured = await visitCard(fakePage("quiz"), sink, new Set());

  assert.deepEqual(captured, ["quiz", "quiz-expanded"]);
  assert.deepEqual(sink.markers, [
    { name: "quiz-result", marker: "quiz-feedback-strip" },
    { name: "quiz-result-expanded", marker: "kanji-details-toggle" },
  ]);
});

test("a multi-select quiz is left to the walk — no frame, no goal", async () => {
  const sink = fakeSink();

  const captured = await visitCard(fakePage("multi"), sink, new Set());

  assert.deepEqual(captured, []);
  assert.deepEqual(sink.markers, []);
});

test("a hand without the single-select quiz leaves the quiz goals open — a drift", async () => {
  const sink = fakeSink();
  const done = new Set<string>();

  const captured = await visitCard(fakePage("yesno"), sink, done);
  for (const goal of captured) done.add(goal);

  assert.throws(
    () => expectPinnedGoals(done, GOALS, 10),
    /scenario goals \[quiz, quiz-expanded\] not captured within 10 cards/,
  );
});

test("a captured goal is not framed twice", async () => {
  const sink = fakeSink();
  const done = new Set(["yesno", "yesno-expanded"]);

  const captured = await visitCard(fakePage("yesno"), sink, done);

  assert.deepEqual(captured, []);
  assert.deepEqual(sink.markers, []);
});
