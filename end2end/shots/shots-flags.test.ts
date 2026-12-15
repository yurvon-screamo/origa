import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { test } from "node:test";

import { repoRoot } from "./config.ts";
import { assertCaptureFlags } from "../scripts/shots-flags.ts";

/** The flag guard of the shots CLI (uwuwu#2555): a flag that belongs to
 * another command must refuse loudly instead of being silently ignored —
 * `--frame` on capture would otherwise look like a selective capture that
 * never happens. */

test("capture refuses --frame in both spellings, naming drop-published", () => {
  assert.throws(
    () =>
      assertCaptureFlags(["--frame", "home--home--desktop--ru-RU"], "capture"),
    /--frame applies only to drop-published/,
  );
  assert.throws(
    () => assertCaptureFlags(["--frame=home--home--desktop--ru-RU"], "capture"),
    /--frame applies only to drop-published/,
  );
});

test("capture still refuses --run, its pre-existing foreign flag", () => {
  assert.throws(
    () => assertCaptureFlags(["--run", "/tmp/run"], "capture"),
    /--run applies only to coverage and store/,
  );
  assert.throws(
    () => assertCaptureFlags(["--run=/tmp/run"], "capture"),
    /--run applies only to coverage and store/,
  );
});

test("drop-published accepts --frame: the prologue command is the flag's home", () => {
  assert.doesNotThrow(() =>
    assertCaptureFlags(
      ["--frame", "home--home--desktop--ru-RU"],
      "drop-published",
    ),
  );
});

test("lookalike flags do not trip the guard on capture", () => {
  assert.doesNotThrow(() =>
    assertCaptureFlags(["--framework", "x", "--runner=1"], "capture"),
  );
});

test("non-capture commands are outside the guard's jurisdiction", () => {
  assert.doesNotThrow(() =>
    assertCaptureFlags(["--run", "/tmp/run"], "coverage"),
  );
  assert.doesNotThrow(() =>
    assertCaptureFlags(["--run", "/tmp/run"], undefined),
  );
});

/** CLI wiring pins (spawn, by the capture-proof-flags pattern): the unit
 * tests above pin the guard function, these pin that the CLI actually
 * calls it — removing the call in parseOptions or the drop-published
 * dispatch case must turn the suite red, not silently ignore --frame.
 * The happy-path drop itself stays a manual run: it mutates the real
 * inventory. */

function cli(...args: string[]): { status: number; output: string } {
  const result = spawnSync("node", ["scripts/shots.ts", ...args], {
    cwd: join(repoRoot, "end2end"),
    encoding: "utf-8",
    timeout: 30_000,
  });
  return { status: result.status ?? 1, output: result.stdout + result.stderr };
}

function inventoryHashes(): string[] {
  return [
    "end2end/documentation/inventory.toml",
    "end2end/shots/inventory.generated.ts",
  ].map((relpath) =>
    createHash("sha256")
      .update(readFileSync(join(repoRoot, relpath)))
      .digest("hex"),
  );
}

test("CLI: capture with --frame refuses before a browser starts", () => {
  for (const frame of [
    ["--frame", "no-such-frame"],
    ["--frame=no-such-frame"],
  ]) {
    const result = cli("capture", "--scenario", "home", ...frame);
    assert.equal(result.status, 1, frame.join(" "));
    assert.match(result.output, /--frame applies only to drop-published/);
  }
});

test("CLI: drop-published without --frame refuses, inventory untouched", () => {
  const before = inventoryHashes();
  const result = cli("drop-published");
  assert.equal(result.status, 1);
  assert.match(result.output, /drop-published требует --frame/);
  assert.deepEqual(inventoryHashes(), before);
});

test("CLI: drop-published with an unknown key refuses, inventory untouched", () => {
  const before = inventoryHashes();
  const result = cli("drop-published", "--frame", "no-such-frame-2555");
  assert.equal(result.status, 1);
  assert.match(result.output, /no-such-frame-2555.*no published link/);
  assert.deepEqual(inventoryHashes(), before);
});
