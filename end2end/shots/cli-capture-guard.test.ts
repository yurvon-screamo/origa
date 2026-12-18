import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdirSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";

import { defaultRunDir } from "./config.ts";

const end2endRoot = fileURLToPath(new URL("..", import.meta.url));
const cli = join(end2endRoot, "scripts/shots.ts");
const label = "cli-capture-guard-2728";

test("capture refuses a run directory holding a foreign manifest before the browser (uwuwu#2728)", () => {
  const outDir = defaultRunDir(label);
  mkdirSync(outDir, { recursive: true });
  writeFileSync(
    join(outDir, "manifest.home.json"),
    JSON.stringify({
      version: 1,
      label: "someone-elses-run",
      entries: [{ commit: "b".repeat(40) }],
    }),
    "utf-8",
  );
  try {
    const result = spawnSync(
      process.execPath,
      [cli, "capture", "--scenario", "home", "--label", label],
      {
        cwd: end2endRoot,
        encoding: "utf-8",
        timeout: 30_000,
        maxBuffer: 10 * 1024 * 1024,
      },
    );
    if (result.error) throw result.error;
    assert.equal(result.status, 1, result.stderr || "no refusal");
    assert.match(
      result.stderr,
      /уже занят чужим прогоном: метка манифеста "someone-elses-run"/,
    );
    assert.match(result.stderr, /новый --label\/--out или удалите каталог/);
    assert.match(result.stdout, /каталог прогона:/);
  } finally {
    rmSync(outDir, { recursive: true, force: true });
  }
});
