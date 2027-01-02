import { expect } from "@playwright/test";
import { Given, Then, When, test } from "../fixtures";
import {
  setupTestUser,
  uiLogin,
  wipeClientAuthState,
} from "../../helpers/auth";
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
import { enterOnboardingUnderCollector } from "../../helpers/telemetry-entry";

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
  // The restart under the collector, the document-replacement proof and
  // the intro_start capture live in `helpers/telemetry-entry.ts` — pinned
  // by deterministic unit tests on a fake Page (uwuwu#2594, High 1).
  umamiCollector = await collectUmamiEvents(page);
  await enterOnboardingUnderCollector(page, umamiCollector, {
    isOnboardingShown,
  });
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

    // uwuwu#3140: the signed-in user is identified to the tracker with the
    // session restore. The id is the opaque account id and the session data
    // is closed to three aggregate keys. Arrival order against the funnel
    // is not asserted: `intro_start` fires on mount, before the session is
    // restored, so it can legitimately beat the identify.
    expect(
      collector.identifies.length,
      "identify beacon of the signed-in user",
    ).toBeGreaterThanOrEqual(1);
    const identify = collector.identifies[0];
    expect(identify.id.length, "distinct id is non-empty").toBeGreaterThan(0);
    const identifyBody = JSON.stringify(identify);
    expect(identifyBody, "no email in the identify").not.toContain("@");
    expect(Object.keys(identify.data).sort()).toEqual([
      "jlpt",
      "locale",
      "platform",
      "step",
    ]);
    expect(identify.data.locale).toBe("ru");
    expect(identify.data.platform).toBe("web");

    // Event properties: every step event carries the platform. `jlpt` is
    // omitted before the level step completes — the walk leaves the level
    // untouched, so the key stays absent through the whole funnel here;
    // its presence after a choice is pinned by the wasm rule test.
    for (const event of collector.events) {
      expect(event.platform, `platform у "${event.name}"`).toBe("web");
      expect(event.jlpt, `jlpt у "${event.name}"`).toBeUndefined();
    }
  },
);

// uwuwu#3140: the logout of an identified document. The tracker keeps the
// Distinct ID in memory and has no reset API, so the app reloads the
// document on logout; every later beacon must be anonymous.

// Marker written into the identified document: gone once the document is
// replaced (an SPA transition to /login alone keeps it).
const LOGOUT_MARKER = "__origa_test_logout_marker";
// Annotation carrying the logout-click stamp from the When step to the
// Then step (per-scenario state without module globals).
const LOGOUT_ANNOTATION = "logout-click";

Then(
  "пользователь вошёл по форме и трекер получил идентификатор его аккаунта",
  async ({ page }) => {
    const collector = umamiCollector!;
    // The account only has to exist for the login; the session outlives it.
    const user = await setupTestUser();
    await wipeClientAuthState(page);
    await page.goto("/login");
    await uiLogin(page, user.email, user.password);
    await expect
      .poll(() => collector.identifies.length, { timeout: 60_000 })
      .toBeGreaterThanOrEqual(1);
    await skipWhenUmamiTrackerAbsent(page);
    const identify = collector.identifies[0];
    expect(identify.id, "opaque account id (ULID)").toMatch(
      /^[0-9A-HJKMNP-TV-Z]{26}$/,
    );
    expect(JSON.stringify(identify)).not.toContain(user.email);
    expect(identify.data.locale).toBe("ru");
  },
);

Then(
  "перезагрузка документа снова передаёт тот же идентификатор",
  async ({ page }) => {
    const collector = umamiCollector!;
    const before = collector.identifies.length;
    const reloadAt = Date.now();
    await page.reload();
    // Cold start of a signed-in document: the id lives in tracker memory
    // only, so every load sends it again.
    await expect
      .poll(
        () =>
          collector.identifies.filter(({ arrivedAt }) => arrivedAt >= reloadAt)
            .length,
        { timeout: 60_000 },
      )
      .toBeGreaterThanOrEqual(1);
    const ids = collector.identifies.slice(before).map(({ id }) => id);
    expect(new Set(ids).size, "перезагрузка сохраняет id аккаунта").toBe(1);
    await page.evaluate((marker) => {
      (window as unknown as Record<string, number>)[marker] = 1;
    }, LOGOUT_MARKER);
  },
);

