import { readFile } from "node:fs/promises";
import { dirname, join } from "node:path";

import type { CoverageRow } from "./coverage-types.ts";
import {
  CLI,
  SCENARIO_DIR,
  importClosure,
  presetRelpath,
  sharedInputs,
  versionedFiles,
} from "./source-closure.ts";
import { markersForRow, screenTokens } from "./source-scope.ts";
import {
  JUNK_DIRS,
  NON_VISUAL_SUFFIX,
  isTestClass,
  posix,
  readText,
  walk,
} from "./source-tree.ts";

const NON_VISUAL = [
  "origa_ui/tests/",
  "origa_ui/test-fixtures/",
  "origa_ui/AGENTS.md",
  "origa_ui/crontab",
  "origa_ui/Dockerfile",
  "origa_ui/.gitignore",
  "origa_ui/.dockerignore",
  "origa_ui/.stylelintrc.json",
  "origa_ui/build_config.rs",
];

function isPlatformInput(rel: string): boolean {
  if (NON_VISUAL_SUFFIX.some((suffix) => rel.endsWith(suffix))) return false;
  if (rel.startsWith("origa_ui/") && !rel.startsWith("origa_ui/src/")) {
    if (NON_VISUAL.some((prefix) => rel.startsWith(prefix))) return false;
    const second = rel.split("/")[1] ?? "";
    return !JUNK_DIRS.has(second);
  }
  if (rel.startsWith("origa/")) {
    if (rel.startsWith("origa/tests/")) return false;
    // Core test modules compile under `#[cfg(test)]` only (dep-info of the
    // wasm32 `origa` build lists none of them), so they cannot move pixels.
    if (rel.startsWith("origa/src/test_support")) return false;
    return !rel.startsWith("origa/src/") || !rel.includes("/tests/");
  }
  return false;
}

/**
 * Carrier files of one inventory row, as sorted root-relative paths.
 * Channels: source token, screen markers + screen names, directory trees
 * of the found files, shared visual roots, platform visual inputs and
 * the harness closure (store starts + CLI + scenario + preset).
 */
async function tokenCarriers(
  root: string,
  row: CoverageRow,
  carriers: Set<string>,
): Promise<void> {
  const srcFiles = (await walk(root, "origa_ui/src")).filter(
    (rel) => rel.endsWith(".rs") && !isTestClass(rel),
  );
  const scenarioText = row.scenario
    ? ((await readText(root, `${SCENARIO_DIR}/${row.scenario}.ts`)) ?? "")
    : "";
  const tokens = [
    row.source,
    ...markersForRow(row, scenarioText),
    ...screenTokens(row),
  ].filter((token) => token !== "");
  const needles = tokens.map((token) => Buffer.from(token, "utf-8"));
  const tokenFiles: string[] = [];
  for (const rel of srcFiles) {
    const bytes = await readFile(join(root, rel)).catch(() => null);
    if (bytes === null) continue;
    if (needles.some((needle) => bytes.includes(needle))) {
      tokenFiles.push(rel);
      carriers.add(rel);
    }
  }
  for (const rel of tokenFiles) {
    for (const child of await walk(root, posix(dirname(rel)))) {
      if (!isTestClass(child)) carriers.add(child);
    }
  }
}

async function platformCarriers(
  root: string,
  carriers: Set<string>,
): Promise<void> {
  for (const dir of [
    "origa_ui/src/ui_components",
    "origa_ui/src/pages/shared",
  ]) {
    for (const rel of await walk(root, dir)) {
      if (!isTestClass(rel)) carriers.add(rel);
    }
  }
  for (const rel of await walk(root, "origa_ui")) {
    if (isPlatformInput(rel)) carriers.add(rel);
  }
  for (const rel of await walk(root, "origa")) {
    if (isPlatformInput(rel)) carriers.add(rel);
  }
}

async function harnessCarriers(
  root: string,
  row: CoverageRow,
  carriers: Set<string>,
): Promise<void> {
  const starts = new Set<string>(await sharedInputs(root));
  starts.add(CLI);
  if (row.scenario) {
    starts.add(`${SCENARIO_DIR}/${row.scenario}.ts`);
    const preset = await presetRelpath(root, row.scenario);
    if (preset !== null) starts.add(preset);
  }
  for (const rel of await importClosure(root, [...starts])) {
    if (!rel.endsWith(".test.ts")) carriers.add(rel);
  }
}

export async function rowCarriers(
  root: string,
  row: CoverageRow,
): Promise<string[]> {
  const carriers = new Set<string>();
  await tokenCarriers(root, row, carriers);
  await platformCarriers(root, carriers);
  await harnessCarriers(root, row, carriers);
  const versioned = versionedFiles(root);
  const kept =
    versioned === null
      ? [...carriers]
      : [...carriers].filter((rel) => versioned.has(rel));
  return kept.sort();
}
