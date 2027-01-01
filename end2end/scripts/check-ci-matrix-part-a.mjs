// Part of `check-ci-matrix.mjs`, extracted without behavior change (uwuwu#3493).
import { spawnSync } from "node:child_process";
import { readdir, readFile } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";

export const END2END_ROOT = path.dirname(
  path.dirname(fileURLToPath(import.meta.url)),
);

export const REPO_ROOT = path.dirname(END2END_ROOT);

export const CI_YML_PATH = path.join(
  REPO_ROOT,
  ".github",
  "workflows",
  "ci.yml",
);

export const FEATURES_DIR = path.join(END2END_ROOT, "bdd", "features");

export const PW_CLI = path.join(
  "node_modules",
  "@playwright",
  "test",
  "cli.js",
);

export const violations = [];

export const fail = (message) => violations.push(message);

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

export const bddPkg = JSON.parse(
  await readFile(
    path.join(END2END_ROOT, "node_modules", "playwright-bdd", "package.json"),
    "utf8",
  ),
);

export const bddGenEntry = path.join(
  END2END_ROOT,
  "node_modules",
  "playwright-bdd",
  bddPkg.bin.bddgen.replace(/^\.\//, ""),
);

export const gen = spawnSync("node", [bddGenEntry], {
  cwd: END2END_ROOT,
  encoding: "utf8",
});

export function listScenarioKeys(pattern) {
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
