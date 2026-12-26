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
import { closeWithoutMasking } from "./closing.ts";
import { readStoredUser, writeStoredUser } from "./seed.ts";
import { VIEWPORTS, type ViewportTag } from "./viewports.ts";

/**
 * The two inputs of the home greeting that otherwise vary between runs.
 *
 * Only `Date.prototype.getHours` is fixed: the wall clock itself keeps
 * running, so relative due dates (computed in Node) and the app's `Utc::now()`
 * stay in sync. `welcome_card.rs` is the sole consumer of `get_hours()`.
 */
export const SHOT_HOST_HOURS = 12;
export const SHOT_HOST_NAME = "origa";

/** Body of the init script; exported so a unit test can execute it. */
export function pinGreetingHours(hours: number): void {
  Object.defineProperty(Date.prototype, "getHours", {
    configurable: true,
    value: () => hours,
  });
}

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
 * Reports the browser-level failures of one session: a crashed page or
 * context, an uncaught page error, a browser that went away. The harness
 * never "recovers" these — it only makes sure the report names them.
 */
function attachBrowserDiagnostics(
  context: BrowserContext,
  page: Page,
  label: string,
): void {
  const report = (event: string, detail?: unknown): void => {
    console.error(
      `  ! browser event [${label}]: ${event}${
        detail === undefined ? "" : `: ${String(detail)}`
      }`,
    );
  };
  context.on("weberror", (error) => report("weberror", error));
  page.on("crash", () => report("page crash"));
  page.on("pageerror", (error) => report("pageerror", error));
  page.on("close", () => report("page closed"));
  context.browser()?.on("disconnected", () => report("browser disconnected"));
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
  return viewport === "mobile" || viewport === "mobile-short";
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
 * Pins the name shown in the home greeting. The account email stays unique
 * for the admin API and the user swiper; only the displayed copy is fixed.
 */
async function pinDisplayName(page: Page): Promise<void> {
  const stored = await readStoredUser(page);
  const user = JSON.parse(stored.value) as Record<string, unknown>;
  if (user["username"] === SHOT_HOST_NAME) return;
  user["username"] = SHOT_HOST_NAME;
  await writeStoredUser(page, stored.key, JSON.stringify(user));
  // The reload re-reads the local record. Keep the current route: a lesson,
  // words or onboarding scenario must stay where its preset left it.
  await page.reload({ waitUntil: "domcontentloaded" });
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
  await context.addInitScript(pinGreetingHours, SHOT_HOST_HOURS);
  const page = await context.newPage();

  // Browser-level failures of the session, reported as their own lines.
  // Without them a crashed renderer showed only as a close() exception
  // after the scenario had already failed (uwuwu#2649, uwuwu#3015).
  attachBrowserDiagnostics(context, page, `${options.viewport}`);

  try {
    await assertPointerMode(page, options.viewport);
  } catch (error) {
    await closeWithoutMasking(
      () => context.close(),
      `context of the ${options.viewport} session after the pointer-mode refusal`,
    );
    throw error;
  }

  if (options.auth === "none") {
    try {
      await page.goto(options.baseURL, { waitUntil: "domcontentloaded" });
    } catch (error) {
      await closeWithoutMasking(
        () => context.close(),
        `context of the ${options.viewport} session after a failed first navigation`,
      );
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
      await pinDisplayName(page);
    }
  } catch (error) {
    await closeWithoutMasking(
      () => context.close(),
      `context of the ${options.viewport} session after a failed login or preset`,
    );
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
