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
  checkFixmeInventory,
  readScenarioInventory,
} from "./ci-matrix-inventory.mjs";
import { parseMatrix } from "./ci-matrix-parse.mjs";

const END2END_ROOT = path.dirname(path.dirname(fileURLToPath(import.meta.url)));
const REPO_ROOT = path.dirname(END2END_ROOT);
const CI_YML_PATH = path.join(REPO_ROOT, ".github", "workflows", "ci.yml");
const FEATURES_DIR = path.join(END2END_ROOT, "bdd", "features");
const PW_CLI = path.join("node_modules", "@playwright", "test", "cli.js");

const violations = [];
const fail = (message) => violations.push(message);

// ---------------------------------------------------------------------------
// 1. Fresh bddgen output (guards against stale .features-gen)
// ---------------------------------------------------------------------------
const bddPkg = JSON.parse(
  await readFile(
    path.join(END2END_ROOT, "node_modules", "playwright-bdd", "package.json"),
    "utf8",
  ),
);
const bddGenEntry = path.join(
  END2END_ROOT,
  "node_modules",
  "playwright-bdd",
  bddPkg.bin.bddgen.replace(/^\.\//, ""),
);
const gen = spawnSync("node", [bddGenEntry], {
  cwd: END2END_ROOT,
  encoding: "utf8",
});
if (gen.status !== 0) {
  console.error(gen.stdout);
  console.error(gen.stderr);
  console.error("FAIL: bddgen exited non-zero — cannot verify a stale matrix.");
  process.exit(1);
}

// ---------------------------------------------------------------------------
// 2. Scenario inventory from .feature files
// ---------------------------------------------------------------------------
const featureFiles = (await readdir(FEATURES_DIR))
  .filter((name) => name.endsWith(".feature"))
  .sort();

const { expected, actualFixme } = await readScenarioInventory(
  featureFiles,
  FEATURES_DIR,
  fail,
);

// ---------------------------------------------------------------------------
// 3. Matrix groups and grep patterns from ci.yml
// ---------------------------------------------------------------------------
const ciYml = await readFile(CI_YML_PATH, "utf8");
const { groupPatterns } = parseMatrix(ciYml, fail);

// ---------------------------------------------------------------------------
// 4. Listing per group
// ---------------------------------------------------------------------------
/** @param {string} pattern @returns {Set<string>} `${featureFile}|${scenario}` keys */
function listScenarioKeys(pattern) {
  const result = spawnSync(
    "node",
    [
      PW_CLI,
      "test",
      "--project=bdd",
      "--list",
      "--reporter=json",
      `--grep=${pattern}`,
    ],
    { cwd: END2END_ROOT, encoding: "utf8", maxBuffer: 128 * 1024 * 1024 },
  );
  if (result.status !== 0) {
    console.error(result.stdout);
    console.error(result.stderr);
    fail(`playwright --list failed for pattern: ${pattern}`);
    return new Set();
  }
  // The JSON report is pretty-printed starting with "{" on its own line;
  // Playwright's dotenv tip ("{ debug: true }") contains braces inline,
  // so anchor on a line consisting of exactly "{".
  const jsonMatch = result.stdout.match(/^\{$/m);
  if (!jsonMatch || jsonMatch.index === undefined) {
    fail(`playwright --list produced no JSON for pattern: ${pattern}`);
    return new Set();
  }
  let data;
  try {
    data = JSON.parse(result.stdout.slice(jsonMatch.index));
  } catch (error) {
    fail(
      `playwright --list produced unparseable JSON for pattern "${pattern}": ` +
        error.message,
    );
    return new Set();
  }
  const keys = new Set();
  for (const top of data.suites ?? []) {
    const featureFile = path
      .basename(String(top.title ?? top.file ?? ""))
      .replace(/\.spec\.js$/, "");
    for (const suite of [top, ...(top.suites ?? [])]) {
      for (const spec of suite.specs ?? [])
        keys.add(`${featureFile}|${spec.title}`);
    }
  }
  return keys;
}

const matchedBy = new Map(); // key -> [groups]
const groupSizes = [];
for (const [group, pattern] of groupPatterns) {
  const keys = listScenarioKeys(pattern);
  groupSizes.push([group, keys.size]);
  for (const key of keys) {
    const owners = matchedBy.get(key) ?? [];
    owners.push(group);
    matchedBy.set(key, owners);
  }
}

// ---------------------------------------------------------------------------
// 5. Invariants
// ---------------------------------------------------------------------------
for (const [key, owners] of matchedBy) {
  if (!expected.has(key)) {
    fail(
      `group(s) ${owners.join(", ")} match an unknown scenario "${key}" — ` +
        `stale .features-gen or renamed scenario?`,
    );
  } else if (owners.length > 1) {
    fail(
      `scenario "${key}" runs in ${owners.length} groups: ${owners.join(", ")}`,
    );
  }
}
for (const key of expected) {
  if (!matchedBy.has(key)) fail(`DEAD scenario — no CI group runs "${key}"`);
}

checkFixmeInventory(actualFixme, fail);

// Report
const width = Math.max(...groupSizes.map(([name]) => name.length), 5);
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
