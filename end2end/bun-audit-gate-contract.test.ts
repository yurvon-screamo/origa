import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import {
  chmodSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";

/**
 * Pins for the end2end bun.lock advisory gate of task #2457 (NFT-1):
 * the `Audit bun.lock advisories (end2end)` step in the
 * `e2e-matrix-guard` job of ci.yml. Dependabot maintains /end2end for
 * npm only, so without this step bun.lock pins silently rot below
 * advisory fix versions (the #916 class) — nothing else in the unit
 * contour executes the step body, so a deleted, moved-after-`npm ci`,
 * or fail-open step would stay green everywhere.
 *
 * The run body is extracted from ci.yml verbatim and executed against
 * a stub `bun` on PATH, so the pins guard the shipped step body, not
 * a copy of it: exit 0 passes, any non-zero audit exit fails the
 * step loudly (fail-closed, including a network failure).
 */
const ciYml = readFileSync(
  new URL("../.github/workflows/ci.yml", import.meta.url),
  "utf8",
);

/** The `e2e-matrix-guard` job block (up to the next job at column 4). */
const guardJob = (): string => {
  const start = ciYml.indexOf("\n    e2e-matrix-guard:\n");
  assert.ok(start >= 0, "e2e-matrix-guard job went missing from ci.yml");
  const end = ciYml.indexOf("\n    e2e:\n", start);
  assert.ok(end > start, "e2e-matrix-guard job block is unterminated");
  return ciYml.slice(start, end);
};

/** The dedented `run: |` body of the named step inside the guard job. */
const auditStepBody = (job: string): string => {
  const lines = job.split("\n");
  const stepAt = lines.findIndex((line) =>
    line.includes("- name: Audit bun.lock advisories (end2end)"),
  );
  assert.ok(stepAt >= 0, "end2end audit step went missing from ci.yml");
  const runAt = lines.findIndex(
    (line, i) => i > stepAt && line.trim() === "run: |",
  );
  assert.ok(runAt >= 0, "end2end audit step lost its run block");
  const body: string[] = [];
  for (const line of lines.slice(runAt + 1)) {
    if (line.trim() === "") {
      body.push("");
      continue;
    }
    if (!line.startsWith(" ".repeat(18))) break;
    body.push(line.slice(18));
  }
  assert.ok(body.length > 0, "end2end audit step run block is empty");
  return body.join("\n");
};

/** The setup-bun `uses:` pin + version of the step preceding `marker`. */
const setupBunPin = (marker: string): { pin: string; version: string } => {
  const at = ciYml.indexOf(marker);
  assert.ok(at >= 0, `step before ${marker} went missing from ci.yml`);
  const uses = ciYml
    .slice(Math.max(0, at - 2000), at)
    .match(/uses:\s*(oven-sh\/setup-bun@\S+)[\s\S]*?bun-version:\s*"([^"]+)"/);
  assert.ok(uses, `setup-bun pin not found before ${marker}`);
  return { pin: uses[1], version: uses[2] };
};

