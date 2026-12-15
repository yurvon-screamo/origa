import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import type { ChildProcess } from "node:child_process";
import { EventEmitter } from "node:events";
import { existsSync, readFileSync, rmSync } from "node:fs";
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
  const script = `
    const { spawn } = require("node:child_process");
    const fs = require("node:fs");
    spawn(process.execPath, ["-e", "setInterval(() => require('node:fs').writeFileSync(process.argv[1], String(Date.now())), 50)", ${JSON.stringify(beatFile)}], { stdio: "ignore" });
    setInterval(() => {}, 1000);
  `;
  const child = fakeDriver(script);
  const result = await watchDriver(child, {
    // Generous: the grandchild node must start under whatever load the
    // machine carries; the budget only has to expire after it beats.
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

  // The grandchild must be dead with the tree: its heartbeat file stops.
  assert.equal(existsSync(beatFile), true);
  const stamped = Number(readFileSync(beatFile, "utf-8"));
  await new Promise((resolve) => setTimeout(resolve, 350));
  assert.equal(Number(readFileSync(beatFile, "utf-8")), stamped);
  rmSync(beatFile, { force: true });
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
  assert.equal(child.exitCode ?? child.signalCode, "SIGKILL");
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
