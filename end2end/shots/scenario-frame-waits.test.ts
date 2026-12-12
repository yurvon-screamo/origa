import assert from "node:assert/strict";
import { mock, test } from "node:test";

import type { Page } from "@playwright/test";

import type { ShotEntry } from "./manifest.ts";
import type { ShotContext, ShotSink } from "./types.ts";

/**
 * uwuwu#1736 fixed scenarios whose frames were taken before the screen
 * settled: consent under the fading splash, the sets import spinner,
 * and the accuracy chart below the fold. These pins observe the order
 * of waits and the sink call on a fake page. They do not model CSS:
 * the overlay fade at consent is a separate defect (bug report of the
 * testing round), pinned when the scenario learns to wait for it.
 */
const events: string[] = [];
const scrolls: number[] = [];
// Explicit strings: the float ladder 0.7 + n*0.1 skips 0.9 (0.8999…)
// and lands on 0.9999…, which hides early thresholds from the pin.
const OPACITY_LADDER = ["0.7", "0.8", "0.9", "0.95", "0.99", "1"];
let overlayOpacity = OPACITY_LADDER[0];
let settledAt: string | null = null;

// The chart scenario scrolls through `window` inside evaluate(); give
// the fake page a real sink for that call so a wrong target is visible.
(
  globalThis as unknown as {
    window: { scrollY: number; scrollTo(options: { top: number }): void };
  }
).window = {
  scrollY: 0,
  scrollTo: ({ top }) => scrolls.push(top),
};

// The consent scenario polls `getComputedStyle(overlay).opacity` until
// the fade-in ends. Model the DOM so the predicate is actually executed:
// a wrong selector or an early opacity threshold must fail the pin.
interface FakeOverlay {
  readonly kind: "consent-overlay";
}
const consentOverlay: FakeOverlay = { kind: "consent-overlay" };
(
  globalThis as unknown as {
    document: {
      querySelector(selector: string): FakeOverlay | null;
    };
    getComputedStyle(element: FakeOverlay): { opacity: string };
  }
).document = {
  querySelector: (selector) =>
    selector === ".loading-overlay.anima-page-fade" ? consentOverlay : null,
};
(
  globalThis as unknown as {
    getComputedStyle(element: FakeOverlay): { opacity: string };
  }
).getComputedStyle = () => ({ opacity: overlayOpacity });

interface FakeElement {
  readonly id: string;
  waitFor(options: { state: string; timeout: number }): Promise<void>;
  click(options?: { timeout: number }): Promise<void>;
  evaluate(callback: (element: unknown) => void): Promise<unknown>;
  getBoundingClientRect(): { top: number };
  locator(selector: string): FakeElement;
  first(): FakeElement;
}

function fakeElement(id: string): FakeElement {
  const element = {
    id,
    async waitFor({ state }: { state: string; timeout: number }) {
      events.push(`wait-${state}:${id}`);
    },
    async click() {
      events.push(`click:${id}`);
    },
    async evaluate(callback: (element: unknown) => void) {
      events.push(`evaluate:${id}`);
      await callback(element);
      return undefined;
    },
    getBoundingClientRect: () => ({
      top: id === "home-accuracy-chart-chart" ? 500 : 0,
    }),
    scrollIntoView: () => {
      events.push(`scroll-into-view:${id}`);
      scrolls.push(id === "home-accuracy-chart-chart" ? 500 : 0);
    },
    locator: (selector: string) => fakeElement(`${id}>${selector}`),
    first: () => fakeElement(`${id}[0]`),
  };
  return element;
}

function fakePage(): Page {
  const page = {
    goto: async (route: string) => {
      events.push(`goto:${route}`);
    },
    getByTestId: (id: string) => fakeElement(id),
    locator: (selector: string) => fakeElement(selector),
    mouse: {
      async move(x: number, y: number) {
        events.push(`mouse:${x}:${y}`);
      },
    },
    keyboard: {
      async press(key: string) {
        events.push(`key:${key}`);
      },
    },
    waitForFunction: async (predicate: () => boolean) => {
      // Start mid-fade; a predicate that accepts an unsettled overlay
      // resolves too early, one with a wrong selector never resolves.
      for (const opacity of OPACITY_LADDER) {
        overlayOpacity = opacity;
        if (predicate()) {
          settledAt = overlayOpacity;
          events.push("settled:consent-overlay");
          return true;
        }
      }
      throw new Error("consent overlay never settled");
    },
    waitForTimeout: async (ms: number) => {
      events.push(`timeout:${ms}`);
    },
    viewportSize: () => ({ width: 1280, height: 800 }),
    addStyleTag: async () => {
      events.push("style");
    },
  };
  return page as unknown as Page;
}

