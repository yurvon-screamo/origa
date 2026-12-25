import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { once } from "node:events";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";

import {
  isOwnTrailCommand,
  killOwnTrailBase,
  readOwnTrailPid,
  winOwnTrailKillCommand,
} from "./trail-kill.ts";
import { waitUntil } from "./trail-pair-harness.ts";

test("the Windows kill is scoped to the recorded pid and exact address", () => {
  const command = winOwnTrailKillCommand(4242, 4123);

  assert.match(command, /ProcessId = 4242/);
  assert.ok(command.includes("--address 127\\.0\\.0\\.1:4123(\\s|$)"));
  assert.doesNotMatch(command, /taskkill \/f \/im/);
  assert.match(command, /-PassThru/);
});

test("the port match is anchored — a longer port is not a prefix hit", () => {
  const command = winOwnTrailKillCommand(4242, 4000);

  assert.ok(!command.includes(":40000"));
  assert.ok(command.includes(":4000(\\s|$)"));
});

test("a command line of another port is never ours", () => {
  assert.equal(
    isOwnTrailCommand("trail run --dev --address 127.0.0.1:40000", 4000),
    false,
  );
  assert.equal(
    isOwnTrailCommand("trail run --dev --address 127.0.0.1:4000", 4000),
    true,
  );
  assert.equal(isOwnTrailCommand("node serve --port 4000", 4000), false);
});

test("a pid file with garbage resolves to no process", () => {
  const dir = mkdtempSync(join(tmpdir(), "origa-trail-pid-"));
  try {
    const pidFile = join(dir, ".trailbase.pid");
    writeFileSync(pidFile, "not-a-pid\n");
    assert.equal(readOwnTrailPid(pidFile), null);
    writeFileSync(pidFile, "4242\n");
    assert.equal(readOwnTrailPid(pidFile), 4242);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("a pid outside this checkout is not killed", () => {
  const dir = mkdtempSync(join(tmpdir(), "origa-trail-foreign-"));
  try {
    const pidFile = join(dir, ".trailbase.pid");
    writeFileSync(pidFile, `${process.pid}\n`);
    // The current process is alive, but its cwd is not the fixture dir.
    assert.equal(killOwnTrailBase(4000, pidFile, join(dir, "fixture")), false);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("a stale TrailBase of this checkout is stopped", async (t) => {
  if (process.platform === "win32") {
    t.skip("the fake argv0 process needs a POSIX sleep");
    return;
  }
  const dir = mkdtempSync(join(tmpdir(), "origa-trail-own-"));
  const fixture = join(dir, "fixture");
  mkdirSync(fixture);
  const pidFile = join(dir, ".trailbase.pid");
  const port = 41230;
  const child = spawn("sleep", ["120"], {
    cwd: fixture,
    argv0: `trail run --dev --address 127.0.0.1:${port}`,
    stdio: "ignore",
  });
  try {
    await once(child, "spawn");
    writeFileSync(pidFile, `${child.pid}\n`);
    // The "spawn" event can precede the kernel view of the child: under a
    // parallel test run /proc did not yet show the fake argv0 and cwd, and
    // the one-shot kill read a foreign process (uwuwu#2912). The check is
    // read-only until it matches, so polling repeats it safely.
    assert.ok(
      await waitUntil(() => killOwnTrailBase(port, pidFile, fixture), 5000),
    );
    const [code, signal] = await once(child, "exit");
    assert.equal(signal, "SIGTERM");
    assert.equal(code, null);
  } finally {
    if (child.exitCode === null && child.signalCode === null) {
      child.kill("SIGKILL");
    }
    rmSync(dir, { recursive: true, force: true });
  }
});
