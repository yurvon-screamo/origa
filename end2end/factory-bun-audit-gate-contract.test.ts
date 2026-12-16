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
 * Pins for the factory bun.lock advisory gate of task #2676
 * (NFT-1): the `Audit bun.lock advisories (factory)` step pair in
 * the `lint` job of ci.yml, plus its trigger half — the dedicated
 * `factory` path filter of the `changes` job and the non-`run_*`
 * `factory_audit` output feeding the steps' `if:` conditions.
 * Dependabot has no bun ecosystem, so the factory tree's bun.lock
 * pins silently rot below advisory fix versions (the #916 class)
 * unless this step runs; a deleted step, a lost filter line, a
 * fail-open attribute, or a step skipped by a wrong `if:` would
 * stay green everywhere else. This contract lives in the end2end
 * unit contour because `e2e-matrix-guard` runs `test:unit` on the
 * `ci` component too (the root `.opencode/**` line already puts a
 * factory-only PR on it), so the PRs that mutate the factory tree
 * really execute it; no CI job runs `bun test` inside
 * `.opencode/factory`, so a pin placed there would be dead in CI.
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
  const block = stepBlock(job, AUDIT_MARKER);
  const lines = block.split("\n");
  const runAt = lines.findIndex((line) => line.trim() === "run: |");
  assert.ok(runAt >= 0, "factory audit step lost its run block");
  const raw = lines.slice(runAt + 1);
  const first = raw.find((line) => line.trim() !== "");
  assert.ok(first, "factory audit step run block is empty");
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
  assert.ok(body.length > 0, "factory audit step run block is empty");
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
 * A named component block of the `changes` job path filter: from
 * its key (22-space indent) to the next key at the same indent or
 * the end of the filter list. Position alone is not enough — the
 * factory line must belong to the `factory` component, because
 * only that component feeds the `factory_audit` output the audit
 * steps trigger on.
 */
const componentBlock = (name: string): string => {
  const lines = ciYml.split("\n");
  const keyAt = lines.findIndex((line) =>
    new RegExp(`^ {22}${name}:$`).test(line),
  );
  assert.ok(
    keyAt >= 0,
    `${name} component went missing from the changes filter`,
  );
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
  const dir = mkdtempSync(join(tmpdir(), "factory-bun-audit-gate-"));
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

const SETUP_MARKER = "- name: Setup Bun for factory audit";
const AUDIT_MARKER = "- name: Audit bun.lock advisories (factory)";
const FACTORY_IF = "if: needs.changes.outputs.factory_audit == 'true'";

test("lint job audits the factory bun.lock after checkout, gated on factory_audit", () => {
  const job = lintJob();
  const checkout = job.indexOf("- name: Checkout repository");
  const hubAudit = job.indexOf(
    "- name: Audit bun.lock advisories (marketing hub)",
  );
  const setupBun = job.indexOf(SETUP_MARKER);
  const audit = job.indexOf(AUDIT_MARKER);
  const platformGuard = job.indexOf(
    "- name: Platform cfg guard (warning-only)",
  );
  assert.ok(checkout >= 0, "lint job lost its checkout step");
  assert.ok(setupBun > checkout, "setup-bun must follow checkout");
  assert.ok(audit > setupBun, "audit step must follow setup-bun");
  assert.ok(
    platformGuard > audit,
    "audit step must precede the Platform cfg guard (fail-fast)",
  );
  assert.ok(
    setupBun > hubAudit,
    "factory pair must follow the marketing hub audit block",
  );

  // The trigger half of the gate: both steps run exactly on factory
  // deltas (or non-PR full runs). A missing or wider `if:` either
  // silences the gate on the PRs that mutate the factory bun.lock
  // or spams every PR that runs Lint with factory advisories and
  // registry outages; a `continue-on-error:` would keep every
  // execution pin below green while a red audit stopped reddening
  // the job — NFT-1 dead silently.
  for (const marker of [SETUP_MARKER, AUDIT_MARKER]) {
    const lines = stepBlock(job, marker)
      .split("\n")
      .map((line) => line.trim());
    assert.ok(
      lines.includes(FACTORY_IF),
      `${marker} must carry exactly the factory_audit trigger`,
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
    auditLines.includes("working-directory: .opencode/factory"),
    "audit step must run in the factory directory",
  );
});

test("factory audit trigger half: factory filter and factory_audit output stay wired", () => {
  // The filter half: without the `.opencode/factory/**` line in the
  // dedicated `factory` component the `factory_audit` output below
  // never fires on a factory-only PR (the `.opencode/**` line in
  // `ci` feeds run_ci, not this output), so the gate would be dead
  // exactly where it matters. The line must sit inside the
  // `factory` component block itself.
  const factoryBlock = componentBlock("factory");
  assert.ok(
    factoryBlock
      .split("\n")
      .some((line) => line.trim() === "- .opencode/factory/**"),
    "factory component lost the .opencode/factory/** filter line",
  );

  // The output expression: non-PR events force the full run (the
  // components step is skipped there and its outputs are empty),
  // PRs run the audit only on a factory delta. A lost non-PR
  // prefix silences the gate on push/tag/dispatch; a lost component
  // reference silences it everywhere.
  const outputAt = ciYml.indexOf("factory_audit:");
  assert.ok(outputAt >= 0, "changes job lost the factory_audit output");
  // Slice only this output's own declaration (up to the next output
  // key at the same 12-space indent): a fixed-width window would
  // spill into the neighbouring `run_lint:` output, which carries
  // the same non-PR prefix — the prefix assert below would then
  // pass on the neighbour's text even if factory_audit lost its
  // own prefix (mutation-proven vacuity, review round 1).
  const nextKey = ciYml.slice(outputAt + 1).search(/\n {12}[a-z_]+:(\s|>|$)/);
  assert.ok(nextKey > 0, "factory_audit output block is unterminated");
  const outputBlock = ciYml.slice(outputAt, outputAt + 1 + nextKey);
  assert.ok(
    outputBlock.includes("github.event_name != 'pull_request'"),
    "factory_audit lost its non-PR full-run prefix",
  );
  assert.ok(
    outputBlock.includes("steps.components.outputs.factory == 'true'"),
    "factory_audit lost its factory component reference",
  );
  // The output is a step-level trigger, not a job flag: classifying
  // it as run_* would drag it into the lightweight-delta machinery
  // without skipping any job. Pin the name so the drift is a
  // deliberate, reviewed change.
  assert.ok(
    !ciYml.includes("run_factory"),
    "factory trigger must stay the non-run_* factory_audit output",
  );
});

test("factory audit setup-bun pin matches the hub, landing and end2end pins", () => {
  // The pin + bun-version are written four times in ci.yml (hub,
  // landing and end2end audit steps carry the other three);
  // drifting one copy re-probes a different bun than the proven
  // gates run.
  const factory = setupBunPin(AUDIT_MARKER);
  const hub = setupBunPin("- name: Audit bun.lock advisories (marketing hub)");
  const landing = setupBunPin("- name: Audit bun.lock advisories (landing)");
  const end2end = setupBunPin("- name: Audit bun.lock advisories (end2end)");
  for (const [name, other] of [
    ["marketing hub", hub],
    ["landing", landing],
    ["end2end", end2end],
  ] as const) {
    assert.equal(
      factory.pin,
      other.pin,
      `factory setup-bun SHA pin drifted from ${name}`,
    );
    assert.equal(
      factory.version,
      other.version,
      `factory bun-version drifted from ${name}`,
    );
  }
});

test("factory audit step passes when bun audit exits 0", (t) => {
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

test("factory audit step fails closed when bun audit exits non-zero", (t) => {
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
