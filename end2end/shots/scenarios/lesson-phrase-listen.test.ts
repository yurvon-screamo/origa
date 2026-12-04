import assert from "node:assert/strict";
import { test } from "node:test";

import type { Page } from "@playwright/test";

import type { ShotEntry } from "../manifest.ts";
import type { ShotSink } from "../types.ts";

import {
  captureListenHand,
  settledKind,
  settlePlayer,
} from "./lesson-phrase-listen.ts";

/**
 * A page that knows three things: whether the player spinner exists,
 * which card markers are on screen, and whether the audio elements were
 * reset. Every wait resolves at once — the timeouts under test are the
 * rejections.
 */
class FakePlayerPage {
  spinner = false;
  markers = new Set<string>();
  audioResets = 0;
  waits = 0;

  locator(selector: string) {
    return fakeLocator(this, selector);
  }

  /** Counts the resets; the page script itself needs a real DOM. */
  async evaluate(): Promise<void> {
    this.audioResets += 1;
  }

  async waitForTimeout(): Promise<void> {}

  async goto(): Promise<void> {}

  getByTestId(testid: string) {
    return {
      waitFor: async () => undefined,
      isVisible: async () => testid === "lesson-page",
      click: async () => undefined,
    };
  }
}

/** A locator of the fake page: exists while its selector is on screen. */
function fakeLocator(page: FakePlayerPage, selector: string) {
  const exists = (): boolean =>
    selector.includes("animate-spin")
      ? page.spinner
      : [...page.markers].some((testid) => selector.includes(testid));
  return {
    first() {
      return this;
    },
    async isVisible(): Promise<boolean> {
      return exists();
    },
    async waitFor(options: { state: string }): Promise<void> {
      page.waits += 1;
      if (options.state === "detached" && !exists()) return;
      throw new Error("Timeout");
    },
  };
}

function slowPage(page: FakePlayerPage): Page {
  return page as unknown as Page;
}

test("a player already showing its face is left alone", async () => {
  const page = new FakePlayerPage();

  await settlePlayer(slowPage(page));

  assert.equal(page.audioResets, 0);
});

test("a player stuck on the spinner is settled through its source", async () => {
  const page = new FakePlayerPage();
  page.spinner = true;
  // The failed source does its job: the second wait finds no spinner.
  page.evaluate = async () => {
    page.audioResets += 1;
    page.spinner = false;
  };

  await settlePlayer(slowPage(page));

  assert.equal(page.audioResets, 1);
});

test("a player that never leaves the spinner fails the frame loudly", async () => {
  const page = new FakePlayerPage();
  page.spinner = true;

  await assert.rejects(
    settlePlayer(slowPage(page)),
    (error: unknown) =>
      error instanceof Error &&
      error.message === "the listen player never left its loading face",
  );
});

test("a card that names itself is reported on the first probe", async () => {
  const page = new FakePlayerPage();
  page.markers.add("yesno-yes-btn");

  assert.equal(await settledKind(slowPage(page)), "yesno");
  assert.equal(page.waits, 0);
});

test("a card that never mounts reads unknown after its probes", async () => {
  const page = new FakePlayerPage();

  assert.equal(await settledKind(slowPage(page)), "unknown");
});

/** A fake sink that records what the walk proved. */
function fakeSink(): { names: string[]; sink: ShotSink } {
  const names: string[] = [];
  return {
    names,
    sink: {
      entries: [],
      shot: async (name: string) => {
        names.push(name);
        return { file: "fake.png", screen: name } as unknown as ShotEntry;
      },
    },
  };
}

test("the walk captures the listen frame when the player settles", async () => {
  const page = new FakePlayerPage();
  page.markers.add("phrase-audio-player");
  page.markers.add("quiz-option-");
  const { names, sink } = fakeSink();

  await captureListenHand(slowPage(page), sink);

  assert.deepEqual(names, ["phrase-listen-question"]);
});

test("the walk fails before the frame when the player stays on its spinner", async () => {
  const page = new FakePlayerPage();
  page.markers.add("phrase-audio-player");
  page.markers.add("quiz-option-");
  page.spinner = true;
  const { names, sink } = fakeSink();

  await assert.rejects(
    captureListenHand(slowPage(page), sink),
    /the listen player never left its loading face/,
  );
  assert.deepEqual(names, []);
});

test("a hand that never deals the listen view fails as a drift", async () => {
  // Every card is a known kind that the walk advances past; the player
  // never shows up — the window must close with the drift error, not a
  // silent short walk.
  const page = new FakePlayerPage();
  page.markers.add("yesno-yes-btn");
  const { names, sink } = fakeSink();

  await assert.rejects(
    captureListenHand(slowPage(page), sink),
    /pinned lesson drifted: expected phrase-listen within 30 cards/,
  );
  assert.deepEqual(names, []);
});
