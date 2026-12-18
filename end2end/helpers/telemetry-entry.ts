import { expect, type Page } from "@playwright/test";

import {
  formatUmamiDiagnostics,
  pageDiagnostics,
  samplerDocId,
  type UmamiEventCollector,
} from "./analytics.ts";

/**
 * Telemetry scenario entry orchestration (uwuwu#2594): the body of the
 * `перехват запросов аналитики Umami` Given, extracted from
 * `bdd/steps/telemetry.steps.ts` so the load-bearing invariant is pinned
 * by a deterministic unit test on a fake Page (`telemetry-entry.test.ts`)
 * instead of living only in the live scenario.
 *
 * ### Why the entry document is re-entered
 *
 * The page fixture auto-navigates the fresh user to `/onboarding` BEFORE
 * the Given runs, so the fixture document already emitted intro_start
 * (before the collector existed) and wrote the in-tab start-dedup key
 * (`sessionStorage umami_last_start_step`, telemetry.rs). Restarting the
 * walk under the collector — clear the dedup key, then a full `goto
 * /onboarding` — mounts the wizard again and re-emits intro_start into
 * the route interception. The dedup itself is untouched: mid-walk
 * remounts still emit once.
 *
 * ### Document handoff (the mechanism behind the CI losses, round 3)
 *
 * The scenario walks through THREE documents: the fixture document
 * (intro_start before the collector), the entry document (this goto,
 * intro_start captured), and the walk document — `completeOnboardingToScoring`
 * starts with `page.goto("/")`, which inherits the dedup key through
 * sessionStorage and therefore stays silent on its intro mount BY
 * DESIGN. If the entry document's tracker is not ready when the walk's
 * goto destroys it, intro_start dies with that document's pending queue
 * and no later document can re-emit it. The CI signature of run
 * 49658461409: the remaining 13 events arrive in one flush,
 * trackerReadyAt=7214, script.js aborted once per replaced document.
 *
 * Hence the two invariants this module enforces:
 * 1. the entry document actually replaced the fixture document (the
 *    sampler token exists in the new document and, when an earlier token
 *    was observable, differs from it);
 * 2. intro_start is CAPTURED while the entry document is alive — one
 *    `waitForEvent` at the contract length (60 s, aligned with the
 *    pending TTL and the scenario budget), awaited before the Given
 *    resolves.
 *
 * A shorter poll would re-enter and abort a tracker load in flight (the
 * removed round-2 15 s loop). "Not replaced" is a harness anomaly to fail
 * on with diagnostics, not to retry over.
 */

export interface TelemetryEntryOptions {
  /** Budget for the sampler token of the entry document to appear. */
  documentReplaceTimeoutMs?: number;
  /** Sleep between sampler token probes. */
  documentPollMs?: number;
  /** Budget for capturing intro_start under the collector (contract 60 s). */
  captureTimeoutMs?: number;
  /**
   * Wizard mount probe (same contract as `helpers/onboarding.ts`
   * `isOnboardingShown`). Injected rather than imported: the onboarding
   * helper pulls the Playwright page-object barrel, which the node unit
   * contour cannot resolve.
   */
  isOnboardingShown: (page: Page) => Promise<boolean>;
}

/**
 * Document-replacement predicate. In the live flow the fixture document
 * predates the collector (`addInitScript` had not run there), so its
 * sampler token is `null`: the proof is then that the entry document
 * carries a non-null token at all. When a token WAS observable before the
 * restart (collector installed earlier), the token must change. `before`
 * is kept in the diagnostics either way.
 */
export function documentReplaced(
  before: string | null,
  after: string | null,
): boolean {
  return after !== null && after !== before;
}

const sleep = (ms: number): Promise<void> =>
  new Promise((resolve) => setTimeout(resolve, ms));

/**
 * Re-enters `/onboarding` under the installed collector and waits for
 * the intro_start capture. Resolves only after BOTH the document
 * replacement proof and `collector.waitForEvent("onboarding_intro_start")`
 * resolved; a failure carries `pageDiagnostics` in its message.
 */
export async function enterOnboardingUnderCollector(
  page: Page,
  collector: UmamiEventCollector,
  options: TelemetryEntryOptions,
): Promise<void> {
  const {
    documentReplaceTimeoutMs = 10_000,
    documentPollMs = 50,
    captureTimeoutMs = 60_000,
    isOnboardingShown,
  } = options;

  const before = await samplerDocId(page);
  await page.evaluate(() =>
    window.sessionStorage.removeItem("umami_last_start_step"),
  );
  await page.goto("/onboarding", { waitUntil: "domcontentloaded" });
  // The goto returns at domcontentloaded, before the WASM boot: wait for
  // the wizard mount so the next Given's tracker probe (script tag
  // injected at boot) and the intro_start emission both happen after the
  // interception is in place.
  const wizardShown = await isOnboardingShown(page);
  expect(
    wizardShown,
    "onboarding wizard must be shown after the collector restart",
  ).toBe(true);

  let after = await samplerDocId(page);
  const deadline = Date.now() + documentReplaceTimeoutMs;
  while (!documentReplaced(before, after) && Date.now() < deadline) {
    await sleep(documentPollMs);
    after = await samplerDocId(page);
  }
  if (!documentReplaced(before, after)) {
    const diagnostics = await pageDiagnostics(page, collector).catch(
      () => null,
    );
    throw new Error(
      `документ онбординга не заменён после входа под коллектором: sampler docId до=${before ?? "null"}, после=${after ?? "null"}` +
        (diagnostics ? `; ${formatUmamiDiagnostics(diagnostics)}` : ""),
    );
  }

  try {
    await collector.waitForEvent("onboarding_intro_start", {
      timeoutMs: captureTimeoutMs,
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
}
