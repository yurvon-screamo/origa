import { execFile } from "node:child_process";
import type { ChildProcess } from "node:child_process";
import { createConnection } from "node:net";
import type { Writable } from "node:stream";

import { APP_PORT, APP_SERVER_TIMEOUT, parseTimeout } from "./config.ts";

/**
 * The capture-driver watch (uwuwu#2556).
 *
 * The first capture in a fresh worktree spends its life inside
 * `trunk serve` behind Playwright's piped webServer output: the CLI
 * spawned the driver with `inherit` and waited only for `close`, so a
 * cold rebuild looked exactly like a hang. This module sits around the
 * spawn: named stages with elapsed labels, a heartbeat while the driver
 * is silent, and an absolute time-box that kills only the driver's own
 * process tree.
 *
 * The heartbeat is the early warning; the budget is only the
 * termination guarantee. The default budget therefore never undercuts
 * the deliberate hour hang-guard of the webServer
 * (`APP_SERVER_TIMEOUT`, shots/config.ts): killing the cold build the
 * guard deliberately allows would turn a slow machine into a false
 * failure. On a warm tree pass an explicit budget
 * (`--capture-timeout-ms`) instead.
 */

/** Stage shown while the driver's webServer (cold trunk build) runs. */
export const STAGE_WEBSERVER = "webServer/холодная сборка";
/** Stage shown when the driver runs without its own webServer build. */
export const STAGE_DRIVER = "driver";
/** Stage entered once the driver's app port accepts connections. */
export const STAGE_SCENARIOS = "сценарии";

/** Heartbeat tick of the watch loop. */
export const WATCH_TICK_MS = 5_000;
/** Silence after which a heartbeat line is due. */
export const HEARTBEAT_SILENCE_MS = 30_000;
/** Minimum spacing between heartbeat lines. */
export const HEARTBEAT_INTERVAL_MS = 30_000;
/** Grace between the polite kill and the forced one. */
export const KILL_GRACE_MS = 5_000;

/**
 * Scenario allowance on top of the webServer hang-guard in the default
 * budget: the hour covers the cold build, these minutes cover the
 * scenarios themselves.
 */
const SCENARIO_ALLOWANCE_MS = 15 * 60_000;

/**
 * Longest legitimate cold capture measured for uwuwu#2556 (slice 1,
 * this tree): a full cold capture after deleting `target/` and
 * `origa_ui/dist` took 241 s — far below the hang-guard rule, so the
 * default stands on the guard. Kept here so a future slower tree
 * re-measures against the rule instead of guessing.
 */
const MEASURED_COLD_CAPTURE_MS = 241_000;

/** The default absolute budget of one capture driver run. */
export function defaultCaptureTimeoutMs(
  appServerTimeoutMs: number = APP_SERVER_TIMEOUT,
): number {
  const guardRule = appServerTimeoutMs + SCENARIO_ALLOWANCE_MS;
  if (MEASURED_COLD_CAPTURE_MS <= guardRule) return guardRule;
  // 1.5x the measured legitimate cold capture, rounded up to minutes.
  return Math.ceil((MEASURED_COLD_CAPTURE_MS * 1.5) / 60_000) * 60_000;
}

/**
 * Resolves the budget: flag beats env beats default. An invalid value
 * refuses loudly (parseTimeout) before any preflight work starts.
 */
export function resolveCaptureTimeout(
  flagValue: string | undefined,
  envValue: string | undefined,
  defaultMs: number = defaultCaptureTimeoutMs(),
): number {
  if (flagValue !== undefined) {
    return parseTimeout("--capture-timeout-ms", flagValue);
  }
  if (envValue !== undefined && envValue !== "") {
    return parseTimeout("SHOT_CAPTURE_TIMEOUT_MS", envValue);
  }
  return defaultMs;
}

/** `MM:SS` (hours when needed) — the elapsed labels of the stages. */
export function formatDuration(ms: number): string {
  const totalSeconds = Math.max(0, Math.floor(ms / 1000));
  const seconds = totalSeconds % 60;
  const minutes = Math.floor(totalSeconds / 60) % 60;
  const hours = Math.floor(totalSeconds / 3600);
  const pad = (value: number): string => String(value).padStart(2, "0");
  return hours > 0
    ? `${pad(hours)}:${pad(minutes)}:${pad(seconds)}`
    : `${pad(minutes)}:${pad(seconds)}`;
}

