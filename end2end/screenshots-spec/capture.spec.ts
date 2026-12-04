/**
 * The screenshot driver.
 *
 * One generic spec captures every requested scenario — the scenarios
 * themselves live in `end2end/shots/`, so a new screen is a new entry in
 * the catalog, not a new spec file with its own copy of the login flow.
 *
 * Run through the CLI (`npm run shots -- capture --scenario <id>`), which
 * sets the environment below and starts this file directly.
 */
import { test } from "@playwright/test";

import { TRAILBASE_BASE_URL, expectedCdnBaseUrl } from "../shots/config.ts";
import { createExaminerFromEnv } from "../shots/examiner/examine.ts";
import { runScenarioWithManifest } from "../shots/runner.ts";
import type { ViewportTag } from "../shots/viewports.ts";

const requested = (process.env.SHOT_SCENARIOS ?? "")
  .split(",")
  .map((value) => value.trim())
  .filter(Boolean);
const outDir = process.env.SHOT_OUT_DIR ?? "/tmp/opencode/shots";
const label = process.env.SHOT_LABEL ?? "shots";
const cdnBaseUrl = expectedCdnBaseUrl();
const trailbaseUrl = process.env.SHOT_TRAILBASE_URL || TRAILBASE_BASE_URL;
const commit = process.env.SHOT_COMMIT ?? "unknown";
const locale = process.env.SHOT_LOCALE ?? "";
const baseUrl = process.env.SHOT_BASE_URL ?? "";
const viewports = (process.env.SHOT_VIEWPORTS ?? "")
  .split(",")
  .map((value) => value.trim())
  .filter(Boolean) as ViewportTag[];

test.describe("screenshot scenarios", () => {
  if (requested.length === 0) {
    test.skip("SHOT_SCENARIOS is empty — nothing to capture", () => {});
    return;
  }

  for (const id of requested) {
    test(`shots: ${id}`, async ({ browser }) => {
      // A capture drives the whole app: login, onboarding, navigation,
      // cold tokenizer-dictionary loads from the CDN, and — for the
      // quick-add proof chain — deck-grid sampling plus the in-flight
      // sync push it waits out. Observed full chains run well past the
      // old 20-minute budget on this machine, so every capture scenario
      // gets one generous ceiling instead of per-scenario tuning.
      test.setTimeout(3_600_000);
      const examiner = await createExaminerFromEnv(process.env, outDir);
      await runScenarioWithManifest(browser, id, {
        outDir,
        label,
        cdnBaseUrl,
        trailbaseUrl,
        commit,
        viewports: viewports.length > 0 ? viewports : undefined,
        locale: locale || undefined,
        baseURL: baseUrl || undefined,
        examiner: examiner ?? undefined,
      });
    });
  }
});
