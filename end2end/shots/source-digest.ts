import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { readdir, readFile } from "node:fs/promises";
import { dirname, join } from "node:path";

import { matchesScreen } from "./coverage-checks.ts";
import type { CoverageRow } from "./coverage-types.ts";
import { sha256Hex } from "./manifest.ts";
import { DEFAULT_VIEWPORTS, type ViewportTag } from "./viewports.ts";

/**
 * Forced recapture of canonical frames carrying a named viewport tag
 * outside the desktop+mobile pair (uwuwu#2501).
 *
 * A frame in scope carries the digest of its row carriers in the
 * `origa-proof` stamp. The delivery gate recomputes the digest from the
 * current tree and goes red naming the row until the frame is recaptured
 * with the shots tool. The stamp lives inside the PNG, so it survives the
 * frame rename of the documentation migration (uwuwu#1844); the store
 * gate cuts the proof chunk out of its pixel digest, so this field does
 * not move that contour.
 *
 * The guarantee is executor attestation in the ADR-100 sense: the gate
 * catches a forgotten recapture, it does not prove a live capture against
 * a formally stamped digest.
 */

const CLI = "end2end/scripts/shots.ts";
const SCENARIO_DIR = "end2end/shots/scenarios";
const PRESET_DIR = "end2end/shots/presets";
const BARREL_LEAVES = new Set([
  `${SCENARIO_DIR}/index.ts`,
  `${PRESET_DIR}/index.ts`,
  `${PRESET_DIR}/registry.ts`,
]);
// Fallback copy of SHARED_INPUTS from scripts/_store_screenshots_contract.py,
// used when that file is not under the tree being digested (fixtures).
const SHARED_FALLBACK = [
  "catalog.ts",
  "scenario.ts",
  "types.ts",
  "pin.ts",
  "viewports.ts",
  "config.ts",
  "bundle.ts",
  "capture.ts",
  "capture-selective.ts",
  "proof.ts",
  "runner.ts",
  "session.ts",
  "seed.ts",
  "manifest.ts",
  "registry.ts",
  "preflight.ts",
  "index.ts",
].map((name) => `end2end/shots/${name}`);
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
const NON_VISUAL_SUFFIX = ["_test.rs", "_tests.rs", ".md", ".sh", ".c"];
const JUNK_DIRS = new Set(["dist", "target", "node_modules", ".git"]);
const IMPORT_RE = /(?:\bfrom\s+|\bimport\s+)["']([^"']+)["']/g;

/** A frame is in scope iff its viewport is outside the default pair and its row carries that tag. */
export function frameInScope(row: CoverageRow, viewport: string): boolean {
  return (
    !(DEFAULT_VIEWPORTS as string[]).includes(viewport) &&
    (row.viewports as readonly string[]).includes(viewport)
  );
}

/** Named tags of a row that sit outside the ADR-073 pair. */
export function extraViewports(row: CoverageRow): ViewportTag[] {
  return row.viewports.filter(
    (viewport) => !(DEFAULT_VIEWPORTS as ViewportTag[]).includes(viewport),
  );
}

function screenMatches(pattern: string, screen: string): boolean {
  // matchesScreen("*", ·) is false by design (coverage-checks); the bare
  // wildcard attributes every shot of the scenario to the row instead.
  return pattern === "*" || matchesScreen(pattern, screen);
}

/** The scoped row a captured frame belongs to, or null outside the scope. */
export function scopedRowForFrame(
  rows: readonly CoverageRow[],
  scenario: string,
  screen: string,
  viewport: string,
): CoverageRow | null {
  for (const row of rows) {
    if (row.scenario !== scenario || !frameInScope(row, viewport)) continue;
    if (row.screens.some((pattern) => screenMatches(pattern, screen))) {
      return row;
    }
  }
  return null;
}

export interface ShotCall {
  readonly screen: string;
  readonly marker: string;
}

/** `sink.shot(name, { marker })` calls of a scenario source text. */
export function parseShotCalls(text: string): ShotCall[] {
  const calls: ShotCall[] = [];
  const callRe = /sink\.shot\(\s*["']([^"']+)["']\s*,\s*\{([\s\S]*?)\}\s*\)/g;
  for (const match of text.matchAll(callRe)) {
    const marker = match[2]!.match(/\bmarker:\s*["']([^"']+)["']/)?.[1];
    if (marker) calls.push({ screen: match[1]!, marker });
  }
  return calls;
}

