import assert from "node:assert/strict";
import { test } from "node:test";

import type { Page, Route } from "@playwright/test";

import {
  collectUmamiEvents,
  UmamiWaitTimeoutError,
  type UmamiEventCollector,
} from "./analytics.ts";

/**
 * Pins for the event-driven waiter of task #2594 S0: the route handler
 * settles the wait (no polling), an already-arrived event resolves
 * immediately, and a forensic window stamps a late arrival while the
 * outcome stays a failure. The fake Page records the installed handlers
 * so the test drives the exact callbacks production code registered.
 */
interface FakePage {
  page: Page;
  deliver: (name: string) => Promise<void>;
  initScripts: unknown[];
}

function fakePage(): FakePage {
  let routeHandler: ((route: Route) => Promise<void>) | undefined;
  const initScripts: unknown[] = [];
  const page = {
    route: async (
      _pattern: string,
      handler: (route: Route) => Promise<void>,
    ) => {
      routeHandler = handler;
    },
    addInitScript: async (fn: unknown) => {
      initScripts.push(fn);
    },
    on: async () => {},
  } as unknown as Page;
  const deliver = async (name: string): Promise<void> => {
    assert.ok(routeHandler, "route handler must be installed");
    const route = {
      request: () => ({
        method: () => "POST",
        postData: () => JSON.stringify({ payload: { name, data: {} } }),
      }),
      continue: async () => {},
    } as unknown as Route;
    await routeHandler(route);
  };
  return { page, deliver, initScripts };
}

const delay = (ms: number): Promise<void> =>
  new Promise((resolve) => setTimeout(resolve, ms));

test("waitForEvent resolves from the route handler when the beacon lands", async () => {
  const { page, deliver, initScripts } = fakePage();
  const collector: UmamiEventCollector = await collectUmamiEvents(page);
  assert.equal(initScripts.length, 1, "sampler init script installed");
  const wait = collector.waitForEvent("onboarding_complete", {
    timeoutMs: 5_000,
  });
  await deliver("onboarding_intro_start");
  await deliver("onboarding_complete");
  const event = await wait;
  assert.equal(event.name, "onboarding_complete");
  assert.equal(typeof event.arrivedAt, "number");
});

test("waitForEvent resolves immediately when the event already arrived", async () => {
  const { page, deliver } = fakePage();
  const collector = await collectUmamiEvents(page);
  await deliver("onboarding_complete");
  const event = await collector.waitForEvent("onboarding_complete", {
    timeoutMs: 5_000,
  });
  assert.equal(event.name, "onboarding_complete");
});

test("forensic window rejects with a late-arrival stamp and collected names", async () => {
  const { page, deliver } = fakePage();
  const collector = await collectUmamiEvents(page);
  await deliver("onboarding_intro_start");
  const wait = collector.waitForEvent("onboarding_complete", {
    timeoutMs: 30,
    forensicMs: 2_000,
  });
  await delay(60);
  await deliver("onboarding_complete");
  await assert.rejects(wait, (error: unknown) => {
    assert.ok(error instanceof UmamiWaitTimeoutError);
    assert.ok(
      (error.snapshot.lateArrivalMs ?? 0) > 30,
      `late stamp past the main budget, got ${error.snapshot.lateArrivalMs}`,
    );
    assert.deepEqual(error.snapshot.collected, [
      "onboarding_intro_start",
      "onboarding_complete",
    ]);
    return true;
  });
});

test("forensic expiry rejects with lateArrivalMs null and settle is final", async () => {
  const { page, deliver } = fakePage();
  const collector = await collectUmamiEvents(page);
  const wait = collector.waitForEvent("onboarding_complete", {
    timeoutMs: 20,
    forensicMs: 40,
  });
  await assert.rejects(wait, (error: unknown) => {
    assert.ok(error instanceof UmamiWaitTimeoutError);
    assert.equal(error.snapshot.lateArrivalMs, null);
    assert.deepEqual(error.snapshot.collected, []);
    return true;
  });
  // A beacon after the reject must not resurrect the settled wait.
  await deliver("onboarding_complete");
  await delay(10);
  assert.equal(collector.events.length, 1);
});
