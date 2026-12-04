import assert from "node:assert/strict";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";

import {
  isOwnTrailCommand,
  killOwnTrailBase,
  readOwnTrailPid,
  winOwnTrailKillCommand,
} from "./trail-kill.ts";

test("the Windows kill is scoped to the recorded pid and exact address", () => {
  const command = winOwnTrailKillCommand(4242, 4123);

  assert.match(command, /ProcessId = 4242/);
  assert.ok(command.includes("--address 127\\.0\\.0\\.1:4123(\\s|$)"));
  assert.doesNotMatch(command, /taskkill \/f \/im/);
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
