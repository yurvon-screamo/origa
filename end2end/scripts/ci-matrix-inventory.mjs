/**
 * Scenario inventory of the CI matrix guard: the `@fixme` allowlist
 * and the expected scenario set read from `bdd/features/*.feature`.
 */
import { readFile } from "node:fs/promises";
import path from "node:path";

// Known @fixme scenarios (review follow-up: a fixme without a reminder
// mechanism silently rots). Adding a new @fixme requires an explicit entry
// here; removing a fixme requires removing its entry — the guard fails
// loudly either way. Keep entries coupled to their tracking issues.
export const KNOWN_FIXME = new Set([
  // n1_stress.feature / «Синхронизация тяжёлого пользователя между
  // устройствами»: a fresh device restoring the full-corpus (~11k cards)
  // record ends up in the onboarding wizard with a locally seeded user
  // missing the __onboarding_completed__ sentinel. Reproduced on a clean
  // release/static stack (no dev tooling); a light N5 user restores
  // cleanly — suspected partial/failed IndexedDB local.save of the
  // multi-MB row. Tracked in #492.
  "n1_stress.feature|Синхронизация тяжёлого пользователя между устройствами",
]);

/**
 * Reads the scenario inventory: every `Сценарий:` title keyed by its
 * feature file, plus the `@fixme`-tagged subset. Tag lines carry over
 * to the following scenario.
 *
 * @param {string[]} featureFiles @param {string} featuresDir
 * @param {(message: string) => void} fail
 * @returns {Promise<{expected: Set<string>, actualFixme: Set<string>}>}
 */
export async function readScenarioInventory(featureFiles, featuresDir, fail) {
  const expected = new Set();
  const actualFixme = new Set();
  for (const name of featureFiles) {
    const text = await readFile(path.join(featuresDir, name), "utf8");
    // Tag lines carry over to the following scenario; @fixme marks it.
    let pendingTags = "";
    for (const line of text.split("\n")) {
      const tags = line.match(/^\s*(@\S+(?:\s+@\S+)*)\s*$/);
      if (tags) {
        pendingTags = tags[1];
        continue;
      }
      // Russian Gherkin: «Сценарий:». Scenario Outlines («Структура
      // сценария:») are NOT supported by this guard: playwright-bdd
      // titles outline examples differently, which would surface as
      // false unknown/DEAD. Fail loudly instead of lying silently.
      if (/^\s*Структура сценария:/.test(line)) {
        fail(
          `${name} uses a Scenario Outline — extend the guard inventory ` +
            `before adding outlines (example titling differs)`,
        );
        continue;
      }
      const match = line.match(/^\s*Сценарий:\s*(.+?)\s*$/);
      if (match) {
        expected.add(`${name}|${match[1]}`);
        if (pendingTags.includes("@fixme"))
          actualFixme.add(`${name}|${match[1]}`);
        pendingTags = "";
      }
    }
  }
  if (expected.size === 0) fail(`no scenarios found in ${featuresDir}`);
  return { expected, actualFixme };
}

/** The known-fixme inventory must match the tagged set exactly. */
export function checkFixmeInventory(actualFixme, fail) {
  for (const key of actualFixme)
    if (!KNOWN_FIXME.has(key))
      fail(
        `new @fixme "${key}" — track it in an issue and add to KNOWN_FIXME in this script`,
      );
  for (const key of KNOWN_FIXME)
    if (!actualFixme.has(key))
      fail(
        `KNOWN_FIXME entry "${key}" is no longer tagged @fixme — remove the entry`,
      );
}
