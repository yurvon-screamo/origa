import { expect } from "@playwright/test";
import { Given, Then } from "../fixtures";
import {
  collectUmamiEvents,
  expectUmamiEventSequence,
  formatUmamiDiagnostics,
  pageDiagnostics,
  samplerDocId,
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
// completion in walk order, ending with the programmatic
// onboarding_complete fired at the scoring finish callback entry.
// locale/device come from the event data properties (e2e pins locale
// ru-RU; Desktop Chrome classifies as desktop).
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
  // Document handoff (the mechanism behind the CI losses, attributed
  // in review round 3): this scenario walks through THREE documents.
  // The fixture document emitted intro_start before the collector
  // existed and wrote the dedup key. The entry document (this goto)
  // re-emits intro_start under the collector and rewrites the key.
  // The walk document — completeOnboardingToScoring starts with
  // `page.goto("/")` (helpers/onboarding.ts) — inherits the key via
  // sessionStorage, so its intro mount stays silent BY DESIGN. If
  // the entry document's tracker is not ready when the walk's goto
  // destroys it, intro_start dies with that document's pending
  // queue and no later document can re-emit it. The CI signature of
  // run 49658461409: the remaining 13 events arrive in one flush,
  // trackerReadyAt=7214, script.js aborted once per replaced
  // document; `navigations=[navigate:/]` is the walk's goto, not
  // evidence about this restart. (The round-1 P-sample run
  // 49620167372 shares only the funnel shape — first event missing,
  // the rest delivered; its diagnostics printed navigations only.)
  // Hence the
  // load-bearing invariant of this Given: intro_start must be
  // CAPTURED while the entry document is alive — before the next
  // Given starts the walk. The wait below is that capture, at the
  // full contract length (pending TTL 60 s, scenario budget 60 s):
  // a shorter poll would re-enter and abort a tracker load in
  // flight (the round-2 15 s loop, removed). Replacement of the
  // document is proven by the sampler token; "not replaced" is a
  // harness anomaly to fail on with diagnostics, not to retry over.
  const before = await samplerDocId(page);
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
  try {
    await expect
      .poll(
        async () => {
          const id = await samplerDocId(page);
          return id !== null && id !== before;
        },
        { timeout: 10_000 },
      )
      .toBe(true);
  } catch (error) {
    const diagnostics = await pageDiagnostics(page, collector).catch(
      () => null,
    );
    throw new Error(
      `документ онбординга не заменён после входа под коллектором: ${error instanceof Error ? error.message : String(error)}` +
        (diagnostics ? `; ${formatUmamiDiagnostics(diagnostics)}` : ""),
      { cause: error },
    );
  }
  try {
    await collector.waitForEvent("onboarding_intro_start", {
      timeoutMs: 60_000,
    });
  } catch (error) {
    const diagnostics = await pageDiagnostics(page, collector).catch(
      () => null,
    );
    throw new Error(
      `intro_start не перехвачен за контрактное окно после входа под коллектором: ${error instanceof Error ? error.message : String(error)}` +
        (diagnostics ? `; ${formatUmamiDiagnostics(diagnostics)}` : ""),
      { cause: error },
    );
  }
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
