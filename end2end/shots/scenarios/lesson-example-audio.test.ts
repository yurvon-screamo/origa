import assert from "node:assert/strict";
import { test } from "node:test";

import type { Page } from "@playwright/test";

import type { ShotEntry } from "../manifest.ts";
import { requiredPin } from "../pin.ts";
import type { ShotContext, ShotSink } from "../types.ts";
import {
  lessonExampleAudioScenario,
  questionReadsAsText,
} from "./lesson-example-audio.ts";
import { QUESTION_MARKERS } from "./review-body.ts";

/**
 * The example-audio view is reached by the pinned walk, not by a reroll
 * budget. These fakes pin the structural discriminator (text mode reads
 * through `span.furigana-text`, audio mode does not), the goal the visit
 * returns, and the drift of a hand that never deals the audio mode.
 */
interface Card {
  /** The sentence chunk did not load: the card holds only a next control. */
  unavailable?: boolean;
  /** The question side reads as text instead of playing the sentence. */
  text?: boolean;
}

class FakeExamples {
  private cards: Card[];
  private index = 0;
  private revealed = false;
  /** Every URL the scenario opened. */
  urls: string[] = [];
  /** Every control pressed, in order. */
  clicked: string[] = [];

  constructor(cards: Card[]) {
    this.cards = cards;
  }

  private card(): Card {
    return this.cards[Math.min(this.index, this.cards.length - 1)] ?? {};
  }

  goto(url: string): Promise<unknown> {
    this.urls.push(url);
    this.index = 0;
    this.revealed = false;
    return Promise.resolve();
  }

  reload(): Promise<unknown> {
    throw new Error("the pinned walk never reloads the lesson");
  }

  advance(): void {
    this.index += 1;
    this.revealed = false;
  }

  waitForTimeout(_ms: number): Promise<void> {
    return Promise.resolve();
  }

  locator(selector: string) {
    const marker = QUESTION_MARKERS.find(([name]) => name === "example")?.[1];
    const visible =
      !this.card().unavailable && selector === marker && !this.revealed;
    return {
      first: () => ({ isVisible: async () => visible }),
      waitFor: async () => undefined,
    };
  }

  getByTestId(id: string) {
    const card = this.card();
    const question = !card.unavailable && !this.revealed;
    const visible = (() => {
      switch (id) {
        case "lesson-page":
        case "lesson-example-recall-card":
          return true;
        case "lesson-example-audio":
          return !card.unavailable;
        case "lesson-example-unavailable":
          return Boolean(card.unavailable);
        case "lesson-example-ja":
          return !card.unavailable;
        case "lesson-example-reveal":
          return question;
        case "lesson-example-understood":
          return !card.unavailable && this.revealed;
        case "lesson-example-next":
          return Boolean(card.unavailable);
        default:
          return false;
      }
    })();
    const clickable = () => {
      if (!visible) throw new Error(`${id} is not clickable`);
      this.clicked.push(id);
      if (id === "lesson-example-reveal") this.revealed = true;
      if (id === "lesson-example-understood" || id === "lesson-example-next") {
        this.advance();
      }
    };
    return {
      waitFor: async () => {
        if (!visible) throw new Error(`${id} is not visible`);
        return undefined;
      },
      isVisible: async () => visible,
      click: async () => clickable(),
      // `span.furigana-text` lives inside the question container.
      locator: (selector: string) => ({
        first: () => ({
          isVisible: async () =>
            !card.unavailable &&
            !this.revealed &&
            selector === "span.furigana-text" &&
            Boolean(card.text),
        }),
      }),
    };
  }
}

function fakeSink(): ShotSink & { names: string[] } {
  const names: string[] = [];
  return {
    names,
    entries: [],
    shot: async (name: string) => {
      names.push(name);
      return { screen: name, file: "fake.png" } as unknown as ShotEntry;
    },
  } as unknown as ShotSink & { names: string[] };
}

const context = (page: FakeExamples) =>
  ({
    page: page as unknown as Page,
    context: {} as never,
    baseURL: "http://localhost:2749",
    locale: "ru-RU",
    viewport: "desktop",
  }) as unknown as ShotContext;

test("the text question reads through span.furigana-text, the audio mode does not", async () => {
  assert.equal(
    await questionReadsAsText(
      new FakeExamples([{ text: true }]) as unknown as Page,
    ),
    true,
  );
  assert.equal(
    await questionReadsAsText(
      new FakeExamples([{ text: false }]) as unknown as Page,
    ),
    false,
  );
});

test("an unavailable first card is passed as a step, the audio card is framed", async () => {
  const page = new FakeExamples([{ unavailable: true }, { text: false }]);
  const sink = fakeSink();

  await lessonExampleAudioScenario.run(context(page), sink);

  assert.deepEqual(sink.names, ["example-audio-question"]);
  assert.deepEqual(page.urls, [
    `/lesson?seed=${requiredPin("lesson-example-audio").seed}`,
  ]);
  assert.deepEqual(page.clicked, ["lesson-example-next"]);
});

test("a hand of text-mode cards never captures the audio goal — a drift, no reload", async () => {
  const page = new FakeExamples([
    { text: true },
    { text: true },
    { text: true },
  ]);
  const sink = fakeSink();
  const pin = requiredPin("lesson-example-audio");

  await assert.rejects(
    lessonExampleAudioScenario.run(context(page), sink),
    /pinned lesson drifted: scenario goals \[example-audio-question\] not captured within 3 cards/,
  );

  assert.deepEqual(sink.names, []);
  assert.deepEqual(page.urls, [`/lesson?seed=${pin.seed}`]);
});
