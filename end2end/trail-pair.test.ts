import assert from "node:assert/strict";
import { execFileSync, spawn } from "node:child_process";
import { once } from "node:events";
import { existsSync, mkdirSync, mkdtempSync, readFileSync } from "node:fs";
import { createServer } from "node:net";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { test } from "node:test";

import {
  cleanup,
  createSandbox,
  freePort,
  isAlive,
  isListening,
  pairEnv,
  runScript,
  runScriptCaptured,
  scripts,
  waitUntil,
} from "./trail-pair-harness.ts";

const skipOnWindows = (t: { skip: (reason: string) => void }): boolean => {
  if (process.platform !== "win32") return false;
  t.skip("the POSIX trail stub and process probing need a POSIX host");
  return true;
};

test("both npm scripts pin the derived port and this checkout's pid file", () => {
  for (const name of ["trailbase:start", "trailbase:stop"]) {
    const script = scripts[name];
    assert.match(script, /TRAILBASE_PORT/, `${name} must use the derived port`);
    assert.match(
      script,
      /\.trailbase\.pid/,
      `${name} must name this checkout's pid file`,
    );
    assert.match(
      script,
      /trailbase-fixture/,
      `${name} must run in the fixture dir`,
    );
    assert.doesNotMatch(
      script,
      /127\.0\.0\.1:4000/,
      `${name} must not pin the canonical CI port`,
    );
  }
});

test("the pair stops its own TrailBase and leaves another checkout alive", async (t) => {
  if (skipOnWindows(t)) return;

  const dir = mkdtempSync(join(tmpdir(), "origa-trail-pair-"));
  const sandbox = createSandbox(dir);
  const port = await freePort();
  const env = pairEnv(sandbox.bin, port);
  const foreign = spawn("sleep", ["120"], {
    cwd: dir,
    argv0: `trail run --dev --address 127.0.0.1:${port + 1}`,
    stdio: "ignore",
  });
  await once(foreign, "spawn");
  const ownPids: Array<number> = [];

  try {
    assert.equal(await runScript("trailbase:start", sandbox, env), 0);
    assert.ok(existsSync(sandbox.pidFile));
    const ownPid = Number(readFileSync(sandbox.pidFile, "utf8").trim());
    ownPids.push(ownPid);
    assert.ok(Number.isInteger(ownPid) && ownPid > 0);
    assert.ok(await waitUntil(() => isListening(port), 5000));

    assert.equal(await runScript("trailbase:stop", sandbox, env), 0);
    assert.ok(await waitUntil(async () => !(await isListening(port)), 5000));
    assert.ok(!isAlive(ownPid));
    assert.ok(foreign.pid !== undefined && isAlive(foreign.pid));
  } finally {
    cleanup(dir, ownPids, foreign);
  }
});

test("a second start replaces the handle and leaves one listener", async (t) => {
  if (skipOnWindows(t)) return;

  const dir = mkdtempSync(join(tmpdir(), "origa-trail-restart-"));
  const sandbox = createSandbox(dir);
  const port = await freePort();
  const env = pairEnv(sandbox.bin, port);
  const ownPids: Array<number> = [];

  try {
    assert.equal(await runScript("trailbase:start", sandbox, env), 0);
    await waitUntil(() => isListening(port), 5000);
    const firstPid = Number(readFileSync(sandbox.pidFile, "utf8").trim());
    ownPids.push(firstPid);

    const otherPort = await freePort();
    assert.notEqual(
      await runScript(
        "trailbase:start",
        sandbox,
        pairEnv(sandbox.bin, otherPort),
      ),
      0,
      "a live handle on another port must not be dropped",
    );
    assert.equal(
      Number(readFileSync(sandbox.pidFile, "utf8").trim()),
      firstPid,
    );
    assert.ok(await isListening(port), "the first listener must survive");
    assert.ok(
      !(await isListening(otherPort)),
      "the refused start must bind nothing",
    );

    assert.equal(await runScript("trailbase:start", sandbox, env), 0);
    const secondPid = Number(readFileSync(sandbox.pidFile, "utf8").trim());
    ownPids.push(secondPid);
    assert.notEqual(secondPid, firstPid);
    assert.ok(
      await waitUntil(() => !isAlive(firstPid) && isAlive(secondPid), 5000),
    );
    assert.ok(await isListening(port));

    assert.equal(await runScript("trailbase:stop", sandbox, env), 0);
    assert.ok(await waitUntil(async () => !(await isListening(port)), 5000));
  } finally {
    cleanup(dir, ownPids);
  }
});

