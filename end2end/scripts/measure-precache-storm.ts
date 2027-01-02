/**
 * Measures the first-open request storm of the card pre-cache
 * (uwuwu#3486): request count and volume by resource class, the peak
 * number of in-flight CDN requests, the time to the first lesson card and
 * to the first audio response, the CDN protocol. One run = one browser
 * profile in `MEASURE_PROFILE_DIR` (removed before a first-open run).
 *
 * The stack is started by hand (end2end/README.md, «Замер шторма
 * precache»). Not a Playwright test: the file sits outside both
 * `testDir`s, runs by hand, and its numbers go into a task report.
 *
 * Run from end2end/:
 *   npx tsx scripts/measure-precache-storm.ts --label after
 *
 * Environment:
 *   MEASURE_USER_FILE   JSON {email,password} of the seeded user. A
 *                       missing file seeds the user (level MEASURE_LEVEL)
 *                       and writes it; a present file is reused.
 *   MEASURE_LEVEL       Seed level, default N4; N1 = the full corpus.
 *   MEASURE_THROTTLE    1 = emulate a slow mobile network (400 ms
 *                       latency, 1.6 Mbit/s down, 750 kbit/s up).
 *   MEASURE_TAIL_MS     Observation window after the 5th card on the home
 *                       page, default 60000. The pre-cache need not finish
 *                       inside it.
 *   MEASURE_REPEAT      1 = repeated open of the same profile: no login
 *                       form, no seed; the run reports the CDN requests
 *                       of the open itself.
 *   MEASURE_DRAIN_MS    Repeat run: wait for the pre-cache marker up to
 *                       this long before opening the lesson (default 0).
 *   MEASURE_PROFILE_DIR Profile directory, default
 *                       /tmp/opencode/measure-precache-profile.
 *   MEASURE_OUT         The JSON result is written here.
 */
import { chromium, type Page } from "@playwright/test";
import { existsSync, rmSync, writeFileSync } from "node:fs";

import { getAppBaseUrl } from "../config";

import {
  markerPresent,
  openLessonAndPlay,
  waitForMarker,
  waitHome,
} from "./precache-page-drive";
import {
  PROFILE_DIR,
  USER_FILE,
  loadCredentials,
  loginWithRetry,
  seedUser,
} from "./precache-seed-user";
import { buildSample, render, type Sample } from "./precache-sample";
import { CdpRecorder } from "./precache-recorder";

const APP_BASE = getAppBaseUrl();

async function firstOpen(page: Page, label: string): Promise<Sample> {
  const startedAt = Date.now();
  const recorder = new CdpRecorder(page);
  await recorder.start();
  const throttled = process.env.MEASURE_THROTTLE === "1";
  if (throttled) await recorder.throttle();

  await loginWithRetry(page, loadCredentials());
  await waitHome(page);
  const homeAt = Date.now();
  const { lessonAt, firstCardAt } = await openLessonAndPlay(page, APP_BASE);
  console.log(
    `[measure] home ${((homeAt - startedAt) / 1000).toFixed(1)} s, first card ${((firstCardAt - startedAt) / 1000).toFixed(1)} s`,
  );
  await page.goto(`${APP_BASE}/home`, { waitUntil: "domcontentloaded" });
  await page.waitForTimeout(Number(process.env.MEASURE_TAIL_MS ?? 60000));
  const markerSeen = await markerPresent(page).catch(() => false);
  return buildSample(label, throttled, recorder.records, {
    homeAt,
    lessonAt,
    firstCardAt,
    markerSeen,
  });
}

async function repeatOpen(page: Page, label: string): Promise<Sample> {
  const recorder = new CdpRecorder(page);
  await recorder.start();
  const drainMs = Number(process.env.MEASURE_DRAIN_MS ?? 0);
  let markerSeen = false;
  if (drainMs > 0) {
    await page.goto(APP_BASE, { waitUntil: "domcontentloaded" });
    markerSeen = await waitForMarker(page, drainMs);
  }
  const recordsBefore = recorder.records.length;
  await page.goto(APP_BASE, { waitUntil: "domcontentloaded" });
  const homeAt = Date.now();
  await waitHome(page);
  const { lessonAt, firstCardAt } = await openLessonAndPlay(page, APP_BASE);
  await page.waitForTimeout(10_000);
  return buildSample(label, false, recorder.records.slice(recordsBefore), {
    homeAt,
    lessonAt,
    firstCardAt,
    markerSeen,
  });
}

async function main(): Promise<void> {
  const label = process.argv.includes("--label")
    ? process.argv[process.argv.indexOf("--label") + 1]
    : "run";
  const repeat = process.env.MEASURE_REPEAT === "1";
  if (!repeat) {
    rmSync(PROFILE_DIR, { recursive: true, force: true });
    if (!existsSync(USER_FILE)) {
      console.log("[measure] seeding the measurement user…");
      await seedUser(APP_BASE);
    }
  }
  const context = await chromium.launchPersistentContext(PROFILE_DIR, {
    baseURL: APP_BASE,
    locale: "ru-RU",
    viewport: { width: 1280, height: 720 },
  });
  const page = context.pages()[0] ?? (await context.newPage());
  page.setDefaultTimeout(15_000);
  const sample = repeat
    ? await repeatOpen(page, label)
    : await firstOpen(page, label);
  await context.close();
  const out = process.env.MEASURE_OUT;
  if (out) writeFileSync(out, JSON.stringify(sample, null, 2), "utf8");
  console.log(`\n${render(sample)}\n`);
}

main().catch((error) => {
  console.error(error);
  process.exitCode = 1;
});
