/**
 * Screenshots for #808: the counter-suffix card in the onboarding scoring.
 *
 * The screen itself lives in `end2end/shots/scenarios/counter-scoring.ts`
 * — this file is the Playwright entry point for it. The preset seeds one
 * new counter card, so the scoring queue opens on it; `SHOT_COUNTER_VARIANT=before`
 * captures the earlier build (served on another port through SHOT_BASE_URL).
 * `SHOT_LABEL` is only the capture run label.
 *
 * Run: bunx playwright test screenshots-spec/counter-scoring.spec.ts -c playwright.screenshots.config.ts
 * Env: SHOT_COUNTER_VARIANT=after|before, SHOT_OUT_DIR=/tmp/opencode/screens-808
 */
import { test } from "@playwright/test";

import { defaultRunDir, expectedCdnBaseUrl } from "../shots/config.ts";
import { runScenarioWithManifest } from "../shots/runner.ts";

test("counter scoring card screenshots", async ({ browser }) => {
  test.setTimeout(1_200_000);
  await runScenarioWithManifest(browser, "counter-scoring", {
    outDir: process.env.SHOT_OUT_DIR ?? defaultRunDir("counter-scoring"),
    label: "counter-scoring",
    cdnBaseUrl: expectedCdnBaseUrl(),
    commit: process.env.SHOT_COMMIT ?? "unknown",
    baseURL: process.env.SHOT_BASE_URL || undefined,
  });
});