/** Run the extracted step body with a stub `bun` exiting `bunExit`. */
const runAuditStep = (
  bunExit: number,
): { status: number | null; stdout: string } => {
  const dir = mkdtempSync(join(tmpdir(), "bun-audit-gate-"));
  try {
    const stub = join(dir, "bun");
    writeFileSync(stub, `#!/bin/sh\nexit ${bunExit}\n`);
    chmodSync(stub, 0o755);
    const run = spawnSync("bash", ["-c", auditStepBody(guardJob())], {
      encoding: "utf8",
      env: { ...process.env, PATH: `${dir}:${process.env.PATH ?? ""}` },
    });
    return { status: run.status, stdout: run.stdout ?? "" };
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
};

const bashAvailable = (): boolean => {
  const probe = spawnSync("bash", ["--version"], { encoding: "utf8" });
  return !probe.error && probe.status === 0;
};

test("e2e-matrix-guard audits the end2end bun.lock before npm ci", () => {
  const job = guardJob();
  const checkout = job.indexOf("- name: Checkout repository");
  const setupBun = job.indexOf("- name: Setup Bun for end2end audit");
  const audit = job.indexOf("- name: Audit bun.lock advisories (end2end)");
  const setupNode = job.indexOf("- name: Setup Node.js");
  const npmCi = job.indexOf("run: npm ci");
  assert.ok(checkout >= 0, "guard job lost its checkout step");
  assert.ok(setupBun > checkout, "setup-bun must follow checkout");
  assert.ok(audit > setupBun, "audit step must follow setup-bun");
  assert.ok(setupNode > audit, "audit step must precede Setup Node.js");
  assert.ok(npmCi > audit, "audit step must precede npm ci (fail-fast)");
  assert.ok(
    job.slice(audit, setupNode).includes("working-directory: end2end"),
    "audit step must run in the end2end directory",
  );
  // Fail-open attributes live outside the run body the execution pins
  // below can see: `continue-on-error: true` (or an `if:` that skips
  // the step) would keep every assertion here green while a red audit
  // stopped reddening the job — NFT-1 dead silently. YAML key order
  // in a step is free, so scan the whole step block (name to next
  // step), anchored on the step-key indent (14 spaces): the run body
  // sits deeper (18) and stays excluded wherever the keys land.
  const stepLines = job.slice(audit, setupNode).split("\n");
  assert.ok(
    stepLines.some((line) => line.trim() === "run: |"),
    "audit step lost its run block",
  );
  const stepKey = /^\s{14}(continue-on-error|if):/;
  assert.ok(
    !stepLines.some(
      (line) => stepKey.test(line) && line.includes("continue-on-error"),
    ),
    "audit step must not carry continue-on-error (fail-open)",
  );
  assert.ok(
    !stepLines.some((line) => stepKey.test(line) && line.includes("if:")),
    "audit step must not carry an if: gate (unconditional fail-fast)",
  );
});

test("end2end audit setup-bun pin matches the landing audit pin", () => {
  // The pin + bun-version are written four times in ci.yml (landing,
  // marketing hub and factory audit steps carry the other three);
  // drifting one copy re-probes a different bun than the proven
  // landing gate runs.
  const end2end = setupBunPin("- name: Audit bun.lock advisories (end2end)");
  const landing = setupBunPin("- name: Audit bun.lock advisories (landing)");
  assert.equal(end2end.pin, landing.pin, "setup-bun SHA pin drifted");
  assert.equal(end2end.version, landing.version, "bun-version drifted");
});

test("audit step passes when bun audit exits 0", (t) => {
  if (!bashAvailable()) {
    assert.ok(
      process.platform === "win32",
      "bash probe must fail loudly off win32",
    );
    t.skip("bash not available in PATH on win32; audit step is POSIX-only");
    return;
  }
  const run = runAuditStep(0);
  assert.equal(run.status, 0, run.stdout);
});

/**
 * Regression pin for origa#2663: GHSA-rfgr-cjwv-66j6 (node-semver ReDoS,
 * fixed in semver 7.8.6) reddened master because bun.lock kept
 * semver@7.8.4 while package-lock.json already resolved 7.8.6 — the
 * audit gate above judges bun.lock, so the npm tree being green did
 * not save the job. These pins keep both lockfiles at or above the
 * advisory fix version without network access to the advisory DB;
 * bump the floor together when a newer fix version supersedes it.
 */
const SEMVER_FIX_FLOOR = [7, 8, 6] as const;

const atOrAboveFloor = (version: string): boolean => {
  const parts = version.split(".").map((part) => Number(part));
  for (let i = 0; i < SEMVER_FIX_FLOOR.length; i += 1) {
    if (parts[i] !== SEMVER_FIX_FLOOR[i]) return parts[i] > SEMVER_FIX_FLOOR[i];
  }
  return true;
};

test("bun.lock pins semver at or above the GHSA-rfgr-cjwv-66j6 fix version", () => {
  const bunLock = readFileSync(new URL("./bun.lock", import.meta.url), "utf8");
  const match = bunLock.match(/"semver": \["semver@(\d+\.\d+\.\d+)"/);
  assert.ok(match, "semver entry went missing from bun.lock");
  assert.ok(
    atOrAboveFloor(match[1]),
    `bun.lock semver@${match[1]} is below fix version 7.8.6 (GHSA-rfgr-cjwv-66j6)`,
  );
});

test("package-lock.json pins semver at or above the GHSA-rfgr-cjwv-66j6 fix version", () => {
  const lock = JSON.parse(
    readFileSync(new URL("./package-lock.json", import.meta.url), "utf8"),
  ) as { packages: Record<string, { version?: string }> };
  const version = lock.packages["node_modules/semver"]?.version;
  assert.ok(version, "node_modules/semver went missing from package-lock.json");
  assert.ok(
    atOrAboveFloor(version),
    `package-lock.json semver@${version} is below fix version 7.8.6 (GHSA-rfgr-cjwv-66j6)`,
  );
});

test("audit step fails closed when bun audit exits non-zero", (t) => {
  if (!bashAvailable()) {
    assert.ok(
      process.platform === "win32",
      "bash probe must fail loudly off win32",
    );
    t.skip("bash not available in PATH on win32; audit step is POSIX-only");
    return;
  }
  const run = runAuditStep(1);
  assert.notEqual(run.status, 0, "a red bun audit must fail the step");
  assert.ok(
    run.stdout.includes("::error::"),
    "a red bun audit must be announced with ::error::",
  );
});
