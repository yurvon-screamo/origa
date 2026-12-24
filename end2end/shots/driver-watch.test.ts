import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import type { ChildProcess } from "node:child_process";
import { EventEmitter } from "node:events";
import {
  existsSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { createConnection, createServer } from "node:net";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { Writable } from "node:stream";
import { test } from "node:test";

import { APP_SERVER_TIMEOUT } from "./config.ts";
import {
  budgetExpired,
  defaultCaptureTimeoutMs,
  formatDuration,
  heartbeatDue,
  killDriverTree,
  nextStage,
  resolveCaptureTimeout,
  signalExitCode,
  watchDriver,
  windowsTaskkillArgs,
  STAGE_DRIVER,
  STAGE_SCENARIOS,
  type SignalSource,
  type WatchOptions,
  type WatchResult,
} from "./driver-watch.ts";

test("formatDuration renders mm:ss and hours when needed", () => {
  assert.equal(formatDuration(0), "00:00");
  assert.equal(formatDuration(59_000), "00:59");
  assert.equal(formatDuration(61_000), "01:01");
  assert.equal(formatDuration(3_723_000), "01:02:03");
});

test("heartbeat is due only after long silence, spaced by the interval", () => {
  assert.equal(heartbeatDue(29_999, 999_999), false);
  assert.equal(heartbeatDue(30_000, 29_999), false);
  assert.equal(heartbeatDue(30_000, 30_000), true);
  assert.equal(heartbeatDue(90_000, 30_000), true);
});

test("the budget expires at its exact boundary", () => {
  assert.equal(budgetExpired(999, 1000), false);
  assert.equal(budgetExpired(1000, 1000), true);
});

test("the scenario stage starts on the observed port fact only", () => {
  assert.equal(nextStage(STAGE_DRIVER, false), STAGE_DRIVER);
  assert.equal(nextStage(STAGE_DRIVER, true), STAGE_SCENARIOS);
  assert.equal(nextStage(STAGE_SCENARIOS, true), STAGE_SCENARIOS);
});

test("the default budget never undercuts the webServer hang-guard", () => {
  assert.equal(defaultCaptureTimeoutMs(), APP_SERVER_TIMEOUT + 15 * 60_000);
});

test("the budget resolves flag over env over default and refuses garbage", () => {
  assert.equal(resolveCaptureTimeout("120", "999", 42), 120);
  assert.equal(resolveCaptureTimeout(undefined, "999", 42), 999);
  assert.equal(resolveCaptureTimeout(undefined, undefined, 42), 42);
  assert.equal(resolveCaptureTimeout(undefined, "", 42), 42);
  assert.throws(() => resolveCaptureTimeout("abc", undefined, 42));
  assert.throws(() => resolveCaptureTimeout(undefined, "-1", 42));
});

test("the windows tree kill is pid-scoped, never by image name", () => {
  assert.deepEqual(windowsTaskkillArgs(4242, false), ["/PID", "4242", "/T"]);
  assert.deepEqual(windowsTaskkillArgs(4242, true), [
    "/PID",
    "4242",
    "/T",
    "/F",
  ]);
});

test("forwarded signals map to 128 + signal number", () => {
  assert.equal(signalExitCode("SIGINT"), 130);
  assert.equal(signalExitCode("SIGTERM"), 143);
});

/** A collecting writable for the watch output. */
function collect(): { stream: Writable; text: () => string } {
  const chunks: Buffer[] = [];
  const stream = new Writable({
    write(chunk: Buffer, _encoding, callback) {
      chunks.push(Buffer.from(chunk));
      callback();
    },
  });
  return { stream, text: () => Buffer.concat(chunks).toString("utf-8") };
}

/** Spawns a fake driver the way the CLI spawns the real one. */
function fakeDriver(script: string): ChildProcess {
  return spawn(process.execPath, ["-e", script], {
    stdio: ["inherit", "pipe", "pipe"],
    detached: true,
  });
}

test("a fast driver produces no heartbeat and no refusal", async () => {
  const out = collect();
  const err = collect();
  const child = fakeDriver(`process.stdout.write("done\\n")`);
  const result = await watchDriver(child, {
    timeoutMs: 60_000,
    initialStage: STAGE_DRIVER,
    probePort: async () => false,
    tickMs: 20,
    stdout: out.stream,
    stderr: err.stream,
  });

  assert.equal(result.code, 0);
  assert.equal(result.timedOut, false);
  assert.match(out.text(), /done/);
  assert.doesNotMatch(out.text(), /вывода нет/);
  assert.doesNotMatch(err.text(), /превысил бюджет/);
});

test("a silent driver gets heartbeats and a stage transition", async () => {
  const out = collect();
  const err = collect();
  let probes = 0;
  const child = fakeDriver(`setTimeout(() => {}, 800)`);
  const result = await watchDriver(child, {
    timeoutMs: 60_000,
    initialStage: STAGE_DRIVER,
    probePort: async () => {
      probes += 1;
      return probes > 2;
    },
    tickMs: 30,
    heartbeatSilenceMs: 120,
    heartbeatIntervalMs: 120,
    stdout: out.stream,
    stderr: err.stream,
  });

  assert.equal(result.code, 0);
  assert.equal(result.stage, STAGE_SCENARIOS);
  assert.match(out.text(), /стадия «сценарии»/);
  assert.match(out.text(), /вывода нет .* — ждём ещё/);
});

test("the budget kills a silent driver's whole tree, grandchild included", async () => {
  const out = collect();
  const err = collect();
  // tmpdir(), not a machine-local scratch path: CI has no
  // /tmp/opencode/2556 and the grandchild would die on ENOENT.
  const beatFile = join(tmpdir(), `driver-watch-beat-${process.pid}.txt`);
  rmSync(beatFile, { force: true });
  rmSync(`${beatFile}.tmp`, { force: true });
  // The grandchild beats atomically (temp + rename) "<pid>:<ts>" and
  // ignores SIGTERM: only the grace escalation to SIGKILL can stop
  // it, so this pins both the group kill and the escalation. The old
  // probe — a raw writeFileSync of a bare timestamp read after a
  // fixed sleep — flaked twice over (uwuwu#2807): the kill landing
  // between truncate and write read as 0, and a grandchild still
  // booting when the budget expired left no file at all.
  const grandchild = [
    'const fs = require("node:fs");',
    "process.on('SIGTERM', () => {});",
    "const target = process.argv[1];",
    "setInterval(() => {",
    "  fs.writeFileSync(target + '.tmp', process.pid + ':' + Date.now());",
    "  fs.renameSync(target + '.tmp', target);",
    "}, 50);",
  ].join("\n");
  const script = [
    'const { spawn } = require("node:child_process");',
    `spawn(process.execPath, ["-e", ${JSON.stringify(grandchild)}, ${JSON.stringify(beatFile)}], { stdio: "ignore" });`,
    "setInterval(() => {}, 1000);",
  ].join("\n");
  const child = fakeDriver(script);
  try {
    // Wait for the first beat before the watch starts its budget:
    // under load the grandchild node may boot slower than any fixed
    // budget, and a tree killed before the grandchild exists proves
    // nothing about the kill. The driver is silent, so attaching the
    // watch after spawn loses no output.
    const bootDeadline = Date.now() + 15_000;
    while (!existsSync(beatFile)) {
      assert.ok(Date.now() < bootDeadline, "grandchild never beat");
      await new Promise((resolve) => setTimeout(resolve, 10));
    }
    const result = await watchDriver(child, {
      timeoutMs: 2_500,
      initialStage: STAGE_DRIVER,
      probePort: async () => false,
      tickMs: 30,
      killGraceMs: 300,
      stdout: out.stream,
      stderr: err.stream,
    });

    assert.equal(result.timedOut, true);
    assert.equal(result.code, 1);
    assert.match(err.text(), /превысил бюджет/);
    assert.match(err.text(), /на стадии «driver»/);

    // The grandchild must be dead with the tree: the beat file names
    // its pid, and the pid must stop existing — an event-based wait,
    // not a fixed sleep. On Windows there is no group probe; the
    // file-stability check below is the guard there (origa#2632).
    const stamped = readFileSync(beatFile, "utf-8");
    assert.match(stamped, /^\d+:\d+$/);
    const [pidText] = stamped.split(":");
    if (process.platform !== "win32") {
      const grandchildPid = Number(pidText);
      const deathDeadline = Date.now() + 5_000;
      for (;;) {
        let aliveNow = true;
        try {
          process.kill(grandchildPid, 0);
        } catch {
          aliveNow = false;
        }
        if (!aliveNow) break;
        assert.ok(
          Date.now() < deathDeadline,
          `grandchild ${grandchildPid} survived the tree kill`,
        );
        await new Promise((resolve) => setTimeout(resolve, 10));
      }
    }
    // A surviving grandchild would rewrite the file ~7 times in this
    // window; a dead one's beat stays byte-identical.
    await new Promise((resolve) => setTimeout(resolve, 350));
    assert.equal(readFileSync(beatFile, "utf-8"), stamped);
  } finally {
    // Direct group kill, not via killDriverTree: cleanup must not
    // depend on the code under test — under the root-only mutation
    // the SIGTERM-ignoring grandchild would otherwise survive a red
    // run (uwuwu#2807 review).
    if (child.pid !== undefined) {
      try {
        process.kill(-child.pid, "SIGKILL");
      } catch {
        // The tree is already gone.
      }
    }
    rmSync(beatFile, { force: true });
    rmSync(`${beatFile}.tmp`, { force: true });
  }
});

test("a chatty driver suppresses the heartbeat but not the budget", async () => {
  const out = collect();
  const err = collect();
  const child = fakeDriver(
    `setInterval(() => process.stdout.write("tick\\n"), 40)`,
  );
  const result = await watchDriver(child, {
    timeoutMs: 500,
    initialStage: STAGE_DRIVER,
    probePort: async () => false,
    tickMs: 30,
    heartbeatSilenceMs: 10_000,
    heartbeatIntervalMs: 10_000,
    stdout: out.stream,
    stderr: err.stream,
  });

  assert.equal(result.timedOut, true);
  assert.doesNotMatch(out.text(), /вывода нет/);
});

test("a forwarded SIGINT escalates past an ignoring driver to 130", async () => {
  const out = collect();
  const err = collect();
  const emitter = new EventEmitter();
  const signals: SignalSource = {
    on: (signal, listener) => emitter.on(signal, listener),
    removeListener: (signal, listener) =>
      emitter.removeListener(signal, listener),
  };
  const child = fakeDriver(
    `process.on("SIGINT", () => {}); process.stdout.write("ready\\n"); setInterval(() => {}, 1000)`,
  );
  const watched = watchDriver(child, {
    timeoutMs: 60_000,
    initialStage: STAGE_DRIVER,
    probePort: async () => false,
    tickMs: 30,
    killGraceMs: 250,
    stdout: out.stream,
    stderr: err.stream,
    signals,
  });
  // Emit only after the ignore-handler is installed (the ready marker
  // is written after it): an earlier SIGINT would kill the driver
  // outright and never exercise the grace escalation.
  while (!out.text().includes("ready")) {
    await new Promise((resolve) => setTimeout(resolve, 10));
  }
  emitter.emit("SIGINT");
  const result = await watched;

  assert.equal(result.signal, "SIGINT");
  assert.equal(result.code, 130);
  if (process.platform === "win32") {
    // signalCode is never set on win32: the platform fact is a dead
    // pid, not a signal name (uwuwu#2632 slice 3). Polled, not
    // asserted synchronously: `taskkill /T /F` holds a handle on the
    // killed root until it exits, so `close` can land while
    // `kill(pid, 0)` still answers for the dead driver.
    assert.ok(child.pid !== undefined);
    const pid = child.pid as number;
    const deathDeadline = Date.now() + 5_000;
    for (;;) {
      let alive = true;
      try {
        process.kill(pid, 0);
      } catch {
        alive = false;
      }
      if (!alive) break;
      assert.ok(
        Date.now() < deathDeadline,
        `driver pid ${pid} survived the escalation`,
      );
      await new Promise((resolve) => setTimeout(resolve, 10));
    }
  } else {
    assert.equal(child.exitCode ?? child.signalCode, "SIGKILL");
  }
});

test("a spawn failure settles the watch instead of crashing", async () => {
  const out = collect();
  const err = collect();
  const child = spawn(join(tmpdir(), "driver-watch-no-such-binary-2556"), [], {
    stdio: ["inherit", "pipe", "pipe"],
    detached: true,
  });
  const result = await watchDriver(child, {
    timeoutMs: 60_000,
    initialStage: STAGE_DRIVER,
    probePort: async () => false,
    tickMs: 20,
    stdout: out.stream,
    stderr: err.stream,
  });

  assert.equal(result.code, 1);
  assert.equal(result.timedOut, false);
});

test("killDriverTree on a dead pid stays silent", () => {
  assert.doesNotThrow(() => killDriverTree(2_147_483_000, "SIGTERM", false));
});

// --- Live win32 tree-kill proof (uwuwu#2632, slice 3) ---
//
// The two tests below run only on win32, where the prod kill path is
// `taskkill /PID … /T` instead of the POSIX process group. They repeat
// the production spawn form (node + script file, `detached: false` on
// win32, stdio as in `scripts/shots.ts:runDriver`) around a two-node
// tree: a driver that spawns a grandchild holding a port, beating a
// heartbeat file and recording its pid. The boundary is named in
// end2end/AGENTS.md: this proves the watch kills a synthetic tree,
// not the real Playwright tree (webServer + browser).

interface Win32TreePaths {
  dir: string;
  driverFile: string;
  beatFile: string;
  pidFile: string;
  portFile: string;
}

const WIN32_GRANDCHILD = [
  'const fs = require("node:fs");',
  'const net = require("node:net");',
  'process.on("SIGTERM", () => {});',
  "const [beatFile, pidFile, portFile] = process.argv.slice(2);",
  "fs.writeFileSync(pidFile, String(process.pid));",
  "const server = net.createServer(() => {});",
  'server.listen(0, "127.0.0.1", () => {',
  "  fs.writeFileSync(portFile, String(server.address().port));",
  "});",
  "setInterval(() => {",
  "  fs.writeFileSync(beatFile + '.tmp', process.pid + ':' + Date.now());",
  "  fs.renameSync(beatFile + '.tmp', beatFile);",
  "}, 50);",
].join("\n");

const WIN32_DRIVER = [
  'const { spawn } = require("node:child_process");',
  // Ignoring SIGINT is the case the escalation exists for: the polite
  // forward alone must not be the thing that stops this driver.
  'process.on("SIGINT", () => {});',
  "const [grandchildFile, beatFile, pidFile, portFile] = process.argv.slice(2);",
  'spawn(process.execPath, [grandchildFile, beatFile, pidFile, portFile], { stdio: "ignore" });',
  'process.stdout.write("ready\\n");',
  "setInterval(() => {}, 1000);",
].join("\n");

function makeWin32Tree(): Win32TreePaths {
  const dir = mkdtempSync(join(tmpdir(), "driver-watch-win32-"));
  const driverFile = join(dir, "driver.js");
  const grandchildFile = join(dir, "grandchild.js");
  writeFileSync(driverFile, WIN32_DRIVER);
  writeFileSync(grandchildFile, WIN32_GRANDCHILD);
  return {
    dir,
    driverFile,
    beatFile: join(dir, "beat.txt"),
    pidFile: join(dir, "grandchild.pid"),
    portFile: join(dir, "grandchild.port"),
  };
}

/** Spawns the fixture tree with the production spawn options. */
function spawnProdFormTree(paths: Win32TreePaths): ChildProcess {
  const grandchildFile = join(paths.dir, "grandchild.js");
  return spawn(
    process.execPath,
    [
      paths.driverFile,
      grandchildFile,
      paths.beatFile,
      paths.pidFile,
      paths.portFile,
    ],
    {
      stdio: ["inherit", "pipe", "pipe"],
      detached: process.platform !== "win32",
    },
  );
}

async function waitForTreeReady(paths: Win32TreePaths): Promise<void> {
  const deadline = Date.now() + 15_000;
  while (!existsSync(paths.beatFile) || !existsSync(paths.portFile)) {
    assert.ok(Date.now() < deadline, "grandchild never became ready");
    await new Promise((resolve) => setTimeout(resolve, 10));
  }
}

function portAccepts(port: number): Promise<boolean> {
  return new Promise((resolve) => {
    const socket = createConnection({ host: "127.0.0.1", port });
    const done = (ready: boolean): void => {
      socket.destroy();
      resolve(ready);
    };
    const timer = setTimeout(() => done(false), 2_000);
    socket.once("connect", () => {
      clearTimeout(timer);
      done(true);
    });
    socket.once("error", () => {
      clearTimeout(timer);
      done(false);
    });
  });
}

/**
 * The tree-kill verdict, all three legs: the grandchild pid is gone,
 * its heartbeat stopped moving, and its port refuses connections and
 * can be rebound. Polling, not a fixed sleep: `taskkill` is
 * fire-and-forget on win32, so death lands asynchronously after the
 * watch resolves.
 */
async function assertWin32TreeDead(paths: Win32TreePaths): Promise<void> {
  const grandchildPid = Number(readFileSync(paths.pidFile, "utf-8"));
  assert.ok(Number.isInteger(grandchildPid) && grandchildPid > 0);
  const deathDeadline = Date.now() + 5_000;
  for (;;) {
    let alive = true;
    try {
      process.kill(grandchildPid, 0);
    } catch {
      alive = false;
    }
    if (!alive) break;
    assert.ok(
      Date.now() < deathDeadline,
      `grandchild ${grandchildPid} survived the tree kill`,
    );
    await new Promise((resolve) => setTimeout(resolve, 10));
  }

  const stamped = readFileSync(paths.beatFile, "utf-8");
  await new Promise((resolve) => setTimeout(resolve, 350));
  assert.equal(
    readFileSync(paths.beatFile, "utf-8"),
    stamped,
    "heartbeat kept moving after the tree kill",
  );

  const port = Number(readFileSync(paths.portFile, "utf-8"));
  assert.equal(await portAccepts(port), false, `port ${port} still accepts`);
  await new Promise<void>((resolve, reject) => {
    const probe = createServer();
    probe.once("error", reject);
    probe.listen(port, "127.0.0.1", () => {
      probe.close(() => resolve());
    });
  });
}

/** True while `kill(pid, 0)` answers — the pid exists right now. */
function pidAlive(pid: number): boolean {
  try {
    process.kill(pid, 0);
    return true;
  } catch {
    return false;
  }
}

/**
 * `watchDriver` bounded by a race: if the tree kill never lands, the
 * watch promise never settles, and an unbounded `await` would hang
 * the suite with the fixture tree orphaned — the test must go red
 * and reach its cleanup instead (uwuwu#2632 review, round 1).
 */
async function watchTreeBounded(
  child: ChildProcess,
  options: WatchOptions,
  settleMs: number = 60_000,
): Promise<WatchResult> {
  const watched = watchDriver(child, options);
  let timer: NodeJS.Timeout | undefined;
  const bound = new Promise<never>((_resolve, reject) => {
    timer = setTimeout(
      () =>
        reject(
          new Error(
            `watchDriver did not settle within ${settleMs} ms — the tree kill never landed`,
          ),
        ),
      settleMs,
    );
  });
  try {
    return await Promise.race([watched, bound]);
  } finally {
    if (timer !== undefined) clearTimeout(timer);
  }
}

/**
 * Backstop cleanup of this test's own fixtures only, by recorded
 * pid — and only a pid verified alive at cleanup time: on the green
 * path the grandchild is already confirmed dead, and an unverified
 * kill by a stale pid could hit a reused pid of the machine owner.
 */
function cleanupWin32Tree(paths: Win32TreePaths, child: ChildProcess): void {
  try {
    const grandchildPid = Number(readFileSync(paths.pidFile, "utf-8"));
    if (Number.isInteger(grandchildPid) && pidAlive(grandchildPid)) {
      process.kill(grandchildPid, "SIGKILL");
    }
  } catch {
    // Never recorded — nothing of ours to clean.
  }
  if (child.pid !== undefined && pidAlive(child.pid)) {
    try {
      process.kill(child.pid, "SIGKILL");
    } catch {
      // The tree is already gone.
    }
  }
  rmSync(paths.dir, { recursive: true, force: true });
}

test(
  "win32 live: budget expiry kills the whole prod-form tree",
  {
    skip:
      process.platform !== "win32"
        ? "win32 only — live tree-kill proof (uwuwu#2632)"
        : false,
    timeout: 120_000,
  },
  async () => {
    const paths = makeWin32Tree();
    const out = collect();
    const err = collect();
    const child = spawnProdFormTree(paths);
    try {
      await waitForTreeReady(paths);
      const result = await watchTreeBounded(child, {
        timeoutMs: 500,
        initialStage: STAGE_DRIVER,
        probePort: async () => false,
        tickMs: 30,
        killGraceMs: 1_500,
        stdout: out.stream,
        stderr: err.stream,
      });

      assert.equal(result.timedOut, true);
      assert.equal(result.code, 1);
      assert.equal(result.signal, null);
      assert.match(err.text(), /превысил бюджет/);
      await assertWin32TreeDead(paths);
    } finally {
      cleanupWin32Tree(paths, child);
    }
  },
);

test(
  "win32 live: forwarded SIGINT kills the whole prod-form tree to 130",
  {
    skip:
      process.platform !== "win32"
        ? "win32 only — live tree-kill proof (uwuwu#2632)"
        : false,
    timeout: 120_000,
  },
  async () => {
    const paths = makeWin32Tree();
    const out = collect();
    const err = collect();
    const emitter = new EventEmitter();
    const signals: SignalSource = {
      on: (signal, listener) => emitter.on(signal, listener),
      removeListener: (signal, listener) =>
        emitter.removeListener(signal, listener),
    };
    const child = spawnProdFormTree(paths);
    try {
      await waitForTreeReady(paths);
      const watched = watchTreeBounded(child, {
        timeoutMs: 60_000,
        initialStage: STAGE_DRIVER,
        probePort: async () => false,
        tickMs: 30,
        killGraceMs: 1_500,
        stdout: out.stream,
        stderr: err.stream,
        signals,
      });
      // The driver's ready marker is written after its SIGINT-ignore
      // handler is installed; emitting before it would miss the
      // escalation path this test exists to exercise.
      const readyDeadline = Date.now() + 15_000;
      while (!out.text().includes("ready")) {
        assert.ok(Date.now() < readyDeadline, "driver never signalled ready");
        await new Promise((resolve) => setTimeout(resolve, 10));
      }
      emitter.emit("SIGINT");
      const result = await watched;

      assert.equal(result.signal, "SIGINT");
      assert.equal(result.code, 130);
      await assertWin32TreeDead(paths);
    } finally {
      cleanupWin32Tree(paths, child);
    }
  },
);
