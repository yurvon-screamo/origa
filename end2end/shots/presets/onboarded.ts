import {
  completeOnboardingToScoring,
  isOnboardingShown,
} from "../../helpers/onboarding.ts";
import type { PresetContext } from "./index.ts";

/**
 * Cold-import ceiling only. The scoring step is the observable end of
 * the import; this bounds a start that neither shows it nor dies. An
 * earlier 10-minute budget was too short for a fresh debug-WASM
 * worktree (commit 54d0c67a3), so 30 minutes stays with that headroom.
 * A release build reaches scoring in seconds — CI does not run presets.
 */
const COLD_N4_SCORING_TIMEOUT_MS = 1_800_000;

/**
 * A profile with the whole N4 corpus imported and every card marked as
 * known.
 *
 * The corpus gives the screens real content (counters, insights, a due
 * queue) instead of empty states.
 */
export async function onboarded(context: PresetContext): Promise<void> {
  if (!(await isOnboardingShown(context.page))) return;

  // The N4 import creates ~2500 cards; the scoring step itself is the
  // end sign, the ceiling is only for a hung cold import (see the
  // constant above; import slowness is a known issue, PR #922).
  await completeOnboardingToScoring(context.page, {
    level: "N4",
    scoringReadyTimeout: COLD_N4_SCORING_TIMEOUT_MS,
  });

  const markAll = context.page.getByTestId("onboarding-mark-all-known");
  if (await markAll.isVisible({ timeout: 10_000 }).catch(() => false)) {
    await markAll.click();
    await context.page
      .getByTestId("onboarding-confirm-ok")
      .click({ timeout: 10_000 })
      .catch(() => undefined);
  }
  await context.page
    .getByTestId("scoring-step-complete")
    .waitFor({ state: "visible", timeout: 120_000 });

  const { OnboardingPage } = await import("../../pages/onboarding.page.ts");
  await new OnboardingPage(context.page).clickFinish();
  await context.page.waitForURL(/\/home$/, { timeout: 300_000 });
}
