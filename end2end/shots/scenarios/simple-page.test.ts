import assert from "node:assert/strict";
import { mock, test } from "node:test";

import type { Page } from "@playwright/test";

import type { ShotEntry } from "../manifest.ts";
import type { ShotSink } from "../types.ts";

/**
 * The toast wait is the boundary between a deterministic baseline and a
 * false diff. Playwright itself is the external dependency here: the
 * helper's decisions — give the toast a window to mount, then insist it
 * is gone before the screenshot — are the behaviour under test. The fake
 * locators carry their selector so a wrong target fails the assertion.
 */
const TOAST = '[data-testid^="toast-"]';
const SPLASH = "#origa-boot-splash";
const calls: string[] = [];
let toastMounted = true;
let toastStuck = false;
let markerSettled = true;
let splashGone = true;

mock.module("@playwright/test", {
  namedExports: {
    expect: (target: { selector: string }) => ({
      toHaveCount: async (
        expected: number,
        options: { timeout: number },
      ): Promise<void> => {
        calls.push(`count:${target.selector}:${expected}:${options.timeout}`);
        if (toastStuck) throw new Error("toast still visible");
      },
      toBeVisible: async (options: { timeout: number }): Promise<void> => {
        calls.push(`visible:${target.selector}:${options.timeout}`);
        if (!markerSettled) {
          throw new Error(`marker never settled: ${target.selector}`);
        }
      },
    }),
  },
});

const { captureSimplePage, waitForAppReady, waitForSyncToastToDisappear } =
  await import("./simple-page.ts");

function fakeSink(): ShotSink {
  return {
    shot: async (
      name: string,
      options: { marker: string; fullPage?: boolean },
    ) => {
      calls.push(`shot:${name}:${options.marker}`);
      return { file: `${name}.png` } as ShotEntry;
    },
    entries: [],
  } as unknown as ShotSink;
}

function fakePage(url = "/"): Page {
  return {
    url: () => url,
    goto: async (route: string) => {
      calls.push(`goto:${route}`);
    },
    locator: (selector: string) => {
      calls.push(`locator:${selector}`);
      const locator = {
        selector,
        first: () => locator,
        waitFor: async (options: {
          state: string;
          timeout: number;
        }): Promise<void> => {
          calls.push(`wait:${selector}:${options.state}:${options.timeout}`);
          if (
            selector === TOAST &&
            options.state === "visible" &&
            !toastMounted
          ) {
            throw new Error("no toast appeared within the mount window");
          }
          if (
            selector === SPLASH &&
            options.state === "detached" &&
            !splashGone
          ) {
            throw new Error("boot splash never detached");
          }
        },
      };
      return locator;
    },
    getByTestId: (id: string) => {
      const locator = {
        selector: `id:${id}`,
        first: () => locator,
      };
      return locator;
    },
  } as unknown as Page;
}

function reset(toast: boolean, stuck = false): void {
  calls.length = 0;
  toastMounted = toast;
  toastStuck = stuck;
  markerSettled = true;
  splashGone = true;
}

test("the wait gives the toast a mount window before asserting it vanished", async () => {
  reset(true);

  await waitForSyncToastToDisappear(fakePage());

  const mount = calls.findIndex((call) =>
    call.startsWith(`wait:${TOAST}:visible`),
  );
  const vanish = calls.findIndex((call) => call.startsWith(`count:${TOAST}:0`));
  assert.ok(mount >= 0, "the toast was not given a mount window");
  assert.ok(vanish >= 0, "the toast disappearance was not asserted");
  assert.ok(mount < vanish, "the mount wait must precede the vanish check");
});

test("a page with no toast still passes the wait", async () => {
  reset(false);

  await waitForSyncToastToDisappear(fakePage());

  assert.ok(
    calls.some((call) => call.startsWith(`count:${TOAST}:0`)),
    "the disappearance must still be asserted without a toast",
  );
});

test("a toast that never leaves fails the wait", async () => {
  reset(true, true);

  await assert.rejects(
    waitForSyncToastToDisappear(fakePage()),
    /toast still visible/,
  );
});

test("waitForAppReady waits for the boot splash to detach", async () => {
  reset(false);

  await waitForAppReady(fakePage());

  assert.ok(
    calls.includes(`wait:${SPLASH}:detached:15000`),
    `the splash detach wait is missing: ${calls.join(", ")}`,
  );
});

test("captureSimplePage shoots after the marker, the splash and the hook", async () => {
  reset(false);

  let hookRan = false;
  await captureSimplePage(fakePage(), fakeSink(), {
    route: "/counters",
    marker: "counters-page",
    screen: "counters-list",
    beforeShot: async () => {
      hookRan = true;
    },
  });

  const nav = calls.indexOf("goto:/counters");
  const marker = calls.indexOf("visible:id:counters-page:60000");
  const splash = calls.indexOf(`wait:${SPLASH}:detached:15000`);
  const shot = calls.indexOf("shot:counters-list:counters-page");
  assert.ok(marker > nav, "the marker must settle after the navigation");
  assert.ok(splash > marker, "the splash must detach after the marker settles");
  assert.ok(hookRan, "the beforeShot hook must run");
  assert.ok(shot > splash, "the frame must follow the splash wait");
  assert.equal(
    calls.filter((call) => call.startsWith("shot:")).length,
    1,
    "a simple page is exactly one frame",
  );
});

test("captureSimplePage runs the hook before the frame, not after", async () => {
  reset(false);

  const order: string[] = [];
  const sink = fakeSink();
  const original = sink.shot.bind(sink);
  sink.shot = async (
    name: string,
    options: { marker: string; fullPage?: boolean },
  ) => {
    order.push("shot");
    return original(name, options);
  };

  await captureSimplePage(fakePage(), sink, {
    route: "/",
    marker: "home-page",
    screen: "home",
    beforeShot: async () => {
      order.push("hook");
    },
  });

  assert.deepEqual(order, ["hook", "shot"]);
});

test("a capture without a beforeShot still shoots", async () => {
  reset(false);

  await captureSimplePage(fakePage(), fakeSink(), {
    route: "/grammar",
    marker: "grammar-page",
    screen: "grammar",
  });

  assert.ok(
    calls.includes("shot:grammar:grammar-page"),
    `the frame is missing: ${calls.join(", ")}`,
  );
});

test("an unsettled marker fails the capture before any frame", async () => {
  reset(false);
  markerSettled = false;

  await assert.rejects(
    captureSimplePage(fakePage(), fakeSink(), {
      route: "/words",
      marker: "words-page",
      screen: "words",
    }),
    /marker never settled/,
  );
  assert.equal(
    calls.filter((call) => call.startsWith("shot:")).length,
    0,
    "no frame may be written on an unsettled marker",
  );
});
