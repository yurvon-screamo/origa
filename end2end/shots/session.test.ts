import assert from "node:assert/strict";
import { mock, test } from "node:test";

import type { Browser, BrowserContext, Page } from "@playwright/test";

/**
 * `openShotSession` decides what "login completed" means for a capture.
 * The account helpers, the login helper and the presets are boundaries:
 * only the routing decision (expected terminal + preset) is under test.
 */
type LoginOptions = Record<string, unknown>;

const observed: {
  logins: LoginOptions[];
  presets: string[];
  contexts: Record<string, unknown>[];
  pages: number;
  closes: number;
  initScripts: number;
  storedNames: string[];
  forcedCoarse: boolean | undefined;
  closeError: Error | null;
} = {
  logins: [],
  presets: [],
  contexts: [],
  pages: 0,
  closes: 0,
  initScripts: 0,
  storedNames: [],
  forcedCoarse: undefined,
  closeError: null,
};

function reset(): void {
  observed.logins.length = 0;
  observed.presets.length = 0;
  observed.contexts.length = 0;
  observed.pages = 0;
  observed.closes = 0;
  observed.initScripts = 0;
  observed.storedNames.length = 0;
  observed.forcedCoarse = undefined;
  observed.closeError = null;
}

let storedName = "origa";

mock.module("./seed.ts", {
  namedExports: {
    readStoredUser: async () => ({
      key: "user:1",
      value: JSON.stringify({ username: storedName, email: "e2e@origa.local" }),
    }),
    writeStoredUser: async (_page: Page, key: string, value: string) => {
      storedName = (JSON.parse(value) as { username: string }).username;
      observed.storedNames.push(key);
    },
  },
});

mock.module("../fixtures/admin.ts", {
  namedExports: {
    getAdminToken: async () => ({ token: "token", csrfToken: "csrf" }),
    createTestUser: async () => 1,
    deleteTestUserWithRetry: async () => undefined,
  },
});

mock.module("../helpers/auth.ts", {
  namedExports: {
    DEFAULT_TEST_PASSWORD: "secret",
    generateUniqueEmail: () => "e2e@origa.local",
    uiLogin: async (
      _page: Page,
      _email: string,
      _password: string,
      options: LoginOptions,
    ) => {
      observed.logins.push(options);
      return { elapsedMs: 0 };
    },
  },
});

mock.module("./presets/index.ts", {
  namedExports: {
    presets: {
      fresh: async () => {
        observed.presets.push("fresh");
      },
    },
  },
});

const { openShotSession, pinGreetingHours, SHOT_HOST_HOURS, SHOT_HOST_NAME } =
  await import("./session.ts");

const fakeBrowser = {
  newContext: async (
    contextOptions: Record<string, unknown>,
  ): Promise<BrowserContext> => {
    observed.contexts.push(contextOptions);
    return {
      on: () => undefined,
      browser: () => undefined,
      addInitScript: async () => {
        observed.initScripts += 1;
      },
      newPage: async (): Promise<Page> => {
        observed.pages += 1;
        return {
          on: () => undefined,
          goto: async () => undefined,
          reload: async () => undefined,
          waitForURL: async () => undefined,
          evaluate: async () =>
            observed.forcedCoarse ??
            observed.contexts.at(-1)?.hasTouch === true,
        } as unknown as Page;
      },
      close: async () => {
        observed.closes += 1;
        if (observed.closeError) throw observed.closeError;
      },
    } as unknown as BrowserContext;
  },
} as unknown as Browser;

function options(
  overrides: Partial<Parameters<typeof openShotSession>[0]> = {},
): Parameters<typeof openShotSession>[0] {
  return {
    browser: fakeBrowser,
    baseURL: "http://localhost:1421",
    locale: "ru-RU",
    viewport: "desktop",
    preset: "fresh",
    ...overrides,
  };
}

test("consent: required waits for the consent terminal and skips the preset", async () => {
  reset();
  storedName = SHOT_HOST_NAME;

  const session = await openShotSession(options({ consent: "required" }));
  await session.close();

  assert.equal(observed.logins.length, 1);
  assert.equal(observed.logins[0]?.expected, "consent");
  assert.equal(observed.logins[0]?.consent, false);
  assert.deepEqual(observed.presets, []);
  assert.equal(observed.pages, 1);
  assert.equal(observed.initScripts, 1);
  assert.deepEqual(observed.storedNames, []);
});

