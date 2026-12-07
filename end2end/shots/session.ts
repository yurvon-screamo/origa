import type { Browser, BrowserContext, Page } from "@playwright/test";

import {
  createTestUser,
  deleteTestUserWithRetry,
  getAdminToken,
} from "../fixtures/admin.ts";
import {
  DEFAULT_TEST_PASSWORD,
  generateUniqueEmail,
  uiLogin,
  type LoginTerminal,
} from "../helpers/auth.ts";
import { presets } from "./presets/index.ts";
import type { PresetId } from "./presets/registry.ts";
import { VIEWPORTS, type ViewportTag } from "./viewports.ts";

export interface ShotSessionOptions {
  browser: Browser;
  baseURL: string;
  locale: string;
  viewport: ViewportTag;
  preset: PresetId;
  auth?: "session" | "none";
  consent?: "preapproved" | "required";
}

export interface ShotSession {
  context: BrowserContext;
  page: Page;
  /** Removes the test account and closes the browser context. */
  close(): Promise<void>;
}

/**
 * Whether a capture of this viewport must report a coarse primary pointer.
 *
 * A phone viewport without touch emulation still reports `(pointer: fine)`,
 * so CSS that hides keyboard hints on touch devices never fires in the
 * frame. `isMobile` is deliberately not set: it changes the UA and the
 * handling of `meta viewport` without affecting the pointer modes.
 */
function expectsCoarsePointer(viewport: ViewportTag): boolean {
  return viewport === "mobile";
}

/** Fails before a pixel is written when the context lies about touch. */
async function assertPointerMode(
  page: Page,
  viewport: ViewportTag,
): Promise<void> {
  const coarse = await page.evaluate(
    () => window.matchMedia("(pointer: coarse)").matches,
  );
  const expected = expectsCoarsePointer(viewport);
  if (coarse !== expected) {
    throw new Error(
      `${viewport} context reports (pointer: coarse)=${coarse}, expected ${expected}`,
    );
  }
}

/**
 * Opens a logged-in session for a capture.
 *
 * Default: a fresh test account, consent pre-approved, login done and the
 * preset applied. Scenarios with `auth: "none"` get an anonymous session;
 * `consent: "required"` keeps the logged-in session but withholds consent.
 * The account is deleted afterwards — a capture must not leave accounts.
 */
export async function openShotSession(
  options: ShotSessionOptions,
): Promise<ShotSession> {
  const viewport = VIEWPORTS[options.viewport];
  const context = await options.browser.newContext({
    baseURL: options.baseURL,
    locale: options.locale,
    viewport: { width: viewport.width, height: viewport.height },
    hasTouch: expectsCoarsePointer(options.viewport),
  });
  const page = await context.newPage();

  try {
    await assertPointerMode(page, options.viewport);
  } catch (error) {
    await context.close();
    throw error;
  }

  if (options.auth === "none") {
    try {
      await page.goto(options.baseURL, { waitUntil: "domcontentloaded" });
    } catch (error) {
      await context.close();
      throw error;
    }
    return {
      context,
      page,
      close: async () => await context.close(),
    };
  }

  const { token, csrfToken } = await getAdminToken();
  const email = generateUniqueEmail();
  const userId = await createTestUser(
    token,
    csrfToken,
    email,
    DEFAULT_TEST_PASSWORD,
  );

  try {
    const expected: LoginTerminal =
      options.consent === "required" ? "consent" : "app";
    await uiLogin(page, email, DEFAULT_TEST_PASSWORD, {
      baseURL: options.baseURL,
      consent: options.consent !== "required",
      expected,
    });
    if (expected === "app") {
      await presets[options.preset]({ page, baseURL: options.baseURL });
    }
  } catch (error) {
    await context.close();
    await deleteTestUserWithRetry(token, csrfToken, userId, email).catch(
      () => undefined,
    );
    throw error;
  }

  return {
    context,
    page,
    close: async () => {
      await context.close();
      await deleteTestUserWithRetry(token, csrfToken, userId, email).catch(
        () => undefined,
      );
    },
  };
}
