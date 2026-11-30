import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

import type { Page } from "@playwright/test";
import type { ShotSink } from "../types.ts";

import { lessonExampleAudioScenario } from "./lesson-example-audio.ts";

/**
 * The example-audio view is reached by a bounded walk, not by a direct
 * route. These fakes pin the discriminator, the settling pause before
 * the frame and every early exit of the walk.
 */
interface Card {
  unavailable?: boolean;
  audio?: boolean;
  question: string;
  /** Both next controls are absent when false. */
  next?: boolean;
  /** The named control detaches on click; the other one must still work. */
  nextClickFails?: string;
}

const HINT = "Прослушайте предложение";
const NEXT_CONTROLS = ["lesson-example-next", "lesson-example-understood"];

/** The discriminator is a copy of the shipped locale; pin the copy. */
test("the discriminator is the Russian example_listen copy", () => {
  const ru = JSON.parse(
    readFileSync(
      new URL("../../../origa_ui/locales/ru.json", import.meta.url),
      "utf8",
    ),
  ) as { lesson: { example_listen: string } };
  assert.equal(HINT, ru.lesson.example_listen);
});

function fakePage(cards: Card[], calls: string[]) {
  let index = 0;
  const advance = (id: string) => {
    calls.push(`click:${id}`);
    index += 1;
  };
  const locator = (
    id: string,
    visible: boolean,
    onAdvance?: (id: string) => void,
    clickFails = false,
  ) => ({
    async waitFor(options: { state: string; timeout: number }) {
      calls.push(`wait:${id}:${options.state}:${options.timeout}`);
      if (!visible) throw new Error(`not visible: ${id}`);
      return undefined;
    },
    async click() {
      if (clickFails) throw new Error("detached element");
      onAdvance?.(id);
    },
    async innerText() {
      return cards[index]?.question ?? "";
    },
  });
  const page = {
    async goto(url: string) {
      calls.push(`goto:${url}`);
      index = 0;
    },
    async waitForTimeout(ms: number) {
      calls.push(`settle:${ms}`);
    },
    async reload(options: { waitUntil: string }) {
      calls.push(`reload:${options.waitUntil}`);
      index = 0;
    },
    getByTestId(id: string) {
      const card = cards[index];
      if (id === "lesson-page") return locator(id, true);
      if (id === "lesson-example-unavailable") {
        return locator(id, Boolean(card?.unavailable));
      }
      if (id === "lesson-example-audio") {
        return locator(id, Boolean(card?.audio));
      }
      if (id === "lesson-example-ja") return locator(id, true);
      if (NEXT_CONTROLS.includes(id)) {
        return locator(
          id,
          card?.next !== false,
          advance,
          card?.nextClickFails === id,
        );
      }
      throw new Error(`unexpected test id ${id}`);
    },
  } as unknown as Page;
  return page;
}

function fakeSink(
  shots: Array<{ name: string; marker: string }>,
  calls: string[],
): ShotSink {
  return {
    async shot(name: string, options: { marker: string }) {
      shots.push({ name, marker: options.marker });
      calls.push(`shot:${name}:${options.marker}`);
      return {} as never;
    },
    entries: [],
  } as unknown as ShotSink;
}

async function run(cards: Card[]) {
  const calls: string[] = [];
  const shots: Array<{ name: string; marker: string }> = [];
  const error = await lessonExampleAudioScenario
    .run(
      {
        page: fakePage(cards, calls),
        context: {} as never,
        baseURL: "http://localhost:1470",
        locale: "ru-RU",
        viewport: "desktop",
      },
      fakeSink(shots, calls),
    )
    .then(() => null)
    .catch((cause: Error) => cause);
  return { calls, shots, error };
}

function assertVisibleWaits(calls: string[]): void {
  const waits = calls.filter((call) => call.startsWith("wait:"));
  assert.ok(waits.length > 0, "the walk never waited for a marker");
  assert.ok(
    waits.every((call) => call.includes(":visible:")),
    `a probe used a non-visible state: ${waits.join(", ")}`,
  );
}

test("the walk skips unavailable and text-mode cards, then keeps the listen view", async () => {
  const { calls, shots, error } = await run([
    { audio: true, question: "本を読みます" },
    { unavailable: true, question: "" },
    { audio: true, question: `${HINT}\n[Enter]` },
  ]);

  assert.equal(error, null);
  assert.deepEqual(shots, [
    { name: "example-audio-question", marker: "lesson-example-audio" },
  ]);
  assert.equal(
    calls.filter((call) => call === "click:lesson-example-next").length,
    2,
  );
  assert.ok(calls.includes("goto:/lesson"));
  assert.ok(!calls.some((call) => call.startsWith("reload:")));
  assertVisibleWaits(calls);
  assert.ok(calls.includes("wait:lesson-page:visible:90000"));
  assert.ok(calls.includes("wait:lesson-example-audio:visible:45000"));

  const frame = calls.indexOf(
    "shot:example-audio-question:lesson-example-audio",
  );
  assert.equal(
    calls[frame - 1],
    "settle:700",
    "the screen must settle before the proof frame",
  );
});

