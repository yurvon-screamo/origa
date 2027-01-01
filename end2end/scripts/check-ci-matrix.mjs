#!/usr/bin/env node
/**
 * CI e2e-matrix guard: every BDD scenario must run in the CI matrix
 * exactly once.
 *
 * How it works:
 * 1. Regenerates `.features-gen/` via bddgen (guards against stale
 *    generated specs drifting from `.feature` files).
 * 2. Parses the scenario inventory from `bdd/features/*.feature`.
 * 3. Parses the grep patterns of the `e2e` job matrix from
 *    `.github/workflows/ci.yml` (structural validation: matrix groups
 *    must match case labels, every case arm must carry a `--grep`).
 * 4. For every group runs `playwright test --project=bdd --list
 *    --reporter=json --grep <pattern>` (no browser, no webServer,
 *    no globalSetup — listing only).
 * 5. Asserts the invariant: each scenario is matched by EXACTLY one
 *    group. Reports dead (unmatched) and duplicated scenarios.
 *
 * Guarantee boundaries (IMPORTANT):
 * - This guard catches grep-level holes only: scenarios that never run
 *   in CI or run in several groups. It was born from a real incident:
 *   the `Фразы$` anchor silently excluded the whole phrases.feature.
 * - Semantic duplicates (two scenarios inside the SAME group testing
 *   the same behaviour) are OUT OF SCOPE — they are caught by review.
 *
 * Expected output on success: per-group counts, total, exit 0.
 */

import { spawnSync } from "node:child_process";
import { readdir, readFile } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";
import {
  END2END_ROOT,
  REPO_ROOT,
  CI_YML_PATH,
  FEATURES_DIR,
  PW_CLI,
  violations,
  fail,
  KNOWN_FIXME,
  bddPkg,
  bddGenEntry,
  gen,
  listScenarioKeys,
} from "./check-ci-matrix-part-a.mjs";
import {
  featureFiles,
  expected,
  actualFixme,
  ciYml,
  matrixBlock,
  matrixGroups,
  caseBlock,
  caseLabels,
  armBlocks,
  groupPatterns,
  matchedBy,
  groupSizes,
  width,
} from "./check-ci-matrix-part-b.mjs";
import { labelSet } from "./check-ci-matrix-part-c.mjs";
import {
  collectScenarioInventory,
  validateMatrixStructure,
} from "./check-ci-matrix-part-d.mjs";
import {
  checkMatrixInvariants,
  listGroupMatches,
} from "./check-ci-matrix-part-e.mjs";

// Known @fixme scenarios (review follow-up: a fixme without a reminder
// mechanism silently rots). Adding a new @fixme requires an explicit entry
// here; removing a fixme requires removing its entry — the guard fails
// loudly either way. Keep entries coupled to their tracking issues.

// ---------------------------------------------------------------------------
// 1. Fresh bddgen output (guards against stale .features-gen)
// ---------------------------------------------------------------------------

if (gen.status !== 0) {
  console.error(gen.stdout);
  console.error(gen.stderr);
  console.error("FAIL: bddgen exited non-zero — cannot verify a stale matrix.");
  process.exit(1);
}

// ---------------------------------------------------------------------------
// 2. Scenario inventory from .feature files
// ---------------------------------------------------------------------------

await collectScenarioInventory(featureFiles, expected, actualFixme);
validateMatrixStructure(
  matrixGroups,
  caseLabels,
  armBlocks,
  groupPatterns,
  labelSet,
);
listGroupMatches(groupPatterns, matchedBy, groupSizes);
checkMatrixInvariants(expected, matchedBy, actualFixme);

// Report

for (const [group, size] of groupSizes)
  console.log(`  ${group.padEnd(width)} : ${size} scenarios`);
console.log(
  `  total: ${[...matchedBy.keys()].length} / ${expected.size} expected`,
);

if (violations.length > 0) {
  console.error(
    `\nCI matrix guard FAILED (${violations.length} violation(s)):`,
  );
  for (const v of violations) console.error(`  - ${v}`);
  process.exit(1);
}
console.log("\nCI matrix guard OK: every scenario runs exactly once.");
