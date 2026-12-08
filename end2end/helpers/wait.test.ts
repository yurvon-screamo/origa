import assert from "node:assert/strict";
import { test } from "node:test";

import type { Locator, Page } from "@playwright/test";

import {
  waitForColdBoot,
  waitForFontsReady,
  waitForVisible,
  waitUntilStable,
} from "./wait.ts";

/**
 * The waits must end on an observed state, not on a clock. The fakes record
 * every interaction, including `waitForTimeout`: a sleep that sneaks back
 * into a helper lands in `calls` and breaks the assertion.
 */
interface FakeOptions {
  /** First N locator attempts fail (the login screen of a cold boot). */
  failingAttempts?: number;
  /** Whether localStorage holds the session the reload decision reads. */
  session?: boolean;
  /** Font readiness the browser reports; stays pending until released. */
  fontsReady?: Promise<void>;
}

function fake(options: FakeOptions = {}) {
  const calls: string[] = [];
  let attempts = 0;
  const failingAttempts = options.failingAttempts ?? 0;
  const session = options.session ?? true;
  let releaseFonts: (() => void) | undefined;
  const fontsReady =
    options.fontsReady ??
    new Promise<void>((resolve) => {
      releaseFonts = resolve;
    });

  const locator = {
    waitFor: async (state: { state: string; timeout: number }) => {
      assert.equal(state.state, "visible");
      calls.push(`visible:${state.timeout}`);
      attempts += 1;
      if (attempts <= failingAttempts) {
        throw new Error("login screen: session migration in flight");
      }
    },
  } as unknown as Locator;

  const page = {
    evaluate: async (fn: () => unknown) => {
      const source = fn.toString();
      if (source.includes("localStorage")) {
        calls.push("session");
        return session;
      }
      if (source.includes("fonts")) {
        calls.push("fonts-ready");
        await fontsReady;
        return undefined;
      }
      throw new Error(`unexpected evaluate: ${source}`);
    },
    reload: async (options: { waitUntil: string; timeout: number }) => {
      calls.push(`reload:${options.waitUntil}:${options.timeout}`);
    },
    waitForTimeout: async (ms: number) => {
      calls.push(`timeout:${ms}`);
    },
  } as unknown as Page;

  return { calls, locator, page, releaseFonts: () => releaseFonts?.() };
}

test("waitForVisible returns on the marker and names it when the ceiling is hit", async () => {
  const healthy = fake();
  await waitForVisible(healthy.locator, { label: "screen", timeoutMs: 1000 });
  assert.deepEqual(healthy.calls, ["visible:1000"]);

  const hung = fake({ failingAttempts: 1 });
  await assert.rejects(
    waitForVisible(hung.locator, { label: "screen", timeoutMs: 1000 }),
    /waitForVisible\(screen\): marker did not become visible \(budget 1000 ms\)/,
  );
});

test("a healthy cold boot never sleeps, probes the session or reloads", async () => {
  const { calls, locator, page } = fake();
  await waitForColdBoot(page, locator, { label: "screen" });
  assert.deepEqual(calls, ["visible:60000"]);
});

test("the cold-boot race reloads once after observing a stored session", async () => {
  const { calls, locator, page } = fake({ failingAttempts: 1 });
  await waitForColdBoot(page, locator, { label: "screen" });
  assert.deepEqual(calls, [
    "visible:60000",
    "session",
    "reload:domcontentloaded:30000",
    "visible:90000",
  ]);
  assert.ok(
    !calls.some((call) => call.startsWith("timeout:")),
    "there must be no blind sleep between the marker wait and the reload",
  );
});

test("a hidden marker without a session is not disguised as a cold boot", async () => {
  const { calls, locator, page } = fake({
    failingAttempts: 1,
    session: false,
  });
  await assert.rejects(
    waitForColdBoot(page, locator, { label: "screen" }),
    /waitForColdBoot\(screen\): no stored session .* refusing a blind reload/,
  );
  assert.deepEqual(calls, ["visible:60000", "session"]);
});

test("a screen that never mounts after reload fails with the second ceiling", async () => {
  const { calls, locator, page } = fake({ failingAttempts: 2 });
  await assert.rejects(
    waitForColdBoot(page, locator, { label: "screen" }),
    /waitForVisible\(screen\): marker did not become visible \(budget 90000 ms\)/,
  );
  assert.deepEqual(calls, [
    "visible:60000",
    "session",
    "reload:domcontentloaded:30000",
    "visible:90000",
  ]);
});

test("fonts settle only when document.fonts.ready resolves", async () => {
  const { calls, page, releaseFonts } = fake();
  let settled = false;
  const waiting = waitForFontsReady(page).then(() => {
    settled = true;
  });

  await Promise.resolve();
  assert.deepEqual(calls, ["fonts-ready"]);
  assert.equal(
    settled,
    false,
    "the helper must not pass before fonts are ready",
  );

  releaseFonts();
  await waiting;
  assert.equal(settled, true);
  assert.ok(
    !calls.some((call) => call.startsWith("timeout:")),
    "font readiness must not be guessed with a sleep",
  );
});

test("a font request that never answers fails by the named ceiling", async () => {
  let releaseFonts: (() => void) | undefined;
  const never = new Promise<void>((resolve) => {
    releaseFonts = resolve;
  });
  const { page } = fake({ fontsReady: never });

  await assert.rejects(
    waitForFontsReady(page, { timeoutMs: 10 }),
    /waitForFontsReady: document\.fonts\.ready did not settle within 10 ms/,
  );
  releaseFonts?.();
});

test("a steady counter returns after the quiet window, not at the ceiling", async () => {
  const started = Date.now();
  await waitUntilStable(() => 3, {
    label: "settled counter",
    quietMs: 60,
    timeoutMs: 1000,
    pollMs: 20,
  });
  assert.ok(
    Date.now() - started < 500,
    "the quiet window must end the wait early",
  );
});

test("a counter that stops changing mid-stream settles on quiet", async () => {
  const values = [1, 2, 2, 2, 2, 2, 2];
  let index = 0;
  await waitUntilStable(() => values[Math.min(index++, values.length - 1)], {
    label: "stopped stream",
    quietMs: 40,
    timeoutMs: 1000,
    pollMs: 20,
  });
  assert.ok(index >= 3, "the changed samples must have been observed");
});

test("a counter that never settles fails at the ceiling and names the last value", async () => {
  let value = 0;
  await assert.rejects(
    waitUntilStable(() => ++value, {
      label: "runaway counter",
      quietMs: 50,
      timeoutMs: 120,
      pollMs: 20,
    }),
    /waitUntilStable\(runaway counter\): .*last value \d+/,
  );
});

test("a read that never answers fails by the ceiling, not by an endless hang", async () => {
  let reads = 0;
  const never = new Promise<number>(() => undefined);
  await assert.rejects(
    waitUntilStable(
      () => {
        reads += 1;
        return reads === 1 ? 7 : never;
      },
      { label: "hung counter", quietMs: 50, timeoutMs: 120, pollMs: 20 },
    ),
    /waitUntilStable\(hung counter\): .*last value 7/,
  );
  assert.equal(reads, 2, "the hang guard must fire on the second read");
});

test("a read that never answers on the first sample names the missing value", async () => {
  await assert.rejects(
    waitUntilStable(() => new Promise<number>(() => undefined), {
      label: "hung first read",
      quietMs: 50,
      timeoutMs: 100,
    }),
    /waitUntilStable\(hung first read\): .*last value no sample read/,
  );
});
