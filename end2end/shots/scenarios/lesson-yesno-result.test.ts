import assert from "node:assert/strict";
import { test } from "node:test";

import type { ShotEntry } from "../manifest.ts";
import type { ShotContext, ShotSink } from "../types.ts";
import { FakeHand, asPage } from "./fake-hand.ts";
import {
  GOALS,
  lessonYesnoResultScenario,
  visitCard,
} from "./lesson-yesno-result.ts";

/**
 * The pinned hand of `lesson-yesno-result` is kanji-only; these fakes pin
 * which result surfaces the visit frames, that the run walks the hand, and
 * that a hand without the single-select quiz fails as a drift instead of
 * passing without the frame. Kanji yes/no was removed from the product
 * (6896e7c89), so the visit no longer frames it.
 */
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

function context(hand: FakeHand): ShotContext {
  return {
    page: asPage(hand),
    context: {} as never,
    baseURL: "http://localhost:2749",
    locale: "ru-RU",
    viewport: "desktop",
  } as unknown as ShotContext;
}

test("the single-select quiz result is framed on its result body", async () => {
  const hand = new FakeHand([{ kind: "quiz" }]);
  const sink = fakeSink();

  const captured = await visitCard(asPage(hand), sink, new Set());

  assert.deepEqual(captured, ["quiz", "quiz-expanded"]);
  assert.deepEqual(sink.markers, [
    { name: "quiz-result", marker: "quiz-result-body" },
    { name: "quiz-result-expanded", marker: "kanji-details-toggle" },
  ]);
});

test("a multi-select quiz is left to the walk — no frame, no goal", async () => {
  const hand = new FakeHand([{ kind: "quiz", multi: true }]);
  const sink = fakeSink();

  const captured = await visitCard(asPage(hand), sink, new Set());

  assert.deepEqual(captured, []);
  assert.deepEqual(sink.markers, []);
});

test("a captured goal is not framed twice", async () => {
  const hand = new FakeHand([{ kind: "quiz" }]);
  const sink = fakeSink();
  const done = new Set(["quiz", "quiz-expanded"]);

  const captured = await visitCard(asPage(hand), sink, done);

  assert.deepEqual(captured, []);
  assert.deepEqual(sink.markers, []);
});

test("the ordered hand captures both quiz frames in one walk", async () => {
  const hand = new FakeHand([{ kind: "quiz" }]);
  const sink = fakeSink();

  await lessonYesnoResultScenario.run(context(hand), sink);

  assert.deepEqual(
    sink.markers.map((marker) => marker.name),
    ["quiz-result", "quiz-result-expanded"],
  );
});

test("a hand without the single-select quiz is a drift naming the quiz goals", async () => {
  // The hand deals only a multi-select quiz: the kind is seen (the expect
  // passes) but the single-select frames never come, and a pinned hand must
  // not pass on a shorter walk.
  const hand = new FakeHand([
    { kind: "quiz", multi: true },
    { kind: "complete" },
  ]);
  const sink = fakeSink();

  await assert.rejects(
    lessonYesnoResultScenario.run(context(hand), sink),
    /pinned lesson drifted: scenario goals \[quiz, quiz-expanded\] not captured within 10 cards/,
  );

  assert.deepEqual(GOALS, new Set(["quiz", "quiz-expanded"]));
  assert.deepEqual(
    sink.markers.map((marker) => marker.name),
    [],
  );
});
