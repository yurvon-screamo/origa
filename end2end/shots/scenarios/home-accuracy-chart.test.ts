import assert from "node:assert/strict";
import { mock, test } from "node:test";

import type { Page } from "@playwright/test";

import type { ShotEntry } from "../manifest.ts";
import type { ShotSink } from "../types.ts";

// The chart marker is a Playwright assertion and the toast wait owns a
// locator chain. Neither is under test here: this pins the one thing that
// made the frame a lie — injecting CSS to remove part of the user's screen.
mock.module("@playwright/test", {
  namedExports: {
    expect: () => ({ toBeVisible: async () => undefined }),
  },
});
mock.module("./simple-page.ts", {
  namedExports: { waitForSyncToastToDisappear: async () => undefined },
});

const { homeAccuracyChartScenario } = await import("./home-accuracy-chart.ts");

class FakePage {
  styleInjections = 0;
  markers = new Set<string>();

  getByTestId(testid: string) {
    return {
      click: async () => undefined,
      evaluate: async () => undefined,
      isVisible: async () => this.markers.has(testid),
    };
  }

  async addStyleTag(): Promise<void> {
    this.styleInjections += 1;
  }

  viewportSize(): { width: number; height: number } {
    return { width: 390, height: 844 };
  }

  async waitForTimeout(): Promise<void> {}
}

test("the mobile chart frame keeps the tab bar the user sees", async () => {
  const page = new FakePage();
  const shots: string[] = [];
  const sink: ShotSink = {
    entries: [],
    shot: async (name: string) => {
      shots.push(name);
      return { screen: name } as ShotEntry;
    },
  };

  await homeAccuracyChartScenario.run(
    { page: page as unknown as Page } as never,
    sink,
  );

  assert.equal(page.styleInjections, 0);
  assert.deepEqual(shots, ["accuracy-chart"]);
});