function fakeSink(): ShotSink {
  return {
    async shot(name: string) {
      events.push(`shot:${name}`);
      return { screen: name } as unknown as ShotEntry;
    },
    entries: [],
  };
}

function fakeContext(): ShotContext {
  return {
    page: fakePage(),
    context: {} as ShotContext["context"],
    baseURL: "http://localhost:1443",
    locale: "ru-RU",
    viewport: "desktop",
  };
}

mock.module("@playwright/test", {
  namedExports: {
    expect: (element: FakeElement) => ({
      async toBeVisible() {
        events.push(`visible:${element.id}`);
      },
      async toBeHidden() {
        events.push(`hidden:${element.id}`);
      },
      async toHaveCount(count: number) {
        events.push(`count-${count}:${element.id}`);
      },
    }),
  },
});

const { kanjiScenario } = await import("./scenarios/kanji.ts");
const { consentScenario } = await import("./scenarios/consent.ts");
const { setsScenario } = await import("./scenarios/sets.ts");
const { homeAccuracyChartScenario } = await import(
  "./scenarios/home-accuracy-chart.ts"
);
const { waitForKanjiDiagram } = await import("./scenarios/review-body.ts");

function before(first: string, second: string): void {
  const a = events.indexOf(first);
  const b = events.indexOf(second);
  assert.ok(a >= 0, `${first} was never called (events: ${events.join(", ")})`);
  assert.ok(
    b >= 0,
    `${second} was never called (events: ${events.join(", ")})`,
  );
  assert.ok(
    a < b,
    `${first} must precede ${second} (events: ${events.join(", ")})`,
  );
}

test("the kanji drawer is framed after the cursor leaves its button", async () => {
  events.length = 0;
  await kanjiScenario.run(fakeContext(), fakeSink());
  before("visible:kanji-add-drawer", "mouse:2:2");
  before("mouse:2:2", "shot:kanji-add-drawer");
});

test("consent frames only after the splash and the overlay fade settle", async () => {
  events.length = 0;
  settledAt = null;
  await consentScenario.run(fakeContext(), fakeSink());
  before(
    "visible:resource-consent-download-button",
    "wait-detached:#origa-boot-splash",
  );
  before("wait-detached:#origa-boot-splash", "settled:consent-overlay");
  before("settled:consent-overlay", "shot:consent-screen");
  assert.equal(
    settledAt,
    "1",
    "the frame must wait for full overlay opacity, not a mid-fade state",
  );
});

test("the sets import preview frames the found words, not the spinner", async () => {
  events.length = 0;
  await setsScenario.run(fakeContext(), fakeSink());
  before("visible:sets-import-drawer", "visible:sets-drawer-found");
  before("visible:sets-drawer-found", "shot:sets-import-found");
});

test("the accuracy chart frames the chart, not the accordion header", async () => {
  events.length = 0;
  scrolls.length = 0;
  await homeAccuracyChartScenario.run(fakeContext(), fakeSink());
  assert.ok(
    events.includes("evaluate:home-accuracy-chart-chart"),
    `the chart was never scrolled into view (events: ${events.join(", ")})`,
  );
  assert.ok(
    !events.includes("evaluate:home-stats"),
    "the frame is anchored to the accordion header again",
  );
  // The callback actually runs: a scroll anchored to the accordion
  // (top 0) lands far from the chart (top 500). The exact offset is
  // free to change; the target must remain near the chart.
  const top = scrolls[0];
  assert.ok(
    top !== undefined && top > 300 && top <= 500,
    `scroll target ${top} does not frame the chart (events: ${events.join(", ")})`,
  );
  before("evaluate:home-accuracy-chart-chart", "shot:accuracy-chart");
});

test("an empty kanji diagram container fails the frame wait loudly (#2250)", async () => {
  const emptyContainerPage = {
    waitForFunction: async () => {
      throw new Error("timeout");
    },
    evaluate: async () => "empty",
  } as unknown as Page;
  await assert.rejects(
    waitForKanjiDiagram(emptyContainerPage),
    /refusing to frame the empty slot/,
  );

  // No container on the card: the bounded wait passing silently is
  // the fast path most cards take — it must not stall or fail.
  const absentPage = {
    waitForFunction: async () => {
      throw new Error("timeout");
    },
    evaluate: async () => "absent",
  } as unknown as Page;
  await waitForKanjiDiagram(absentPage);

  // Unit fakes without evaluate stay best-effort, as before.
  const fakeUnitPage = {
    waitForFunction: async () => {
      throw new Error("timeout");
    },
  } as unknown as Page;
  await waitForKanjiDiagram(fakeUnitPage);
});