/**
 * Marker tokens of a row: the marker of every shot whose screen the row
 * claims (prefix patterns via matchesScreen, the bare "*" via all shots).
 */
export function markersForRow(
  row: CoverageRow,
  scenarioText: string,
): string[] {
  const calls = parseShotCalls(scenarioText);
  const tokens = new Set<string>();
  for (const call of calls) {
    if (row.screens.some((pattern) => screenMatches(pattern, call.screen))) {
      tokens.add(call.marker.replace(/^css=/, ""));
    }
  }
  return [...tokens].sort();
}

/** Full screen names as auxiliary tokens; zero hits is not an error. */
function screenTokens(row: CoverageRow): string[] {
  const tokens = new Set<string>();
  for (const screen of row.screens) {
    if (screen === "*") continue;
    tokens.add(screen.endsWith("*") ? screen.slice(0, -1) : screen);
  }
  return [...tokens].filter((token) => token !== "");
}

function posix(path: string): string {
  return path.split("\\").join("/");
}

function isTestClass(rel: string): boolean {
  const segments = rel.split("/");
  return (
    segments.includes("tests") ||
    NON_VISUAL_SUFFIX.slice(0, 2).some((suffix) => rel.endsWith(suffix))
  );
}

/** Every file under a directory, as posix paths relative to the root. */
async function walk(root: string, relDir: string): Promise<string[]> {
  const found: string[] = [];
  const stack = [relDir];
  while (stack.length > 0) {
    const rel = stack.pop()!;
    let entries;
    try {
      entries = await readdir(join(root, rel), { withFileTypes: true });
    } catch {
      continue;
    }
    for (const entry of entries) {
      const child = `${rel}/${entry.name}`;
      if (entry.isDirectory()) {
        if (!JUNK_DIRS.has(entry.name)) stack.push(child);
      } else if (entry.isFile()) {
        found.push(child);
      }
    }
  }
  return found.sort();
}

async function readText(root: string, rel: string): Promise<string | null> {
  try {
    return await readFile(join(root, rel), "utf-8");
  } catch {
    return null;
  }
}

/** Shared harness starts, read from the store contract when it is present. */
export async function sharedInputs(root: string): Promise<string[]> {
  const text = await readText(root, "scripts/_store_screenshots_contract.py");
  const block = text?.match(/SHARED_INPUTS[^=]*=\s*\(([^)]*)\)/)?.[1];
  if (!block) return SHARED_FALLBACK;
  const names = [...block.matchAll(/["']([^"']+)["']/g)].map((m) => m[1]!);
  return names.length > 0 ? names : SHARED_FALLBACK;
}

/** Brace-matched descriptor block of one scenario in catalog.ts text. */
function descriptorBlock(text: string, scenario: string): string | null {
  const escaped = scenario.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  const match = text.search(
    new RegExp(
      `(?:^|\\n)\\s*(?:"${escaped}"|'${escaped}'|${escaped})\\s*:\\s*\\{`,
    ),
  );
  if (match < 0) return null;
  const start = text.indexOf("{", match);
  let depth = 0;
  let quote: string | null = null;
  for (let i = start; i < text.length; i++) {
    const char = text[i]!;
    if (quote !== null) {
      if (char === quote && text[i - 1] !== "\\") quote = null;
    } else if (char === '"' || char === "'" || char === "`") {
      quote = char;
    } else if (char === "{") {
      depth++;
    } else if (char === "}") {
      depth--;
      if (depth === 0) return text.slice(start, i + 1);
    }
  }
  return null;
}

async function presetRelpath(
  root: string,
  scenario: string,
): Promise<string | null> {
  const text = await readText(root, "end2end/shots/catalog.ts");
  if (text === null) return null;
  const block = descriptorBlock(text, scenario);
  const preset = block?.match(/\bpreset:\s*["']([^"']+)["']/)?.[1];
  return preset ? `${PRESET_DIR}/${preset}.ts` : null;
}