/** A heartbeat is due after long silence, and at most once per interval. */
export function heartbeatDue(
  silenceMs: number,
  sinceLastHeartbeatMs: number,
  silenceThresholdMs: number = HEARTBEAT_SILENCE_MS,
  intervalMs: number = HEARTBEAT_INTERVAL_MS,
): boolean {
  return silenceMs >= silenceThresholdMs && sinceLastHeartbeatMs >= intervalMs;
}

/** The budget expires at its exact boundary, not a tick later. */
export function budgetExpired(elapsedMs: number, timeoutMs: number): boolean {
  return elapsedMs >= timeoutMs;
}

/**
 * The stage transition of the watch: the scenario stage starts when the
 * driver's own app port accepts connections — an observed fact, never a
 * scraped log line. The polled port is the driver's `APP_PORT`, not the
 * user-supplied base URL: the driver config always raises its webServer
 * on `APP_PORT`, and `runDriver` never passes `SHOT_BASE_URL`, so
 * `--base-url` does not change when the driver is ready.
 */
export function nextStage(stage: string, portReady: boolean): string {
  return portReady && stage !== STAGE_SCENARIOS ? STAGE_SCENARIOS : stage;
}

/**
 * Windows tree kill, pid-scoped: `/T` takes the whole tree of exactly
 * this pid, `/F` forces it. Never `/IM` — killing by image name would
 * take foreign processes with it.
 */
export function windowsTaskkillArgs(pid: number, force: boolean): string[] {
  return ["/PID", String(pid), "/T", ...(force ? ["/F"] : [])];
}

/** Signals the CLI forwards to the driver tree, and stops at. */
export type ForwardedSignal = "SIGINT" | "SIGTERM";

/** Exit code of the CLI after a forwarded signal (128 + signal number). */
export function signalExitCode(signal: ForwardedSignal): number {
  return signal === "SIGINT" ? 130 : 143;
}

/** Minimal signal surface of `process`, injectable for tests. */
export interface SignalSource {
  on(signal: ForwardedSignal, listener: () => void): unknown;
  removeListener(signal: ForwardedSignal, listener: () => void): unknown;
}

export interface WatchOptions {
  /** Absolute budget of the driver run, milliseconds. */
  timeoutMs: number;
  /** Stage the run starts in (chosen by the caller). */
  initialStage: string;
  /** Port probe of the tick; defaults to a TCP connect to APP_PORT. */
  probePort?: () => Promise<boolean>;
  tickMs?: number;
  heartbeatSilenceMs?: number;
  heartbeatIntervalMs?: number;
  killGraceMs?: number;
  stdout?: Writable;
  stderr?: Writable;
  signals?: SignalSource;
  /** Clock, injectable for deterministic tests. */
  now?: () => number;
}

export interface WatchResult {
  /** Driver exit code, or the signal/timeout code when the watch acted. */
  code: number;
  timedOut: boolean;
  signal: ForwardedSignal | null;
  stage: string;
}

/** TCP-connect probe of the driver's app port (read-only). */
function probeAppPort(port: number): Promise<boolean> {
  return new Promise((resolve) => {
    const socket = createConnection({ host: "127.0.0.1", port });
    const done = (ready: boolean): void => {
      socket.destroy();
      resolve(ready);
    };
    socket.once("connect", () => done(true));
    socket.once("error", () => done(false));
  });
}

/**
 * Kills only the driver's own tree: its process group on POSIX (the
 * spawn is `detached`, so the group id is the child's pid), the pid
 * tree on Windows. Foreign processes are never searched by port or name.
 */
export function killDriverTree(
  pid: number,
  signal: "SIGTERM" | "SIGINT" | "SIGKILL",
  force: boolean,
): void {
  if (process.platform === "win32") {
    execFile("taskkill", windowsTaskkillArgs(pid, force), () => undefined);
    return;
  }
  try {
    process.kill(-pid, signal);
  } catch {
    try {
      process.kill(pid, signal);
    } catch {
      // The tree is already gone; the close event settles the run.
    }
  }
}

