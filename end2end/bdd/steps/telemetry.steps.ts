import { expect } from "@playwright/test";
import { Given, Then } from "../fixtures";
import {
  collectUmamiEvents,
  expectUmamiEventSequence,
  formatUmamiDiagnostics,
  pageDiagnostics,
  skipWhenUmamiTrackerAbsent,
  UmamiWaitTimeoutError,
  type UmamiEventCollector,
} from "../../helpers/analytics";
import {
  completeOnboardingToScoring,
  isOnboardingShown,
} from "../../helpers/onboarding";

// Collector for the telemetry scenario below. Scenario-scoped: playwright-bdd
// runs scenarios of a file sequentially within a worker (same pattern as the
// relay-user list in onboarding_scoring.steps.ts), so a single slot is safe.
let umamiCollector: UmamiEventCollector | null = null;

// The full step-wise funnel of issue #774: every onboarding step start and
// completion in walk order, ending with the declarative onboarding_complete
// of the scoring finish button. locale/device come from the event data
// properties (e2e pins locale ru-RU; Desktop Chrome classifies as desktop).
const ONBOARDING_EVENT_FUNNEL = [
  { name: "onboarding_intro_start", locale: "ru", device: "desktop" },
  { name: "onboarding_intro_complete", locale: "ru", device: "desktop" },
  { name: "onboarding_load_start", locale: "ru", device: "desktop" },
  { name: "onboarding_load_complete", locale: "ru", device: "desktop" },
  { name: "onboarding_jlpt_start", locale: "ru", device: "desktop" },
  { name: "onboarding_jlpt_complete", locale: "ru", device: "desktop" },
  { name: "onboarding_apps_start", locale: "ru", device: "desktop" },
  { name: "onboarding_apps_complete", locale: "ru", device: "desktop" },
  { name: "onboarding_progress_start", locale: "ru", device: "desktop" },
  { name: "onboarding_progress_complete", locale: "ru", device: "desktop" },
  { name: "onboarding_summary_start", locale: "ru", device: "desktop" },
  { name: "onboarding_summary_complete", locale: "ru", device: "desktop" },
  { name: "onboarding_scoring_start", locale: "ru", device: "desktop" },
  { name: "onboarding_complete", locale: "ru", device: "desktop" },
];

Given("перехват запросов аналитики Umami", async ({ page }) => {
  // Installed before any onboarding walk: only requests issued after this
  // call are captured, so nothing from the fixture login pollutes the log.
  umamiCollector = await collectUmamiEvents(page);
  const collector = umamiCollector;
  // Race with the page fixture: it auto-navigates the fresh user to
  // /onboarding BEFORE this Given runs, and on a fast dist the
  // intro_start beacon is already gone by the time the route above is
  // installed (two local dist runs lost exactly that first event while
  // the rest of the funnel arrived). Restart the walk under the
  // collector: clear the in-tab start-dedup key (sessionStorage
  // `umami_last_start_step`, telemetry.rs) and re-enter /onboarding
  // with a full navigation, so the intro mount re-emits intro_start
  // into the interception. The dedup itself is untouched — mid-walk
  // remounts still emit once.
  //
  // A single reload proved insufficient in CI (run 49658461409:
  // navigations=[navigate:/] — the reload produced no fresh document
  // mount, intro_start never re-emitted, yet trackerReadyAt=7214 and
  // no flusher warn; the remaining 13 events arrived in one flush).
  // So the restart is verified, not assumed: after each entry we wait
  // until intro_start is actually captured (it may sit in the pending
  // queue until the tracker loads — seconds on a loaded runner), and
  // only a document whose intro_start never arrives is re-entered.
  // A re-entry kills the previous document's queue with it, so a
  // captured intro_start cannot duplicate: the loop only repeats
  // while the event is absent from the collector.
  for (let attempt = 1; attempt <= 3; attempt++) {
    await page.evaluate(() =>
      window.sessionStorage.removeItem("umami_last_start_step"),
    );
    await page.goto("/onboarding", { waitUntil: "domcontentloaded" });
    // The goto returns at domcontentloaded, before the WASM boot: wait
    // for the wizard mount so the next Given's tracker probe (script
    // tag injected at boot) and the intro_start emission both happen
    // after the interception is in place.
    expect(
      await isOnboardingShown(page),
      "onboarding wizard must be shown after the collector restart",
    ).toBe(true);
    const captured = await expect
      .poll(
        () =>
          collector.events.some(
            (event) => event.name === "onboarding_intro_start",
          ),
        { timeout: 15_000 },
      )
      .toBe(true)
      .then(() => true)
      .catch(() => false);
    if (captured) return;
  }
  const diagnostics = await pageDiagnostics(page, collector).catch(
    () => null,
  );
  throw new Error(
    `intro_start не перехвачен после 3 перезаходов в онбординг под коллектором` +
      (diagnostics ? `; ${formatUmamiDiagnostics(diagnostics)}` : ""),
  );
});

