import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { join } from "node:path";
import { test } from "node:test";

import { repoRoot } from "./config.ts";

function cli(...args: string[]): { status: number; output: string } {
  const result = spawnSync("node", ["scripts/shots.ts", "capture", ...args], {
    cwd: join(repoRoot, "end2end"),
    encoding: "utf-8",
    timeout: 30_000,
  });
  return { status: result.status ?? 1, output: result.stdout + result.stderr };
}

test("--proof without --base is refused before a browser starts", () => {
  const result = cli(
    "--scenario",
    "home",
    "--proof",
    "docs/store-screenshots/proofs/issue-2182.json",
  );
  assert.equal(result.status, 1);
  assert.match(result.output, /--proof требует --base/);
});

test("--base without --proof is refused", () => {
  const result = cli("--scenario", "home", "--base", "HEAD");
  assert.equal(result.status, 1);
  assert.match(result.output, /--base требует --proof/);
});

test("--scope outside a proof is refused", () => {
  const result = cli("--scenario", "home", "--scope", "partial");
  assert.equal(result.status, 1);
  assert.match(result.output, /--scope требует --proof/);
});

test("a proof outside the proofs folder is refused", () => {
  const result = cli(
    "--scenario",
    "home",
    "--base",
    "HEAD",
    "--proof",
    "docs/store-screenshots/issue-2182.json",
  );
  assert.equal(result.status, 1);
  assert.match(result.output, /docs\/store-screenshots\/proofs/);
});

test("a proof with a non-numeric suffix is refused", () => {
  for (const proof of [
    "docs/store-screenshots/proofs/issue-2182-tester.json",
    "docs/store-screenshots/proofs/issue.json",
  ]) {
    const result = cli(
      "--scenario",
      "home",
      "--base",
      "HEAD",
      "--proof",
      proof,
    );
    assert.equal(result.status, 1, proof);
    assert.match(result.output, /issue-<номер задачи>/, proof);
  }
});

test("--proof with --no-registry is refused", () => {
  const result = cli(
    "--scenario",
    "home",
    "--base",
    "HEAD",
    "--proof",
    "docs/store-screenshots/proofs/issue-2182.json",
    "--no-registry",
  );
  assert.equal(result.status, 1);
  assert.match(result.output, /несовместим с --no-registry/);
});
