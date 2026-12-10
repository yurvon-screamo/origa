import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { rm, writeFile } from "node:fs/promises";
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

test("a stale proof is refused before preflight", async () => {
  const name = `issue-${Date.now()}-${Math.floor(Math.random() * 1000000)}.json`;
  const relpath = `docs/store-screenshots/proofs/${name}`;
  const path = join(repoRoot, relpath);
  await writeFile(
    path,
    JSON.stringify({
      schema: 1,
      scope: "full",
      captureCommit: "0".repeat(40),
      baseCommit: "1".repeat(40),
      capturedAt: "2026-12-10T00:00:00.000Z",
      frames: {},
    }),
  );
  try {
    const result = cli(
      "--scenario",
      "home",
      "--base",
      "HEAD",
      "--proof",
      relpath,
    );
    assert.equal(result.status, 1);
    assert.match(result.output, /another capture, base or scope/);
  } finally {
    await rm(path, { force: true });
  }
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
