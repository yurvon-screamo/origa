import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { existsSync } from "node:fs";
import { test } from "node:test";
import { fileURLToPath } from "node:url";

import { playwrightDriverCommand } from "./driver-watch.ts";

const end2endRoot = fileURLToPath(new URL("..", import.meta.url));

test("the driver spawn form runs the Playwright CLI on this platform", () => {
  const { command, argsPrefix } = playwrightDriverCommand(end2endRoot);
  // The JS entry the form points at must be the installed one: after
  // `npm ci` the package is on disk, and a missing entry would make
  // the spawn below fail with a module error instead of a version.
  assert.equal(argsPrefix.length, 1);
  assert.ok(
    existsSync(argsPrefix[0]),
    `Playwright CLI entry missing at ${argsPrefix[0]} — run npm ci`,
  );
  assert.equal(
    command,
    process.execPath,
    "the tree root is node itself, never a .cmd shim",
  );

  const probe = spawnSync(command, [...argsPrefix, "--version"], {
    cwd: end2endRoot,
    encoding: "utf-8",
    timeout: 60_000,
  });
  assert.equal(probe.error, undefined, `spawn failed: ${probe.error}`);
  assert.equal(probe.status, 0, probe.stderr);
  assert.match(probe.stdout, /^Version \d+\.\d+\.\d+/);
});

// The one assertion the executed probe above cannot make: the prefix
// must never route through the `.bin` shim (uwuwu#2632) — the executed
// form on win32 is exactly what the shim broke.
test("the driver spawn prefix never routes through the .bin shim", () => {
  const { argsPrefix } = playwrightDriverCommand(end2endRoot);
  assert.equal(argsPrefix.length, 1);
  assert.ok(!argsPrefix[0].split(/[\\/]/).includes(".bin"));
  assert.ok(argsPrefix[0].endsWith("cli.js"));
});