test("pre-approved consent waits for the app terminal and applies the preset", async () => {
  reset();
  storedName = SHOT_HOST_NAME;

  const session = await openShotSession(options({ consent: "preapproved" }));
  await session.close();

  assert.equal(observed.logins.length, 1);
  assert.equal(observed.logins[0]?.expected, "app");
  assert.equal(observed.logins[0]?.consent, true);
  assert.deepEqual(observed.presets, ["fresh"]);
  assert.equal(observed.initScripts, 1);
  assert.equal(SHOT_HOST_HOURS, 12);
  assert.deepEqual(observed.storedNames, []);
});

test("a generated account name is pinned to the stable display name", async () => {
  reset();
  storedName = "e2e-1765296000-1234";

  const session = await openShotSession(options());
  await session.close();

  assert.equal(storedName, SHOT_HOST_NAME);
  assert.deepEqual(observed.storedNames, ["user:1"]);
});

test("the init script body really fixes the greeting hour", () => {
  const original = Object.getOwnPropertyDescriptor(Date.prototype, "getHours");
  try {
    pinGreetingHours(SHOT_HOST_HOURS);
    assert.equal(new Date().getHours(), SHOT_HOST_HOURS);
    // A different value must be observable — otherwise the test cannot
    // detect an init script that silently does nothing.
    pinGreetingHours(SHOT_HOST_HOURS + 1);
    assert.equal(new Date().getHours(), SHOT_HOST_HOURS + 1);
  } finally {
    if (original) Object.defineProperty(Date.prototype, "getHours", original);
  }
});

test("an anonymous scenario never calls the login helper", async () => {
  reset();

  const session = await openShotSession(options({ auth: "none" }));
  await session.close();

  assert.deepEqual(observed.logins, []);
  assert.deepEqual(observed.presets, []);
  assert.equal(observed.pages, 1);
});

test("a mobile session emulates touch without switching to mobile mode", async () => {
  reset();

  const session = await openShotSession(options({ viewport: "mobile" }));
  await session.close();

  assert.equal(observed.contexts[0]?.hasTouch, true);
  assert.equal("isMobile" in (observed.contexts[0] ?? {}), false);
});

test("a mobile-short session emulates touch like the phone class", async () => {
  reset();

  const session = await openShotSession(options({ viewport: "mobile-short" }));
  await session.close();

  assert.equal(observed.contexts[0]?.hasTouch, true);
  assert.deepEqual(observed.contexts[0]?.viewport, {
    width: 390,
    height: 400,
  });
});

test("a desktop session keeps the fine pointer", async () => {
  reset();

  const session = await openShotSession(options({ viewport: "desktop" }));
  await session.close();

  assert.equal(observed.contexts[0]?.hasTouch, false);
});

test("a session closes its context when the pointer mode contradicts the viewport", async () => {
  reset();
  observed.forcedCoarse = false;

  await assert.rejects(
    () => openShotSession(options({ viewport: "mobile" })),
    /mobile context reports \(pointer: coarse\)=false, expected true/,
  );
  assert.equal(observed.closes, 1);

  reset();
  observed.forcedCoarse = false;
  await assert.rejects(
    () => openShotSession(options({ viewport: "mobile-short" })),
    /mobile-short context reports \(pointer: coarse\)=false, expected true/,
  );
  assert.equal(observed.closes, 1);
});

test("a failing close() never replaces the error of the opening path", async () => {
  // A dead context throws its own Protocol error on close(); the
  // pointer-mode refusal that triggered the close must stay the error
  // the caller sees (uwuwu#3015).
  reset();
  observed.forcedCoarse = true; // contradicts the desktop viewport
  observed.closeError = new Error(
    "browserContext.close: Protocol error (Target.disposeBrowserContext)",
  );
  const logged: string[] = [];
  const originalError = console.error;
  console.error = (...args: unknown[]) => {
    logged.push(args.map(String).join(" "));
  };
  try {
    await assert.rejects(
      openShotSession(options()),
      (error: unknown) =>
        error instanceof Error && error.message.includes("(pointer: coarse)"),
    );
  } finally {
    console.error = originalError;
  }
  assert.equal(observed.closes, 1);
  assert.equal(
    logged.filter((line) => line.includes("Target.disposeBrowserContext"))
      .length,
    1,
  );
});
