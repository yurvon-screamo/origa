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
import { expect, chromium, type CDPSession, type Page } from "@playwright/test";
import { existsSync, readFileSync, rmSync, writeFileSync } from "node:fs";

import { getAppBaseUrl } from "../config";
import { setupTestUser, uiLogin } from "../helpers/auth";
import { completeOnboardingToScoring } from "../helpers/onboarding";
import { OnboardingPage } from "../pages";

const APP_BASE = getAppBaseUrl();
const CDN_HOST = new URL(process.env.ORIGA_CDN_BASE_URL ?? "").host;
const PROFILE_DIR =
  process.env.MEASURE_PROFILE_DIR ?? "/tmp/opencode/measure-precache-profile";
const USER_FILE =
  process.env.MEASURE_USER_FILE ?? "/tmp/opencode/measure-precache-user.json";
const PRECACHE_MARKER = "/__origa_card_cache_complete__";

interface RequestRecord {
  url: string;
  cls: "svg" | "opus" | "other";
  startedAt: number;
  finishedAt: number | null;
  bytes: number;
  protocol: string;
}

interface Sample {
  label: string;
  throttled: boolean;
  peakInFlight: number;
  /** Peak in-flight over svg+opus only (the pre-cache storm surface). */
  mediaPeakInFlight: number;
  protocols: string[];
  markerSeen: boolean;
  /** Milliseconds since the run start; null when the event did not happen. */
  homeAt: number | null;
  lessonAt: number | null;
  firstCardAt: number | null;
  firstAudioAfterCardMs: number | null;
  windowMs: number;
  beforeFirstCard: { svg: number; opus: number; other: number; bytes: number };
  inWindow: { svg: number; opus: number; other: number; bytes: number };
  requests: RequestRecord[];
}

function classify(url: string): RequestRecord["cls"] {
  if (url.includes("kanji_animations/") || url.includes("kanji_frames/"))
    return "svg";
  if (url.endsWith(".opus")) return "opus";
  return "other";
}

function isCdnRequest(url: string): boolean {
  if (CDN_HOST === "") return false;
  try {
    return new URL(url).host === CDN_HOST;
  } catch {
    return false;
  }
}

function tally(records: RequestRecord[]): Sample["inWindow"] {
  const sum = { svg: 0, opus: 0, other: 0, bytes: 0 };
  for (const record of records) {
    sum[record.cls] += 1;
    sum.bytes += record.bytes;
  }
  return sum;
}

function peakInFlight(records: RequestRecord[]): number {
  let peak = 0;
  for (const record of records) {
    const inFlight = records.filter(
      (other) =>
        other.startedAt <= record.startedAt &&
        (other.finishedAt ?? Infinity) > record.startedAt,
    ).length;
    peak = Math.max(peak, inFlight);
  }
  return peak;
}

/** Every CDN request of the page, through CDP (protocol and wire bytes). */
class CdpRecorder {
  readonly records: RequestRecord[] = [];
  private readonly pending = new Map<string, number>();
  private session: CDPSession | null = null;

  constructor(private readonly page: Page) {}

  async start(): Promise<void> {
    this.session = await this.page.context().newCDPSession(this.page);
    await this.session.send("Network.enable");
    this.session.on("Network.requestWillBeSent", (event) => {
      if (!isCdnRequest(event.request.url)) return;
      this.pending.set(
        event.requestId,
        this.records.push({
          url: event.request.url,
          cls: classify(event.request.url),
          startedAt: Date.now(),
          finishedAt: null,
          bytes: 0,
          protocol: "",
        }) - 1,
      );
    });
    this.session.on("Network.responseReceived", (event) => {
      const index = this.pending.get(event.requestId);
      if (index !== undefined) {
        this.records[index].protocol = event.response.protocol ?? "";
      }
    });
    const finish = (event: {
      requestId: string;
      encodedDataLength?: number;
    }) => {
      const index = this.pending.get(event.requestId);
      if (index === undefined) return;
      this.records[index].finishedAt = Date.now();
      this.records[index].bytes = event.encodedDataLength ?? 0;
      this.pending.delete(event.requestId);
    };
    this.session.on("Network.loadingFinished", finish);
    this.session.on("Network.loadingFailed", finish);
  }

  async throttle(): Promise<void> {
    await this.session?.send("Network.emulateNetworkConditions", {
      offline: false,
      latency: 400,
      downloadThroughput: (1.6 * 1024 * 1024) / 8,
      uploadThroughput: (750 * 1024) / 8,
    });
  }
}

async function markerPresent(page: Page): Promise<boolean> {
  // The marker is stored under the absolute CDN URL (cdn_cache_url),
  // so a relative match never sees it; scan the keys like the BDD steps.
  return page.evaluate(async (marker) => {
    const cache = await caches.open("origa-cdn-v1");
    const keys = await cache.keys();
    return keys.some((request) => request.url.endsWith(marker));
  }, PRECACHE_MARKER);
}

/** Waits for the pre-cache marker; false when the budget ran out. */
async function waitForMarker(page: Page, budgetMs: number): Promise<boolean> {
  const deadline = Date.now() + budgetMs;
  while (Date.now() < deadline) {
    if (await markerPresent(page).catch(() => false)) return true;
    await page.waitForTimeout(2000);
  }
  return markerPresent(page).catch(() => false);
}

async function waitHome(page: Page): Promise<void> {
  await page
    .getByTestId("home-page")
    .waitFor({ state: "visible", timeout: 300_000 });
}

