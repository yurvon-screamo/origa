// Scenario inventory + matrix structure validation, extracted without behavior change (uwuwu#3493).
import { readFile } from "node:fs/promises";
import path from "node:path";
import { FEATURES_DIR, fail } from "./check-ci-matrix-part-a.mjs";

/** Collects expected scenario keys (and @fixme set) from .feature files. */
export async function collectScenarioInventory(
  featureFiles,
  expected,
  actualFixme,
) {
  for (const name of featureFiles) {
    const text = await readFile(path.join(FEATURES_DIR, name), "utf8");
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
  if (expected.size === 0) fail(`no scenarios found in ${FEATURES_DIR}`);
}

/** Validates matrix groups / case arms / grep patterns from ci.yml. */
export function validateMatrixStructure(
  matrixGroups,
  caseLabels,
  armBlocks,
  groupPatterns,
  labelSet,
) {
  if (matrixGroups.length === 0)
    fail(
      "could not parse `matrix.group` entries from ci.yml (unexpected format)",
    );

  if (caseLabels.length === 0)
    fail(
      'could not parse `case "${{ matrix.group }}"` arms from ci.yml (unexpected format)',
    );

  // Per-arm extraction (not two parallel arrays): a grep is attributed to
  // the arm block it lives in, so two greps in one arm and none in another
  // produce an explicit "arm without grep" violation instead of silently
  // shifting the group mapping.

  for (let i = 0; i + 1 < armBlocks.length; i += 2) {
    const label = armBlocks[i];
    const greps = [...armBlocks[i + 1].matchAll(/--grep "([^"]+)"/g)].map(
      (m) => m[1],
    );
    if (greps.length !== 1) {
      fail(
        `case arm "${label}" must carry exactly one --grep, found ${greps.length}`,
      );
      continue;
    }
    groupPatterns.set(label, greps[0]);
  }

  // Structural validation: every arm must bind to a declared group and own a grep.

  for (const group of matrixGroups)
    if (!labelSet.has(group))
      fail(`matrix group "${group}" has no case arm in ci.yml`);
  for (const label of caseLabels)
    if (!matrixGroups.includes(label))
      fail(`case arm "${label}" is not a declared matrix group in ci.yml`);

  for (const [label, pattern] of groupPatterns) {
    try {
      new RegExp(pattern);
    } catch (error) {
      fail(`group "${label}" has an invalid --grep regex: ${error.message}`);
    }
  }

  // ---------------------------------------------------------------------------
}
