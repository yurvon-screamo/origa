import assert from "node:assert/strict";
import { test } from "node:test";

import type { Page } from "@playwright/test";
import type { ShotSink } from "../types.ts";

/**
 * The example-audio view is reached by a bounded walk, not by a direct
 * route. These fakes pin the discriminator: the speaker button alone is
 * not enough, the locale-pinned listen hint must be on screen before a
 * proof frame is written.
 */
interface Card {
  unavailable?: boolean;
  audio?: boolean;
  question: string;
}

const HINT = "Прослушайте предложение";
const NEXT_CONTROLS = ["lesson-example-next", "lesson-example-understood"];

function fakePage(cards: Card[], calls: string[]) {
  let index = 0;
  const advance = () => {
    calls.push("next");
    index += 1;
  };
  const locator = (visible: boolean, onAdvance?: () => void) => ({
    async waitFor(options: { state: string; timeout: number }) {
      assert.equal(options.state, "visible");
      calls.push(`wait:${options.timeout}`);
      if (!visible) throw new Error("not visible");
      return undefined;
    },
    async click() {
      onAdvance?.();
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
      if (id === "lesson-page") return locator(true);
      if (id === "lesson-example-unavailable") {
        return locator(Boolean(cards[index]?.unavailable));
      }
      if (id === "lesson-example-audio") {
        return locator(Boolean(cards[index]?.audio));
      }
      if (id === "lesson-example-ja") return locator(true);
      if (NEXT_CONTROLS.includes(id)) return locator(true, advance);
      throw new Error(`unexpected test id ${id}`);
    },
  } as unknown as Page;
  return page;
}

function fakeSink(shots: Array<{ name: string; marker: string }>): ShotSink {
  return {
    async shot(name: string, options: { marker: string }) {
      shots.push({ name, marker: options.marker });
      return {} as never;
    },
    entries: [],
  } as unknown as ShotSink;
}

const { lessonExampleAudioScenario } = await import(
  "./lesson-example-audio.ts"
);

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
      fakeSink(shots),
    )
    .then(() => null)
    .catch((cause: Error) => cause);
  return { calls, shots, error };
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
  assert.equal(calls.filter((call) => call === "next").length, 2);
  assert.ok(calls.includes("goto:/lesson"));
  assert.ok(!calls.some((call) => call.startsWith("reload:")));
});

test("a speaker button without the listen hint is not proof of audio mode", async () => {
  const { shots, error } = await run([
    { audio: true, question: "本を読みます" },
    { audio: true, question: "Прослушайте слово" },
    { audio: true, question: HINT },
  ]);

  assert.equal(error, null);
  assert.deepEqual(shots, [
    { name: "example-audio-question", marker: "lesson-example-audio" },
  ]);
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
  assert.equal(calls.filter((call) => call === "next").length, 8);
  // The last attempt also reloads before the loop ends — two rerolls,
  // not one: pin the actual budget of the scenario.
  assert.equal(
    calls.filter((call) => call === "reload:domcontentloaded").length,
    2,
  );
  assert.equal(calls.filter((call) => call === "goto:/lesson").length, 2);
});