async function openLessonAndPlay(
  page: Page,
): Promise<{ lessonAt: number; firstCardAt: number }> {
  await page.goto(`${APP_BASE}/lesson`, { waitUntil: "domcontentloaded" });
  const lessonAt = Date.now();
  await page
    .getByTestId("lesson-content")
    .waitFor({ state: "visible", timeout: 300_000 });
  const firstCardAt = Date.now();
  await playCards(page, 5);
  return { lessonAt, firstCardAt };
}

/** Five cards: reveal, rate, or pick the first quiz option and go on. */
async function playCards(page: Page, cards: number): Promise<void> {
  for (let i = 0; i < cards; i++) {
    const reveal = page.getByTestId("lesson-show-answer-btn");
    const option = page.getByTestId("quiz-option-0");
    const good = page.getByTestId("lesson-rating-btn-good");
    const next = page.getByTestId("lesson-card-next-btn");
    const deadline = Date.now() + 20_000;
    while (Date.now() < deadline) {
      if (await reveal.isVisible().catch(() => false)) {
        await reveal.click({ timeout: 3000 }).catch(() => {});
      } else if (await good.isVisible().catch(() => false)) {
        await good.click({ timeout: 3000 }).catch(() => {});
        break;
      } else if (await option.isVisible().catch(() => false)) {
        await option.click({ timeout: 3000 }).catch(() => {});
      } else if (await next.isVisible().catch(() => false)) {
        await next.click({ timeout: 3000 }).catch(() => {});
        break;
      }
      await page.waitForTimeout(200);
    }
  }
}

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

async function seedUser(): Promise<Credentials> {
  const user = await setupTestUser();
  const browser = await chromium.launch();
  const context = await browser.newContext({
    baseURL: APP_BASE,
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

function loadCredentials(): Credentials {
  return JSON.parse(readFileSync(USER_FILE, "utf8")) as Credentials;
}

async function loginWithRetry(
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

async function firstOpen(page: Page, label: string): Promise<Sample> {
  const startedAt = Date.now();
  const recorder = new CdpRecorder(page);
  await recorder.start();
  const throttled = process.env.MEASURE_THROTTLE === "1";
  if (throttled) await recorder.throttle();

  await loginWithRetry(page, loadCredentials());
  await waitHome(page);
  const homeAt = Date.now();
  const { lessonAt, firstCardAt } = await openLessonAndPlay(page);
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
  const { lessonAt, firstCardAt } = await openLessonAndPlay(page);
  await page.waitForTimeout(10_000);
  return buildSample(label, false, recorder.records.slice(recordsBefore), {
    homeAt,
    lessonAt,
    firstCardAt,
    markerSeen,
  });
}

function buildSample(
  label: string,
  throttled: boolean,
  records: RequestRecord[],
  events: {
    homeAt: number;
    lessonAt: number;
    firstCardAt: number;
    markerSeen: boolean;
  },
): Sample {
  const since = (at: number) => at - events.homeAt;
  const firstAudio = records
    .filter((r) => r.cls === "opus" && r.startedAt >= events.lessonAt)
    .map((r) => r.finishedAt)
    .find((finishedAt): finishedAt is number => finishedAt !== null);
  return {
    label,
    throttled,
    peakInFlight: peakInFlight(records),
    mediaPeakInFlight: peakInFlight(records.filter((r) => r.cls !== "other")),
    protocols: [...new Set(records.map((r) => r.protocol).filter(Boolean))],
    markerSeen: events.markerSeen,
    homeAt: 0,
    lessonAt: since(events.lessonAt),
    firstCardAt: since(events.firstCardAt),
    firstAudioAfterCardMs:
      firstAudio !== undefined ? firstAudio - events.firstCardAt : null,
    windowMs: Date.now() - events.homeAt,
    beforeFirstCard: tally(
      records.filter((r) => r.startedAt < events.firstCardAt),
    ),
    inWindow: tally(records),
    requests: records.map((r) => ({ ...r })),
  };
}

function render(sample: Sample): string {
  const s = (ms: number | null) =>
    ms === null ? "—" : `${(ms / 1000).toFixed(1)} s`;
  const kib = (bytes: number) => `${(bytes / 1024).toFixed(0)} KiB`;
  const rows: Array<[string, string]> = [
    ["label", sample.label],
    ["throttle", sample.throttled ? "on" : "off"],
    ["protocol", sample.protocols.join(", ") || "—"],
    ["window", s(sample.windowMs)],
    ["pre-cache marker", sample.markerSeen ? "seen" : "not seen"],
    ["first card", s(sample.firstCardAt)],
    ["first audio after the card", s(sample.firstAudioAfterCardMs)],
    [
      "before the first card",
      `svg ${sample.beforeFirstCard.svg}, opus ${sample.beforeFirstCard.opus}, other ${sample.beforeFirstCard.other}, ${kib(sample.beforeFirstCard.bytes)}`,
    ],
    [
      "in the window",
      `svg ${sample.inWindow.svg}, opus ${sample.inWindow.opus}, other ${sample.inWindow.other}, ${kib(sample.inWindow.bytes)}`,
    ],
    ["peak in-flight", String(sample.peakInFlight)],
    ["peak in-flight (svg+opus)", String(sample.mediaPeakInFlight)],
  ];
  return rows.map(([name, value]) => `| ${name} | ${value} |`).join("\n");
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
      await seedUser();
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