When("пользователь выходит со страницы профиля", async ({ page }) => {
  await page.goto("/profile");
  const logout = page.getByTestId("profile-logout-btn");
  await expect(logout).toBeVisible({ timeout: 60_000 });
  test.info().annotations.push({
    type: LOGOUT_ANNOTATION,
    description: String(Date.now()),
  });
  await logout.click();
});

Then(
  "документ перезагружается на странице входа без прежнего идентификатора",
  async ({ page }) => {
    const collector = umamiCollector!;
    const oldId = collector.identifies.at(-1)!.id;
    const logoutAt = Number(
      test
        .info()
        .annotations.filter(
          (annotation) => annotation.type === LOGOUT_ANNOTATION,
        )
        .at(-1)?.description ?? 0,
    );
    expect(logoutAt, "шаг выхода записал метку времени клика").toBeGreaterThan(
      0,
    );

    await expect(page.getByTestId("login-page")).toBeVisible({
      timeout: 120_000,
    });

    // Lower bound, event-driven: an anonymous beacon must actually
    // arrive after the logout — an empty leak list alone proves nothing
    // when nothing arrived at all.
    await expect
      .poll(
        () =>
          collector.beaconArrivals.filter(
            ({ identified, arrivedAt }) => !identified && arrivedAt >= logoutAt,
          ).length,
        { timeout: 60_000 },
      )
      .toBeGreaterThanOrEqual(1);
    // Settle window for late stragglers of the replaced document.
    await page.waitForTimeout(3_000);

    const marker = await page.evaluate(
      (name) =>
        (window as unknown as Record<string, number | undefined>)[name] ?? null,
      LOGOUT_MARKER,
    );
    const navigation = await page.evaluate(() => {
      const [entry] = performance.getEntriesByType(
        "navigation",
      ) as PerformanceNavigationTiming[];
      return entry?.type ?? "none";
    });
    const anonymousAfter = collector.beaconArrivals.filter(
      ({ identified, arrivedAt }) => !identified && arrivedAt >= logoutAt,
    ).length;
    const leaks = collector.identifiedBeacons.filter(
      ({ id, arrivedAt }) => id === oldId && arrivedAt >= logoutAt,
    );

    expect(
      marker,
      "документ заменён (метка прежнего документа не сохранилась)",
    ).toBeNull();
    expect(navigation, "выход перезагружает документ").toBe("reload");
    expect(page.url()).toMatch(/\/login$/);
    expect(
      anonymousAfter,
      "после выхода пришёл хотя бы один анонимный бикон",
    ).toBeGreaterThanOrEqual(1);
    expect(
      leaks.length,
      `биконы с прежним id после выхода: ${JSON.stringify(leaks)}`,
    ).toBe(0);
  },
);

Then(
  "вход другого аккаунта даёт трекеру другой идентификатор",
  async ({ page }) => {
    const collector = umamiCollector!;
    const knownIds = new Set(collector.identifies.map(({ id }) => id));
    const other = await setupTestUser();
    try {
      await uiLogin(page, other.email, other.password);
      await expect
        .poll(
          () =>
            collector.identifies.filter(({ id }) => !knownIds.has(id)).length,
          { timeout: 60_000 },
        )
        .toBeGreaterThanOrEqual(1);
      const identify = collector.identifies.find(
        ({ id }) => !knownIds.has(id),
      )!;
      expect(JSON.stringify(identify)).not.toContain(other.email);
      expect(identify.data.platform).toBe("web");
    } finally {
      await other.cleanup();
    }
  },
);