/** Poll cadence while waiting for the killed tree to stop existing. */
const TREE_DEATH_POLL_MS = 20;
/** Extra wait after the grace escalation before giving up loudly. */
const TREE_DEATH_SETTLE_MS = 2_000;

/** True while any member of the driver's process group still exists. */
function driverGroupAlive(pid: number): boolean {
  try {
    process.kill(-pid, 0);
    return true;
  } catch (error) {
    // ESRCH: no such group — the tree is gone. EPERM: it exists.
    return (error as NodeJS.ErrnoException).code === "EPERM";
  }
}

/**
 * Waits until the driver's process group no longer exists. The
 * driver's own `close` proves only the driver died: a grandchild
 * still shutting down — or ignoring SIGTERM, so only the grace
 * escalation can stop it — would outlive the watch return and keep
 * the driver's ports hostage (uwuwu#2807: measured alive on return
 * in 12/30 runs, leaked 6/6 when it ignored SIGTERM). Bounded: at
 * grace expiry the escalation fires, and past the settle window the
 * wait gives up with a loud line instead of hanging the CLI.
 *
 * POSIX only: on Windows `taskkill` is fire-and-forget and there is
 * no group probe (origa#2632 owns that remainder).
 */
async function waitForTreeDeath(
  pid: number,
  graceMs: number,
  escalate: () => void,
  stderr: Writable,
): Promise<void> {
  if (process.platform === "win32") return;
  const startedAt = Date.now();
  const deadline = startedAt + graceMs + TREE_DEATH_SETTLE_MS;
  for (;;) {
    if (!driverGroupAlive(pid)) return;
    const at = Date.now();
    if (at >= startedAt + graceMs) escalate();
    if (at >= deadline) {
      stderr.write(
        `[shots] дерево драйвера не остановилось за ${formatDuration(at - startedAt)} — продолжаю без него\n`,
      );
      return;
    }
    await new Promise((resolve) => setTimeout(resolve, TREE_DEATH_POLL_MS));
  }
}

/**
 * Watches one spawned driver until it closes.
 *
 * Forwards driver output chunk-wise (stdout to stdout, stderr to
 * stderr), announces stages and heartbeats on the injected streams,
 * enforces the absolute budget, and forwards SIGINT/SIGTERM to the
 * driver's tree exactly once — the same grace escalation as the budget
 * kill, then the CLI-side exit code 130/143 instead of the driver's.
 * A second signal during the grace escalates immediately. Handlers are
 * removed on a normal close, and a driver that closed before the
 * budget never produces a refusal. When the watch itself initiated
 * the kill (budget or forwarded signal), it resolves only once the
 * driver's whole tree is gone — bounded, see `waitForTreeDeath`.
 */
