import assert from "node:assert/strict";
import { mock, test } from "node:test";

import type { Page } from "@playwright/test";

/**
 * The words-family routes boot the WASM app from scratch; while the
 * session migration is in flight a protected route shows the login
 * screen even for an authenticated user (the cold-boot flake). The
 * helper's contract: one patient first wait, then exactly one
 * reload-and-wait-again — not a blind retry loop. The fake `expect`
 * fails a controlled number of attempts and records every attempt with
 * its timeout, so the 60s / 25s / 90s rhythm is pinned, not guessed.
 */
const calls: string[] = [];
let failingAttempts = 0;
let attempts = 0;

function reset(failures = 0): void {
  calls.length = 0;
  failingAttempts = failures;
  attempts = 0;
}

mock.module("@playwright/test", {
  namedExports: {
    expect: (target: { label: string }) => ({
      toBeVisible: async (options: { timeout: number }): Promise<void> => {
        attempts += 1;
        calls.push(`visible:${target.label}:${options.timeout}`);
        if (attempts <= failingAttempts) {
          throw new Error("login screen: session migration in flight");
        }
      },
    }),
  },
});

const { gotoWordsRoute, gotoWordsWithCard } = await import("./words-route.ts");

function fakePage(url: string): Page {
  return {
    url: () => url,
    goto: async (route: string) => {
      calls.push(`goto:${route}`);
    },
    reload: async () => {
      calls.push("reload");
    },
    waitForTimeout: async (ms: number) => {
      calls.push(`timeout:${ms}`);
    },
    getByTestId: (id: string) => {
      const locator = { label: `id:${id}` };
      return { ...locator, first: () => locator };
    },
  } as unknown as Page;
}

test("a healthy page passes the first wait without a reload", async () => {
  reset();

  await gotoWordsRoute(fakePage("/words"), "/words");

  assert.deepEqual(calls, ["goto:/words", "visible:id:words-header:60000"]);
});

test("the cold-boot flake waits out exactly one reload and waits again", async () => {
  reset(1);

  await gotoWordsRoute(fakePage("/words"), "/words");

  const first = calls.indexOf("visible:id:words-header:60000");
  const settle = calls.indexOf("timeout:25000");
  const reload = calls.indexOf("reload");
  const second = calls.indexOf("visible:id:words-header:90000");
  assert.ok(first >= 0, "the first (patient) wait is missing");
  assert.ok(settle > first, "the flake wait must follow the failed attempt");
  assert.ok(reload > settle, "the reload must follow the flake wait");
  assert.ok(second > reload, "the second wait must follow the reload");
  assert.equal(
    calls.filter((call) => call.startsWith("visible:")).length,
    2,
    "the retry is a single reload, not a loop",
  );
});

test("a page that never mounts rejects after the reload wait", async () => {
  reset(2);

  await assert.rejects(
    gotoWordsRoute(fakePage("/words"), "/words"),
    /session migration in flight/,
  );
  assert.ok(calls.includes("reload"), "the reload was attempted");
});

test("the ready marker defaults to the words header", async () => {
  reset();

  await gotoWordsRoute(fakePage("/words"), "/words");

  assert.ok(
    calls.includes("visible:id:words-header:60000"),
    `the default header marker was not waited on: ${calls.join(", ")}`,
  );
});

test("a custom ready marker is waited on instead of the header", async () => {
  reset();

  await gotoWordsRoute(fakePage("/grammar"), "/grammar", "grammar-header");

  assert.ok(
    calls.includes("visible:id:grammar-header:60000"),
    `the custom marker was not waited on: ${calls.join(", ")}`,
  );
  assert.ok(
    !calls.some((call) => call.includes("words-header")),
    "the default header must not be waited on for another screen",
  );
});

test("a preset that already landed on /words is not booted again", async () => {
  reset();

  await gotoWordsWithCard(fakePage("/words"));

  assert.deepEqual(
    calls,
    // A redundant navigation re-boots the app and loses the local seed,
    // so the mounted page is kept as is; the card wait plus the fonts
    // settle are the only waits.
    ["visible:id:words-card-item:60000", "timeout:2000"],
  );
});

test("another route boots into /words before the card wait", async () => {
  reset();

  await gotoWordsWithCard(fakePage("/grammar"));

  const nav = calls.indexOf("goto:/words");
  const card = calls.indexOf("visible:id:words-card-item:60000");
  assert.ok(nav >= 0, "the /words navigation is missing");
  assert.ok(card > nav, "the card wait must follow the navigation");
});

test("the card wait targets the card item, not the header", async () => {
  reset();

  await gotoWordsWithCard(fakePage("/words"));

  // A visible first card is the proof the list is non-empty; waiting on
  // the header would pass on an empty list and shoot a no-proof frame.
  assert.ok(
    calls.some((call) => call.startsWith("visible:id:words-card-item:")),
    `the card item was not waited on: ${calls.join(", ")}`,
  );
  assert.ok(
    !calls.some((call) => call.includes("words-header")),
    "the header must not be waited on for the with-card route",
  );
});