Given("новый пользователь с включённой аналитикой", async ({ page }) => {
  await page.waitForURL(/\/(home|onboarding)/, { timeout: 30_000 });
  await skipWhenUmamiTrackerAbsent(page);
});

// Telemetry-specific walk: identical to the shared empty-import Given, plus
// a daily-load click — an intra-step state mutation proving that start
// events fire on step ENTRY, not on every interaction (issue #774 review).
Given(
  "новый пользователь дошёл до шага сводки импорта с кликом темпа загрузки",
  async ({ page }) => {
    const reached = await completeOnboardingToScoring(page, {
      level: "none",
      skipApps: true,
      stopAtSummary: true,
      selectDailyLoad: true,
    });
    expect(reached, "onboarding must stop at the summary step").toBe(true);
  },
);

Then(
  "трекер Umami отправил события всех шагов онбординга",
  async ({ page }) => {
    expect(
      umamiCollector,
      "перехват должен быть установлен раньше хода",
    ).not.toBeNull();
    const collector = umamiCollector!;
    // Beacons land asynchronously after the finish click — wait
    // event-driven for the last funnel event before asserting the ordered
    // sequence (#2594 S0: the route handler settles the wait, no polling
    // discreteness). The budget is generous on purpose: on a loaded
    // 2-core CI runner the declarative beacon flush after the home
    // transition can exceed 15s (uwuwu#2458: four deterministic timeouts
    // with the flow itself complete on the home page, while the same
    // scenario passes locally in seconds). TELEMETRY_FORENSIC_MS extends
    // observation past the main budget for the attribution series only
    // (S1 protocol: 60000); the outcome stays a failure either way, and
    // the reject snapshot carries the late-arrival stamp.
    const forensicMs = Number(process.env.TELEMETRY_FORENSIC_MS ?? 0) || 0;
    try {
      await collector.waitForEvent("onboarding_complete", {
        timeoutMs: 60_000,
        forensicMs,
      });
    } catch (error) {
      const diagnostics = await pageDiagnostics(page, collector).catch(
        () => null,
      );
      const snapshot =
        error instanceof UmamiWaitTimeoutError ? error.snapshot : null;
      throw new Error(
        `onboarding_complete не доставлен за основной бюджет: ${error instanceof Error ? error.message : String(error)}` +
          `; lateArrivalMs=${snapshot?.lateArrivalMs ?? "null"}` +
          (diagnostics ? `; ${formatUmamiDiagnostics(diagnostics)}` : ""),
        { cause: error },
      );
    }

    // Exact equality: the collector holds precisely the funnel, no duplicate
    // starts (intra-step mutations must not re-fire them) and no extras.
    // Navigation entries are in the message for failure forensics: the
    // sessionStorage dedup survives reloads, so a duplicate start here
    // means a second wasm session (fresh tab / storage failure), not a
    // reload mid-walk.
    const diagnostics = await pageDiagnostics(page, collector);

    const names = collector.events.map((event) => event.name);
    const expectedNames = ONBOARDING_EVENT_FUNNEL.map((event) => event.name);
    expect(
      names,
      `точная воронка: без дублей start и лишних событий; ${formatUmamiDiagnostics(diagnostics)}`,
    ).toEqual(expectedNames);

    await expectUmamiEventSequence(collector, ONBOARDING_EVENT_FUNNEL);
  },
);
