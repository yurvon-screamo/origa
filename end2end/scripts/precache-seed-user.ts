/**
 * The measurement user: seed it once (onboarding to a known level),
 * persist its credentials, and log in with retries.
 */
import { expect, chromium, type Page } from "@playwright/test";
import { readFileSync, writeFileSync } from "node:fs";

import { setupTestUser, uiLogin } from "../helpers/auth";
import { completeOnboardingToScoring } from "../helpers/onboarding";
import { OnboardingPage } from "../pages";

export const PROFILE_DIR =
  process.env.MEASURE_PROFILE_DIR ?? "/tmp/opencode/measure-precache-profile";
export const USER_FILE =
  process.env.MEASURE_USER_FILE ?? "/tmp/opencode/measure-precache-user.json";

type Credentials = { email: string; password: string };

/** Resolves when the server-side user record stops changing. */
async function waitForRemoteSettled(
  adminToken: string,
  email: string,
): Promise<void> {
  const { getTrailBaseUrl } = await import("../config");
  const url = `${getTrailBaseUrl()}/api/records/v1/domain_user?filter[email][$eq]=${encodeURIComponent(email)}`;
  const snapshot = async (): Promise<string> => {
    const response = await fetch(url, {
      headers: { Authorization: `Bearer ${adminToken}` },
    });
    if (!response.ok) throw new Error(`record read failed: ${response.status}`);
    return (await response.text()).replace(/"updated_at":"[^"]*"/g, "");
  };
  let last = await snapshot();
  let stable = 0;
  const deadline = Date.now() + 180_000;
  while (stable < 3 && Date.now() < deadline) {
    await new Promise((resolve) => setTimeout(resolve, 3000));
    const next = await snapshot();
    stable = next === last ? stable + 1 : 0;
    last = next;
  }
  console.log(`[measure] remote record settled (${last.length} bytes)`);
}

export async function seedUser(appBase: string): Promise<Credentials> {
  const user = await setupTestUser();
  const browser = await chromium.launch();
  const context = await browser.newContext({
    baseURL: appBase,
    locale: "ru-RU",
  });
  const page = await context.newPage();
  await page.setViewportSize({ width: 1280, height: 720 });
  const level = (process.env.MEASURE_LEVEL ?? "N4") as
    | "N5"
    | "N4"
    | "N3"
    | "N2"
    | "N1";
  if (process.env.MEASURE_DEBUG === "1") {
    page.on("console", (message) => {
      const text = message.text();
      if (message.type() === "error" || message.type() === "warning")
        console.log(`[console.${message.type()}] ${text.slice(0, 300)}`);
    });
    page.on("pageerror", (error) =>
      console.log(`[pageerror] ${String(error).slice(0, 300)}`),
    );
  }
  await uiLogin(page, user.email, user.password, { settleTimeout: 300_000 });
  await completeOnboardingToScoring(page, {
    level,
    skipApps: true,
    scoringReadyTimeout: 240_000,
    onboardingUrlTimeout: 90_000,
  });
  const onboarding = new OnboardingPage(page);
  await expect(onboarding.scoringHint).toBeVisible({ timeout: 30_000 });
  await onboarding.clickMarkAllKnown();
  await expect(onboarding.scoringComplete).toBeVisible({
    timeout: 240_000,
  });
  await onboarding.clickFinish();
  // The finish checkpoint saves the whole corpus; the profile under
  // measurement must not start before it is on the server.
  await page.waitForURL(/\/home/, { timeout: 240_000 });
  // The finish checkpoint saves the corpus in chunks: the measured
  // device must not restore a half-saved user.
  await waitForRemoteSettled(user.adminToken, user.email);
  const credentials: Credentials = {
    email: user.email,
    password: user.password,
  };
  writeFileSync(USER_FILE, JSON.stringify(credentials), "utf8");
  await context.close();
  await browser.close();
  return credentials;
}

export function loadCredentials(): Credentials {
  return JSON.parse(readFileSync(USER_FILE, "utf8")) as Credentials;
}

export async function loginWithRetry(
  page: Page,
  credentials: Credentials,
): Promise<void> {
  for (let attempt = 1; attempt <= 3; attempt++) {
    try {
      await uiLogin(page, credentials.email, credentials.password, {
        settleTimeout: 300_000,
      });
      return;
    } catch (error) {
      console.log(
        `[measure] login attempt ${attempt} failed: ${String(error).slice(0, 300)}`,
      );
      await page.reload({ waitUntil: "domcontentloaded" }).catch(() => {});
    }
  }
  throw new Error("login never succeeded");
}