async function resolveImport(
  root: string,
  importer: string,
  spec: string,
): Promise<string | null> {
  if (!spec.startsWith(".")) return null;
  const dir = dirname(importer);
  const base = posix(join(dir, spec)).replace(/^\.\//, "");
  if (base === ".." || base.startsWith("../")) return null;
  const candidates = /\.(ts|tsx|js|json)$/.test(base)
    ? [base]
    : [`${base}.ts`, `${base}/index.ts`];
  for (const candidate of candidates) {
    if ((await readText(root, candidate)) !== null) return candidate;
  }
  return null;
}

/** Transitive relative-import closure; barrel leaves stay leaves. */
async function importClosure(
  root: string,
  starts: readonly string[],
): Promise<Set<string>> {
  const seen = new Set<string>();
  const stack = [...starts];
  while (stack.length > 0) {
    const rel = stack.pop()!;
    if (seen.has(rel) || rel.endsWith(".test.ts")) continue;
    const text = await readText(root, rel);
    if (text === null) continue;
    seen.add(rel);
    if (BARREL_LEAVES.has(rel)) continue;
    for (const match of text.matchAll(IMPORT_RE)) {
      const target = await resolveImport(root, rel, match[1]!);
      if (target !== null && !seen.has(target)) stack.push(target);
    }
  }
  return seen;
}

function isPlatformInput(rel: string): boolean {
  if (NON_VISUAL_SUFFIX.some((suffix) => rel.endsWith(suffix))) return false;
  if (rel.startsWith("origa_ui/") && !rel.startsWith("origa_ui/src/")) {
    if (NON_VISUAL.some((prefix) => rel.startsWith(prefix))) return false;
    const second = rel.split("/")[1] ?? "";
    return !JUNK_DIRS.has(second);
  }
  if (rel.startsWith("origa/")) {
    return !rel.startsWith("origa/tests/");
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
    for (const rel of await walk(root, dir)) carriers.add(rel);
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

/**
 * Versioned files of a git tree (tracked, staged and untracked-but-not-
 * ignored). Intersecting the carriers with this set keeps the digest a
 * function of the committed tree: ignored build artifacts staged by
 * `origa_ui/build.rs` into `public/fonts/` exist on a developer machine
 * after a trunk build and nowhere else, and hashing them would make the
 * gate disagree between environments over corpus content that is already
 * the declared remainder. Null outside a git tree (fixtures).
 */
export function versionedFiles(root: string): Set<string> | null {
  const result = spawnSync(
    "git",
    [
      "-C",
      root,
      "ls-files",
      "--cached",
      "--others",
      "--exclude-standard",
      "-z",
    ],
    { encoding: "utf-8", maxBuffer: 64 * 1024 * 1024 },
  );
  if (result.status !== 0 || !result.stdout) return null;
  return new Set(
    result.stdout
      .split("\0")
      .filter((name) => name !== "")
      .map((name) => posix(name)),
  );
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

/** Deterministic sha256 over sorted «path, file sha256» pairs. */
export async function digestFiles(
  root: string,
  relPaths: readonly string[],
): Promise<string> {
  const hash = createHash("sha256");
  for (const rel of [...relPaths].sort()) {
    const bytes = await readFile(join(root, rel)).catch(() => null);
    if (bytes === null) continue;
    hash.update(`${rel}\0${sha256Hex(bytes)}\n`);
  }
  return hash.digest("hex");
}

/** The carrier digest one row stamps into its scoped frames. */
export async function sourceDigestForRow(
  root: string,
  row: CoverageRow,
): Promise<string> {
  return digestFiles(root, await rowCarriers(root, row));
}

/**
 * Digest provider for a capture run: frames outside the scope get null,
 * scoped frames get their row digest (computed once per row).
 */
export function scopedDigestProvider(
  root: string,
  rows: readonly CoverageRow[],
  scenario: string,
  viewport: string,
): (screen: string) => Promise<string | null> {
  const cache = new Map<string, Promise<string>>();
  return async (screen: string) => {
    const row = scopedRowForFrame(rows, scenario, screen, viewport);
    if (row === null) return null;
    let pending = cache.get(row.id);
    if (pending === undefined) {
      pending = sourceDigestForRow(root, row);
      cache.set(row.id, pending);
    }
    return pending;
  };
}