export async function watchDriver(
  child: ChildProcess,
  options: WatchOptions,
): Promise<WatchResult> {
  const stdout = options.stdout ?? process.stdout;
  const stderr = options.stderr ?? process.stderr;
  const signals = options.signals ?? process;
  const now = options.now ?? Date.now;
  const tickMs = options.tickMs ?? WATCH_TICK_MS;
  const graceMs = options.killGraceMs ?? KILL_GRACE_MS;
  const probePort =
    options.probePort ?? (async () => await probeAppPort(APP_PORT));
  const pid = child.pid;

  const startedAt = now();
  let stage = options.initialStage;
  let lastOutputAt = startedAt;
  let lastHeartbeatAt = startedAt;
  let timedOut = false;
  let receivedSignal: ForwardedSignal | null = null;
  let escalated = false;
  let graceTimer: NodeJS.Timeout | null = null;
  let killStartedAt: number | null = null;
  let probing = false;

  const announce = (line: string): void => {
    stdout.write(`[shots] ${line}\n`);
  };
  announce(`стадия «${stage}»: прошло ${formatDuration(now() - startedAt)}`);

  const escalate = (): void => {
    if (escalated || pid === undefined) return;
    escalated = true;
    killDriverTree(pid, "SIGKILL", true);
  };
  const startGrace = (): void => {
    if (killStartedAt !== null) return;
    killStartedAt = now();
    graceTimer = setTimeout(escalate, graceMs);
    graceTimer.unref?.();
  };

  const onSignal = (signal: ForwardedSignal) => {
    return (): void => {
      if (receivedSignal !== null) {
        // Second signal during the grace: no remainder, kill now.
        escalate();
        return;
      }
      receivedSignal = signal;
      if (pid !== undefined) {
        killDriverTree(pid, signal, false);
      }
      startGrace();
    };
  };
  const onSigint = onSignal("SIGINT");
  const onSigterm = onSignal("SIGTERM");
  signals.on("SIGINT", onSigint);
  signals.on("SIGTERM", onSigterm);

  child.stdout?.on("data", (chunk: Buffer) => {
    lastOutputAt = now();
    stdout.write(chunk);
  });
  child.stderr?.on("data", (chunk: Buffer) => {
    lastOutputAt = now();
    stderr.write(chunk);
  });

  /** Expires the budget once; true when this tick consumed the run. */
  const expireBudgetIfDue = (at: number): boolean => {
    const elapsed = at - startedAt;
    if (timedOut || !budgetExpired(elapsed, options.timeoutMs)) return false;
    timedOut = true;
    const silence = at - lastOutputAt;
    stderr.write(
      `[shots] захват превысил бюджет ${formatDuration(options.timeoutMs)} ` +
        `на стадии «${stage}»: прошло ${formatDuration(elapsed)}, ` +
        `вывода нет ${formatDuration(silence)} — останавливаю драйвер\n`,
    );
    if (pid !== undefined) {
      killDriverTree(pid, "SIGTERM", false);
    }
    startGrace();
    return true;
  };

  /** Advances the stage when the driver's port starts answering. */
  const pollStage = async (): Promise<void> => {
    if (stage === STAGE_SCENARIOS || probing) return;
    probing = true;
    const ready = await probePort().catch(() => false);
    probing = false;
    const advanced = nextStage(stage, ready);
    if (advanced !== stage) {
      stage = advanced;
      announce(
        `стадия «${stage}»: прошло ${formatDuration(now() - startedAt)}`,
      );
    }
  };

  const maybeHeartbeat = (at: number): void => {
    const silence = at - lastOutputAt;
    if (
      !heartbeatDue(
        silence,
        at - lastHeartbeatAt,
        options.heartbeatSilenceMs,
        options.heartbeatIntervalMs,
      )
    ) {
      return;
    }
    lastHeartbeatAt = at;
    announce(
      `стадия «${stage}»: прошло ${formatDuration(at - startedAt)}, ` +
        `вывода нет ${formatDuration(silence)} — ждём ещё`,
    );
  };

  const tick = async (): Promise<void> => {
    const at = now();
    if (expireBudgetIfDue(at)) return;
    await pollStage();
    maybeHeartbeat(now());
  };

  const timer = setInterval(() => {
    void tick();
  }, tickMs);
  timer.unref?.();

  return await new Promise<WatchResult>((resolve) => {
    let settled = false;
    const settle = async (code: number | null): Promise<void> => {
      if (settled) return;
      settled = true;
      clearInterval(timer);
      // The watch initiated the kill: do not resolve on the driver's
      // close alone, and do not cancel the grace escalation — a
      // grandchild that ignores the polite signal must still meet
      // SIGKILL, and the caller must not resume over a live tree
      // (uwuwu#2807).
      if (killStartedAt !== null && pid !== undefined) {
        await waitForTreeDeath(pid, graceMs, escalate, stderr);
      }
      if (graceTimer !== null) clearTimeout(graceTimer);
      signals.removeListener("SIGINT", onSigint);
      signals.removeListener("SIGTERM", onSigterm);
      resolve({
        code:
          receivedSignal !== null
            ? signalExitCode(receivedSignal)
            : timedOut
              ? 1
              : (code ?? 1),
        timedOut,
        signal: receivedSignal,
        stage,
      });
    };
    // A spawn failure (missing binary) raises `error`, not `close`
    // alone: without this listener the process crashes with an
    // unhandled error event and the watch promise never settles.
    child.once("error", () => {
      void settle(1);
    });
    child.once("close", (code) => {
      void settle(code);
    });
  });
}
