/**
 * Lesson screenshots for #528: the acquaintance slide and the answer side
 * of the lesson body with the word example.
 *
 * The screen itself lives in `end2end/shots/scenarios/lesson-example.ts` —
 * this file is the Playwright entry point for it.
 */
import { test } from "@playwright/test";

import { defaultRunDir, expectedCdnBaseUrl } from "../shots/config.ts";
import { runScenarioWithManifest } from "../shots/runner.ts";

test("lesson example screenshots", async ({ browser }) => {
  test.setTimeout(600_000);
  await runScenarioWithManifest(browser, "lesson-example", {
    outDir: process.env.SHOT_OUT_DIR ?? defaultRunDir("lesson-example"),
    label: "lesson-example",
    cdnBaseUrl: expectedCdnBaseUrl(),
    commit: process.env.SHOT_COMMIT ?? "unknown",
  });
});
