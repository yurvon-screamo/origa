import assert from "node:assert/strict";
import { test } from "node:test";

import type { Page } from "@playwright/test";

/**
 * The words-family routes boot the WASM app from scratch; while the
 * session migration is in flight a protected route shows the login
 * screen even for an authenticated user (the cold-boot flake). The
 * contract: one patient marker wait, then exactly one reload decided
 * by a stored session — no blind 25 s sleep and no fonts timer.
 */
const calls: string[] = [];
let failingAttempts = 0;
let attempts = 0;
let hasSession = true;

function reset(failures = 0, session = true): void {
  calls.length = 0;
  failingAttempts = failures;
  attempts = 0;
  hasSession = session;
}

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
    evaluate: async (fn: () => unknown) => {
      const source = fn.toString();
      if (source.includes("localStorage")) {
        calls.push("session");
        return hasSession;
      }
      if (source.includes("fonts")) {
        calls.push("fonts-ready");
        return undefined;
      }
      throw new Error(`unexpected evaluate: ${source}`);
    },
    getByTestId: (id: string) => {
      const locator = {
        label: `id:${id}`,
        waitFor: async ({
          state,
          timeout,
        }: {
          state: string;
          timeout: number;
        }) => {
          assert.equal(state, "visible");
          calls.push(`visible:${locator.label}:${timeout}`);
          attempts += 1;
          if (attempts <= failingAttempts) {
            throw new Error("login screen: session migration in flight");
          }
        },
      };
      return { ...locator, first: () => locator };
    },
  } as unknown as Page;
}

test("a healthy page passes the first wait without a reload", async () => {
  reset();

  await gotoWordsRoute(fakePage("/words"), "/words");

  assert.deepEqual(calls, ["goto:/words", "visible:id:words-header:60000"]);
  assert.ok(!calls.some((call) => call.startsWith("timeout:")));
});

test("the cold-boot flake reloads once after observing the session", async () => {
  reset(1);

  await gotoWordsRoute(fakePage("/words"), "/words");

  assert.deepEqual(calls, [
    "goto:/words",
    "visible:id:words-header:60000",
    "session",
    "reload",
    "visible:id:words-header:90000",
  ]);
  assert.equal(
    calls.filter((call) => call.startsWith("visible:")).length,
    2,
    "the retry is a single reload, not a loop",
  );
});

test("a hidden marker without a session fails loudly instead of reloading", async () => {
  reset(1, false);

  await assert.rejects(
    gotoWordsRoute(fakePage("/words"), "/words"),
    /no stored session .* refusing a blind reload/,
  );
  assert.deepEqual(calls, [
    "goto:/words",
    "visible:id:words-header:60000",
    "session",
  ]);
});

test("a page that never mounts rejects after the reload wait", async () => {
  reset(2);

  await assert.rejects(
    gotoWordsRoute(fakePage("/words"), "/words"),
    /marker did not become visible \(budget 90000 ms\)/,
  );
  assert.ok(calls.includes("reload"), "the reload was attempted");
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
    // so the mounted page is kept as is. A visible first card is the
    // proof the list is non-empty — waiting on the header here would
    // pass on an empty list and shoot a no-proof frame.
    ["visible:id:words-card-item:60000", "fonts-ready"],
  );
  assert.ok(
    !calls.some((call) => call.startsWith("timeout:")),
    "fonts settle on document.fonts.ready, not on a 2 s timer",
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

test("a url that merely contains /words still boots into /words", async () => {
  reset();

  // The keep-mounted predicate anchors the end of the url: /words-extra
  // is a different route and must not be mistaken for a mounted /words.
  await gotoWordsWithCard(fakePage("/words-extra"));

  assert.ok(
    calls.includes("goto:/words"),
    `the near-miss url must navigate: ${calls.join(", ")}`,
  );
});
