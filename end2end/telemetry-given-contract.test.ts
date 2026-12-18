import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

/**
 * Contour contract for the telemetry Given wiring (uwuwu#2594 Common 1):
 * the entry orchestration (`enterOnboardingUnderCollector`) is pinned by
 * `helpers/telemetry-entry.test.ts`, but the single call site in
 * `bdd/steps/telemetry.steps.ts` was read by no deterministic test —
 * deleting the call together with its import left unit, typecheck and
 * eslint green while silently restoring the original flake (the Given
 * would resolve right after installing the collector: no document
 * replacement proof, no intro_start capture wait). This contract reads
 * the shipped step source (precedent: `umami-oauth-click-contract.test.ts`)
 * and checks the Given body wires the helper after the collector.
 */
const stepsSource = readFileSync(
  new URL("./bdd/steps/telemetry.steps.ts", import.meta.url),
  "utf8",
);

const GIVEN_MARKER =
  'Given("перехват запросов аналитики Umami", async ({ page }) => {';

/** The brace-balanced body of the telemetry interception Given. */
function givenBlock(): string {
  const at = stepsSource.indexOf(GIVEN_MARKER);
  assert.ok(at >= 0, "the telemetry interception Given went missing");
  const bodyStart = at + GIVEN_MARKER.length;
  // The marker ends with the opening brace of the handler body; balance
  // braces from there so object literals inside the body do not end it.
  let depth = 0;
  let end = -1;
  for (let i = bodyStart - 1; i < stepsSource.length; i++) {
    const ch = stepsSource[i];
    if (ch === "{") depth++;
    if (ch === "}") {
      depth--;
      if (depth === 0) {
        end = i;
        break;
      }
    }
  }
  assert.ok(
    end > bodyStart,
    "the telemetry interception Given body is unterminated",
  );
  return stepsSource.slice(bodyStart, end);
}

test("telemetry Given wires enterOnboardingUnderCollector after collectUmamiEvents", () => {
  const block = givenBlock();
  const collectAt = block.indexOf(
    "umamiCollector = await collectUmamiEvents(page)",
  );
  assert.ok(
    collectAt >= 0,
    "the Given must assign the collector to umamiCollector",
  );
  const entry = block.match(
    /await enterOnboardingUnderCollector\(\s*page,\s*umamiCollector,\s*\{\s*isOnboardingShown,?\s*\}\s*\)/,
  );
  assert.ok(
    entry,
    "the Given must call enterOnboardingUnderCollector(page, umamiCollector, { isOnboardingShown })",
  );
  assert.ok(
    collectAt < (entry?.index ?? -1),
    "the collector must be installed before the entry helper runs",
  );
});

test("telemetry steps import the entry helper", () => {
  assert.match(
    stepsSource,
    /import\s*\{\s*enterOnboardingUnderCollector\s*\}\s*from\s*"\.\.\/\.\.\/helpers\/telemetry-entry"/,
    "the step file must import enterOnboardingUnderCollector",
  );
});