test("an occupied port is refused without writing a stale pid", async (t) => {
  if (skipOnWindows(t)) return;

  const dir = mkdtempSync(join(tmpdir(), "origa-trail-occupied-"));
  const sandbox = createSandbox(dir);
  const port = await freePort();
  const occupier = createServer();
  await new Promise<void>((resolve) =>
    occupier.listen(port, "127.0.0.1", resolve),
  );

  try {
    assert.notEqual(
      await runScript("trailbase:start", sandbox, pairEnv(sandbox.bin, port)),
      0,
      "start must refuse an occupied port",
    );
    assert.ok(
      !existsSync(sandbox.pidFile),
      "a refused start must not write a pid",
    );
    assert.ok(await isListening(port), "the stranger on the port must survive");
  } finally {
    await new Promise<void>((resolve) => occupier.close(() => resolve()));
    cleanup(dir, []);
  }
});

test("a slow stale stop keeps the recorded handle", async (t) => {
  if (skipOnWindows(t)) return;

  const dir = mkdtempSync(join(tmpdir(), "origa-trail-slow-stop-"));
  const sandbox = createSandbox(dir);
  const port = await freePort();
  const slowEnv = {
    ...pairEnv(sandbox.bin, port),
    TRAIL_STUB_IGNORE_TERM: "1",
  };
  const ownPids: Array<number> = [];

  try {
    assert.equal(await runScript("trailbase:start", sandbox, slowEnv), 0);
    const pid = Number(readFileSync(sandbox.pidFile, "utf8").trim());
    ownPids.push(pid);
    assert.ok(await waitUntil(() => isListening(port), 5000));

    const refused = runScriptCaptured(
      "trailbase:start",
      sandbox,
      pairEnv(sandbox.bin, port),
    );
    assert.notEqual(refused.code, 0, "a slow stale port must refuse the start");
    assert.match(
      refused.output,
      /retry in a moment/,
      "the refusal must tell the user to retry",
    );
    assert.equal(
      Number(readFileSync(sandbox.pidFile, "utf8").trim()),
      pid,
      "the live handle must survive a refused start",
    );
    assert.ok(await isListening(port), "the stale listener must survive");
  } finally {
    cleanup(dir, ownPids);
  }
});

test("start returns under captured output", async (t) => {
  if (skipOnWindows(t)) return;

  const dir = mkdtempSync(join(tmpdir(), "origa-trail-captured-"));
  const sandbox = createSandbox(dir);
  const port = await freePort();
  const env = pairEnv(sandbox.bin, port);
  const ownPids: Array<number> = [];

  try {
    const output = execFileSync("/bin/sh", ["-c", scripts["trailbase:start"]], {
      cwd: sandbox.root,
      env,
      encoding: "utf8",
      timeout: 5000,
    });
    assert.match(output, /listening on 127\.0\.0\.1:\d+/);
    ownPids.push(Number(readFileSync(sandbox.pidFile, "utf8").trim()));
    assert.ok(await waitUntil(() => isListening(port), 5000));

    assert.equal(await runScript("trailbase:stop", sandbox, env), 0);
    assert.ok(await waitUntil(async () => !(await isListening(port)), 5000));
  } finally {
    cleanup(dir, ownPids);
  }
});

test("start names the missing trail binary", async (t) => {
  if (skipOnWindows(t)) return;

  const dir = mkdtempSync(join(tmpdir(), "origa-trail-missing-"));
  const sandbox = createSandbox(dir);
  const emptyBin = join(dir, "empty-bin");
  mkdirSync(emptyBin);
  const port = await freePort();
  const env = {
    ...pairEnv(emptyBin, port),
    PATH: `${emptyBin}:${dirname(process.execPath)}`,
  };

  try {
    const failed = runScriptCaptured("trailbase:start", sandbox, env);
    assert.notEqual(failed.code, 0);
    assert.match(failed.output, /cannot spawn 'trail'.*PATH/);
    assert.ok(!existsSync(sandbox.pidFile));
  } finally {
    cleanup(dir, []);
  }
});
