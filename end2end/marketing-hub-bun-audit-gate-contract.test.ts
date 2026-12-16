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
 * Pins for the marketing hub bun.lock advisory gate of task #2536
 * (NFT-1): the `Audit bun.lock advisories (marketing hub)` step in
 * the `lint` job of ci.yml, plus its trigger half — the
 * `marketing/.opencode/hub/**` line in the `ci` component filter of
 * the `changes` job. Dependabot has no bun ecosystem, so hub's
 * bun.lock pins silently rot below advisory fix versions (the #916
 * class) unless this step runs; a deleted step, a lost filter line,
 * a fail-open attribute, or a step skipped by a wrong `if:` would
 * stay green everywhere else. The math-path pin in hub's own
 * daemon.test.ts cannot see any of that (it exercises the
 * md-to-telegram library, not the gate), which is why this contract
 * lives in the end2end unit contour: `e2e-matrix-guard` runs on the
 * `ci` component too, so a hub-only PR really executes it.
 *
 * The run body is extracted from ci.yml verbatim and executed
 * against a stub `bun` on PATH, so the pins guard the shipped step
 * body, not a copy of it: exit 0 passes, any non-zero audit exit
 * fails the step loudly (fail-closed, including a network failure).
 */
const ciYml = readFileSync(
  new URL("../.github/workflows/ci.yml", import.meta.url),
  "utf8",
);

/** The `lint` job block (from its key to the next job key at column 4). */
const lintJob = (): string => {
  const start = ciYml.indexOf("\n    lint:\n");
  assert.ok(start >= 0, "lint job went missing from ci.yml");
  const lines = ciYml.slice(start + 1).split("\n");
  let end = lines.length;
  for (let i = 1; i < lines.length; i++) {
    if (/^ {4}[a-z0-9-]+:$/.test(lines[i])) {
      end = i;
      break;
    }
  }
  assert.ok(end > 1, "lint job block is unterminated");
  return lines.slice(0, end).join("\n");
};

/** The step block starting at `marker` up to the next step (12-space `- name:`). */
const stepBlock = (job: string, marker: string): string => {
  const start = job.indexOf(marker);
  assert.ok(start >= 0, `${marker} went missing from ci.yml`);
  const rest = job.slice(start + marker.length);
  const next = rest.search(/\n {12}- name: /);
  return next >= 0
    ? job.slice(start, start + marker.length + next)
    : job.slice(start);
};

