import { spawnSync } from "node:child_process";
import { dirname, join } from "node:path";

import { posix, readText } from "./source-tree.ts";

export const CLI = "end2end/scripts/shots.ts";
export const SCENARIO_DIR = "end2end/shots/scenarios";
const PRESET_DIR = "end2end/shots/presets";
const IMPORT_RE = /(?:\bfrom\s+|\bimport\s+)["']([^"']+)["']/g;
const BARREL_LEAVES = new Set([
  `${SCENARIO_DIR}/index.ts`,
  `${PRESET_DIR}/index.ts`,
  `${PRESET_DIR}/registry.ts`,
]);
// Fallback copy of SHARED_INPUTS from scripts/_store_screenshots_import_closure.py,
// used when that file is not under the tree being digested (fixtures).
// inventory.generated.ts is deliberately absent here and in importClosure:
// it is a pure projection of inventory.toml (a carrier) through
// gen-inventory.ts (a python-side start), so counting it only forced
// recaptures on regenerations (uwuwu#3134, spike #3077).
const SHARED_FALLBACK = [
  "inventory-toml.ts",
  "inventory-toml-values.ts",
  "inventory-toml-serialize.ts",
  "frames.ts",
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
  "preflight.ts",
].map((name) => `end2end/shots/${name}`);
/** Shared harness starts, read from the store contract when it is present. */
const INVENTORY_TOML = "end2end/documentation/inventory.toml";

/** Shared harness starts, read from the store contract when it is present. */
export async function sharedInputs(root: string): Promise<string[]> {
  const text = await readText(
    root,
    "scripts/_store_screenshots_import_closure.py",
  );
  const block = text?.match(/SHARED_INPUTS[^=]*=\s*\(([^)]*)\)/)?.[1];
  if (!block) return SHARED_FALLBACK;
  const names = [...block.matchAll(/["']([^"']+)["']/g)].map((m) => m[1]!);
  const base = names.length > 0 ? names : SHARED_FALLBACK;
  return base.includes(INVENTORY_TOML) ? base : [...base, INVENTORY_TOML];
}

/** Brace-matched descriptor block of one scenario in the generated descriptors text. */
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

export async function presetRelpath(
  root: string,
  scenario: string,
): Promise<string | null> {
  const text = await readText(root, "end2end/shots/inventory.generated.ts");
  if (text === null) return null;
  const block = descriptorBlock(text, scenario);
  const preset = block?.match(/["']?preset["']?\s*:\s*["']([^"']+)["']/)?.[1];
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
export async function importClosure(
  root: string,
  starts: readonly string[],
): Promise<Set<string>> {
  const seen = new Set<string>();
  const stack = [...starts];
  while (stack.length > 0) {
    const rel = stack.pop()!;
    if (
      seen.has(rel) ||
      rel.endsWith(".test.ts") ||
      rel === "end2end/shots/inventory.generated.ts"
    )
      continue;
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