test("a speaker button without the listen hint is not proof of audio mode", async () => {
  const { calls, shots, error } = await run([
    { audio: true, question: "本を読みます" },
    { audio: true, question: "Прослушайте слово" },
    { audio: true, question: HINT },
  ]);

  assert.equal(error, null);
  assert.deepEqual(shots, [
    { name: "example-audio-question", marker: "lesson-example-audio" },
  ]);
  assertVisibleWaits(calls);
});

test("a card without the speaker button fails the attempt and rerolls", async () => {
  const { calls, shots, error } = await run([
    { audio: false, question: HINT },
    { audio: false, question: HINT },
  ]);

  assert.match(
    error?.message ?? "",
    /no example audio-mode card in the bounded walk/,
  );
  assert.deepEqual(shots, []);
  assert.equal(calls.filter((call) => call === "goto:/lesson").length, 2);
  assert.ok(
    calls.filter((call) => call === "reload:domcontentloaded").length >= 1,
    "the first failed attempt must be rerolled",
  );
  assert.ok(calls.includes("wait:lesson-example-audio:visible:45000"));
  assertVisibleWaits(calls);
});

test("no live advance control ends the walk without a click", async () => {
  const { calls, shots, error } = await run([
    { audio: true, question: "本を読みます", next: false },
    { audio: true, question: "本を読みます", next: false },
  ]);

  assert.match(
    error?.message ?? "",
    /no example audio-mode card in the bounded walk/,
  );
  assert.deepEqual(shots, []);
  assert.ok(!calls.some((call) => call.startsWith("click:")));
  assert.equal(calls.filter((call) => call === "goto:/lesson").length, 2);
  assertVisibleWaits(calls);
});

test("an unavailable card without a live advance control ends the walk", async () => {
  // The speaker button may still be mounted while the sentence chunk is
  // unavailable. The unavailable guard keeps the walk away from the audio
  // check: without it a card whose content never loaded would yield a
  // false proof frame. With no live advance control the walk ends the
  // attempt at once instead of spending the rest of the card budget on
  // that card.
  const { calls, shots, error } = await run([
    { unavailable: true, audio: true, question: HINT, next: false },
    { unavailable: true, audio: true, question: HINT, next: false },
  ]);

  assert.match(
    error?.message ?? "",
    /no example audio-mode card in the bounded walk/,
  );
  assert.deepEqual(shots, []);
  assert.ok(!calls.some((call) => call.startsWith("click:")));
  assert.equal(calls.filter((call) => call === "goto:/lesson").length, 2);
  assertVisibleWaits(calls);
});

test("a lost next click falls back to the understood control", async () => {
  const { calls, shots, error } = await run([
    {
      audio: true,
      question: "本を読みます",
      nextClickFails: "lesson-example-next",
    },
    { audio: true, question: HINT },
  ]);

  assert.equal(error, null);
  assert.deepEqual(shots, [
    { name: "example-audio-question", marker: "lesson-example-audio" },
  ]);
  assert.ok(calls.includes("wait:lesson-example-next:visible:2000"));
  assert.ok(!calls.includes("click:lesson-example-next"));
  assert.ok(calls.includes("click:lesson-example-understood"));
  assertVisibleWaits(calls);
});

test("an exhausted bounded walk fails loudly after its reroll budget", async () => {
  const { calls, shots, error } = await run(
    Array.from({ length: 4 }, () => ({
      audio: true,
      question: "本を読みます",
    })),
  );

  assert.match(
    error?.message ?? "",
    /no example audio-mode card in the bounded walk/,
  );
  assert.deepEqual(shots, []);
  assert.equal(
    calls.filter((call) => call.startsWith("click:")).length,
    8,
    "four cards in each of two attempts",
  );
  assert.equal(calls.filter((call) => call === "goto:/lesson").length, 2);
  // Two attempts mean one useful reroll plus a dead reload right before
  // the throw (the reloaded page is never walked). Pin the useful part:
  // a future cleanup of that dead reload must not repaint this test.
  assert.ok(
    calls.filter((call) => call === "reload:domcontentloaded").length >= 1,
  );
  assertVisibleWaits(calls);
});