/** The dedented `run: |` body of the named step inside the lint job. */
const auditStepBody = (job: string): string => {
  const block = stepBlock(
    job,
    "- name: Audit bun.lock advisories (marketing hub)",
  );
  const lines = block.split("\n");
  const runAt = lines.findIndex((line) => line.trim() === "run: |");
  assert.ok(runAt >= 0, "marketing hub audit step lost its run block");
  const raw = lines.slice(runAt + 1);
  const first = raw.find((line) => line.trim() !== "");
  assert.ok(first, "marketing hub audit step run block is empty");
  const indent = first.length - first.trimStart().length;
  const body: string[] = [];
  for (const line of raw) {
    if (line.trim() === "") {
      body.push("");
      continue;
    }
    if (!line.startsWith(" ".repeat(indent))) break;
    body.push(line.slice(indent));
  }
  assert.ok(body.length > 0, "marketing hub audit step run block is empty");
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

/**
 * The `ci` component block of the `changes` job path filter: from
 * its key (22-space indent, the only such key in ci.yml) to the next
 * key at the same indent or the end of the filter list. Position
 * alone is not enough — the hub line must belong to `ci`, because
 * only `ci` feeds the run_ci flag the audit steps trigger on.
 */
const ciComponentBlock = (): string => {
  const lines = ciYml.split("\n");
  const keyAt = lines.findIndex((line) => /^ {22}ci:$/.test(line));
  assert.ok(keyAt >= 0, "ci component went missing from the changes filter");
  let end = lines.length;
  for (let i = keyAt + 1; i < lines.length; i++) {
    const line = lines[i];
    if (line.trim() === "") continue;
    const indent = line.length - line.trimStart().length;
    if (indent < 26) {
      end = i;
      break;
    }
  }
  return lines.slice(keyAt, end).join("\n");
};

/**
 * Run the extracted step body with a stub `bun` exiting `bunExit`.
 * The stub records its argv: asserting the exit-code behaviour is
 * not enough, the step must actually invoke `bun audit` — a body
 * running any other subcommand stays green on a red advisory.
 */
const runAuditStep = (
  bunExit: number,
): { status: number | null; stdout: string; argv: string } => {
  const dir = mkdtempSync(join(tmpdir(), "hub-bun-audit-gate-"));
  try {
    const stub = join(dir, "bun");
    writeFileSync(
      stub,
      `#!/bin/sh\nprintf '%s' "$*" > "$(dirname "$0")/argv.txt"\nexit ${bunExit}\n`,
    );
    chmodSync(stub, 0o755);
    const run = spawnSync("bash", ["-c", auditStepBody(lintJob())], {
      encoding: "utf8",
      env: { ...process.env, PATH: `${dir}:${process.env.PATH ?? ""}` },
    });
    let argv = "";
    try {
      argv = readFileSync(join(dir, "argv.txt"), "utf8");
    } catch {
      argv = "";
    }
    return { status: run.status, stdout: run.stdout ?? "", argv };
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
};

const bashAvailable = (): boolean => {
  const probe = spawnSync("bash", ["--version"], { encoding: "utf8" });
  return !probe.error && probe.status === 0;
};

const SETUP_MARKER = "- name: Setup Bun for marketing hub audit";
const AUDIT_MARKER = "- name: Audit bun.lock advisories (marketing hub)";
const RUN_CI_IF = "if: needs.changes.outputs.run_ci == 'true'";

test("lint job audits the marketing hub bun.lock after checkout, gated on run_ci", () => {
  const job = lintJob();
  const checkout = job.indexOf("- name: Checkout repository");
  const setupBun = job.indexOf(SETUP_MARKER);
  const audit = job.indexOf(AUDIT_MARKER);
  assert.ok(checkout >= 0, "lint job lost its checkout step");
  assert.ok(setupBun > checkout, "setup-bun must follow checkout");
  assert.ok(audit > setupBun, "audit step must follow setup-bun");

  // The trigger half of the gate: both steps run exactly on hub/ci
  // deltas. A missing or wider `if:` either silences the gate on the
  // PRs that mutate hub's bun.lock or spams every PR that runs Lint
  // with hub advisories and registry outages.
  for (const marker of [SETUP_MARKER, AUDIT_MARKER]) {
    const lines = stepBlock(job, marker)
      .split("\n")
      .map((line) => line.trim());
    assert.ok(
      lines.includes(RUN_CI_IF),
      `${marker} must carry exactly the run_ci trigger`,
    );
    assert.ok(
      !lines.some((line) => line.startsWith("continue-on-error:")),
      `${marker} must not carry continue-on-error (fail-open)`,
    );
  }

  const auditLines = stepBlock(job, AUDIT_MARKER)
    .split("\n")
    .map((line) => line.trim());
  assert.ok(
    auditLines.includes("working-directory: marketing/.opencode/hub"),
    "audit step must run in the marketing hub directory",
  );

  // The filter half: without the hub line in the ci component the
  // run_ci flag above never fires on a hub-only PR (the root
  // `.opencode/**` pattern does not match `marketing/.opencode`), so
  // the gate would be dead exactly where it matters. The line must
  // sit inside the `ci` component block itself — the same line under
  // e2e would keep this very test running (via e2e-matrix-guard)
  // while run_ci stayed false and the audit step never executed.
  const ciBlock = ciComponentBlock();
  assert.ok(
    ciBlock
      .split("\n")
      .some((line) => line.trim() === "- marketing/.opencode/hub/**"),
    "ci component lost the marketing hub filter line",
  );
});

test("marketing hub audit setup-bun pin matches the landing, end2end and factory pins", () => {
  // The pin + bun-version are written four times in ci.yml (landing,
  // end2end and factory audit steps carry the other three); drifting
  // one copy re-probes a different bun than the proven gates run.
  const hub = setupBunPin(AUDIT_MARKER);
  const landing = setupBunPin("- name: Audit bun.lock advisories (landing)");
  const end2end = setupBunPin("- name: Audit bun.lock advisories (end2end)");
  const factory = setupBunPin("- name: Audit bun.lock advisories (factory)");
  assert.equal(
    hub.pin,
    landing.pin,
    "hub setup-bun SHA pin drifted from landing",
  );
  assert.equal(
    hub.pin,
    end2end.pin,
    "hub setup-bun SHA pin drifted from end2end",
  );
  assert.equal(
    hub.pin,
    factory.pin,
    "hub setup-bun SHA pin drifted from factory",
  );
  assert.equal(
    hub.version,
    landing.version,
    "hub bun-version drifted from landing",
  );
  assert.equal(
    hub.version,
    end2end.version,
    "hub bun-version drifted from end2end",
  );
  assert.equal(
    hub.version,
    factory.version,
    "hub bun-version drifted from factory",
  );
});

test("marketing hub audit step passes when bun audit exits 0", (t) => {
  if (!bashAvailable()) {
    assert.ok(
      process.platform === "win32",
      "bash probe must fail loudly off win32",
    );
    t.skip("bash not available in PATH on win32; audit step is POSIX-only");
    return;
  }
  const run = runAuditStep(0);
  assert.equal(run.argv, "audit", "audit step must invoke exactly `bun audit`");
  assert.equal(run.status, 0, run.stdout);
});

test("marketing hub audit step fails closed when bun audit exits non-zero", (t) => {
  if (!bashAvailable()) {
    assert.ok(
      process.platform === "win32",
      "bash probe must fail loudly off win32",
    );
    t.skip("bash not available in PATH on win32; audit step is POSIX-only");
    return;
  }
  const run = runAuditStep(1);
  assert.equal(run.argv, "audit", "audit step must invoke exactly `bun audit`");
  assert.notEqual(run.status, 0, "a red bun audit must fail the step");
  assert.ok(
    run.stdout.includes("::error::"),
    "a red bun audit must be announced with ::error::",
  );
});
