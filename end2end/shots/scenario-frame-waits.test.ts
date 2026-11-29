import assert from "node:assert/strict";
import { mock, test } from "node:test";

import type { Page } from "@playwright/test";

import type { ShotEntry } from "./manifest.ts";
import type { ShotContext, ShotSink } from "./types.ts";

/**
 * uwuwu#1736 fixed three scenarios whose frames were taken before the
 * screen settled: consent under the fading splash, the sets import
 * spinner, and the accuracy chart below the fold. A frame-first rewrite
 * of any of them used to pass the old tests; these pins observe the
 * order of waits and the sink call on a fake page.
 */
const events: string[] = [];

interface FakeElement {
  readonly id: string;
  waitFor(options: { state: string; timeout: number }): Promise<void>;
  click(options?: { timeout: number }): Promise<void>;
  evaluate(callback: (element: unknown) => void): Promise<unknown>;
  locator(selector: string): FakeElement;
  first(): FakeElement;
}

function fakeElement(id: string): FakeElement {
  return {
    id,
    async waitFor({ state }) {
      events.push(`wait-${state}:${id}`);
    },
    async click() {
      events.push(`click:${id}`);
    },
    async evaluate() {
      events.push(`evaluate:${id}`);
      return undefined;
    },
    locator: (selector) => fakeElement(`${id}>${selector}`),
    first: () => fakeElement(`${id}[0]`),
  };
}

function fakePage(): Page {
  const page = {
    goto: async (route: string) => {
      events.push(`goto:${route}`);
    },
    getByTestId: (id: string) => fakeElement(id),
    locator: (selector: string) => fakeElement(selector),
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

const { consentScenario } = await import("./scenarios/consent.ts");
const { setsScenario } = await import("./scenarios/sets.ts");
const { homeAccuracyChartScenario } = await import(
  "./scenarios/home-accuracy-chart.ts"
);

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

test("consent frames only after the boot splash detaches", async () => {
  events.length = 0;
  await consentScenario.run(fakeContext(), fakeSink());
  before(
    "visible:resource-consent-download-button",
    "wait-detached:#origa-boot-splash",
  );
  before("wait-detached:#origa-boot-splash", "shot:consent-screen");
});

test("the sets import preview frames the found words, not the spinner", async () => {
  events.length = 0;
  await setsScenario.run(fakeContext(), fakeSink());
  before("visible:sets-import-drawer", "visible:sets-drawer-found");
  before("visible:sets-drawer-found", "shot:sets-import-found");
  before("timeout:300", "shot:sets-import-found");
});

test("the accuracy chart frames the chart, not the accordion header", async () => {
  events.length = 0;
  await homeAccuracyChartScenario.run(fakeContext(), fakeSink());
  assert.ok(
    events.includes("evaluate:home-accuracy-chart-chart"),
    `the chart was never scrolled into view (events: ${events.join(", ")})`,
  );
  assert.ok(
    !events.includes("evaluate:home-stats"),
    "the frame is anchored to the accordion header again",
  );
  before("evaluate:home-accuracy-chart-chart", "shot:accuracy-chart");
});
