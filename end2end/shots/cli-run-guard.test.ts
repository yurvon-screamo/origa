import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";

const end2endRoot = fileURLToPath(new URL("..", import.meta.url));
const cli = join(end2endRoot, "scripts/shots.ts");

interface CommandResult {
  readonly status: number | null;
  readonly stdout: string;
  readonly stderr: string;
}

function coverage(args: readonly string[]): CommandResult {
  const result = spawnSync(process.execPath, [cli, "coverage", ...args], {
    cwd: end2endRoot,
    encoding: "utf-8",
    timeout: 30_000,
    maxBuffer: 10 * 1024 * 1024,
  });
  if (result.error) throw result.error;
  return {
    status: result.status,
    stdout: result.stdout,
    stderr: result.stderr,
  };
}

const guard = /coverage --run needs a directory/;
const report = /доказано манифестом/;

test("coverage rejects a bare --run before printing the report", () => {
  const result = coverage(["--run"]);
  assert.equal(result.status, 1, result.stderr || "no guard message");
  assert.match(result.stderr, guard);
  assert.doesNotMatch(result.stdout, report);
});

test("coverage rejects --run with an empty directory", () => {
  const result = coverage(["--run", ""]);
  assert.equal(result.status, 1, result.stderr || "no guard message");
  assert.match(result.stderr, guard);
  assert.doesNotMatch(result.stdout, report);
});

test("coverage rejects --run= with no directory", () => {
  const result = coverage(["--run="]);
  assert.equal(result.status, 1, result.stderr || "no guard message");
  assert.match(result.stderr, guard);
  assert.doesNotMatch(result.stdout, report);
});

test("coverage without --run stays a structural report", () => {
  const result = coverage([]);
  assert.equal(result.status, 0, result.stderr || "unexpected failure");
  assert.match(result.stdout, /доказано манифестом 0/);
  assert.match(result.stdout, /доказательство не проверено/);
});
