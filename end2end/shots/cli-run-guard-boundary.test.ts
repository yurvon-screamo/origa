import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { after, test } from "node:test";
import { fileURLToPath } from "node:url";

const end2endRoot = fileURLToPath(new URL("..", import.meta.url));
const cli = join(end2endRoot, "scripts/shots.ts");

const guard = /coverage --run needs a directory/;
const report = /доказано манифестом \d+/;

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

/** An empty manifest is a valid proof directory: it selects the proof path. */
const proofDir = mkdtempSync(join(tmpdir(), "cli-run-guard-tester-"));
writeFileSync(
  join(proofDir, "manifest.tester.json"),
  JSON.stringify({ version: 1, entries: [] }),
);
after(() => rmSync(proofDir, { recursive: true, force: true }));

test("a directory-valued --run reaches proof evaluation, not the guard", () => {
  const result = coverage(["--run", proofDir]);
  assert.doesNotMatch(result.stderr, guard);
  assert.match(result.stdout, report);
});

test("empty --run forms fail closed without leaking a report to stdout", () => {
  for (const args of [["--run"], ["--run", ""], ["--run="]]) {
    const result = coverage(args);
    assert.equal(result.status, 1, args.join(" "));
    assert.equal(result.stdout, "", args.join(" "));
    assert.match(result.stderr, guard);
  }
});
