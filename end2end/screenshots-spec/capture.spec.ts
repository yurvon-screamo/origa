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

import {
  TRAILBASE_BASE_URL,
  defaultRunDir,
  expectedCdnBaseUrl,
} from "../shots/config.ts";
import { createExaminerFromEnv } from "../shots/examiner/examine.ts";
import { runScenarioWithManifest } from "../shots/runner.ts";
import type { ViewportTag } from "../shots/viewports.ts";

const requested = (process.env.SHOT_SCENARIOS ?? "")
  .split(",")
  .map((value) => value.trim())
  .filter(Boolean);
const label = process.env.SHOT_LABEL ?? "shots";
const outDir = process.env.SHOT_OUT_DIR ?? defaultRunDir(label);
const cdnBaseUrl = expectedCdnBaseUrl();
const trailbaseUrl = process.env.SHOT_TRAILBASE_URL || TRAILBASE_BASE_URL;
const commit = process.env.SHOT_COMMIT ?? "unknown";
const locale = process.env.SHOT_LOCALE ?? "";
const baseUrl = process.env.SHOT_BASE_URL ?? "";
const viewports = (process.env.SHOT_VIEWPORTS ?? "")
  .split(",")
  .map((value) => value.trim())
  .filter(Boolean) as ViewportTag[];

/**
 * One hour stays because this is the cold-build path: a capture drives
 * login, onboarding, cold tokenizer-dictionary loads and a sync push,
 * and full chains ran past 20 minutes before the ceiling was raised
 * (commit d94cc6b66). A warm run is far shorter — the ceiling is a hang
 * guard, not a wait.
 */
const COLD_CAPTURE_TIMEOUT_MS = 3_600_000;

test.describe("screenshot scenarios", () => {
  if (requested.length === 0) {
    test.skip("SHOT_SCENARIOS is empty — nothing to capture", () => {});
    return;
  }

  for (const id of requested) {
    test(`shots: ${id}`, async ({ browser }) => {
      // Cold-build ceiling only (see COLD_CAPTURE_TIMEOUT_MS); a warm
      // capture is far shorter and never waits out this budget.
      test.setTimeout(COLD_CAPTURE_TIMEOUT_MS);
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
