import { execFile } from "node:child_process";
import type { Writable } from "node:stream";

import type { ForwardedSignal, SignalSource } from "./driver-watch.ts";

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

/**
 * Windows tree kill, pid-scoped: `/T` takes the whole tree of exactly
 * this pid, `/F` forces it. Never `/IM` — killing by image name would
 * take foreign processes with it.
 */
export function windowsTaskkillArgs(pid: number, force: boolean): string[] {
  return ["/PID", String(pid), "/T", ...(force ? ["/F"] : [])];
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
 * in 12/30 runs, leaked 6/6 when it ignored SIGTERM). The grace
 * timer stays the single owner of the SIGKILL escalation while this
 * waits; past the settle window the wait gives up with a loud line
 * instead of hanging the CLI.
 *
 * Boundary, named plainly: the contract covers the driver's own
 * process group only. The real capture driver's port holders are
 * not in it — Playwright launches its webServer and browser
 * `detached`, each a leader of its own process group, and the
 * TrailBase fixture is detached too — so neither the group kill nor
 * this probe reaches them. On the polite path they die with their
 * own groups around the driver close; on the hard path (SIGKILL
 * escalation before graceful teardown finished) they can be
 * orphaned exactly as before this wait existed. The pre-repeat
 * `ps` check stays the owner's guard for those.
 *
 * POSIX only: on Windows `taskkill` is fire-and-forget and there is
 * no group probe (origa#2632 owns that remainder). The probe is
 * group existence: `kill(-pid, 0)` also succeeds for a group of
 * zombies, so the wait ends when init reaps the orphans — in a
 * container whose PID 1 never reaps, every initiated kill runs to
 * the loud timeout.
 */
export async function waitForTreeDeath(
  pid: number,
  graceMs: number,
  stderr: Writable,
): Promise<void> {
  if (process.platform === "win32") return;
  const startedAt = Date.now();
  const deadline = startedAt + graceMs + TREE_DEATH_SETTLE_MS;
  for (;;) {
    if (!driverGroupAlive(pid)) return;
    const at = Date.now();
    if (at >= deadline) {
      stderr.write(
        `[shots] дерево драйвера не остановилось за ${formatDuration(at - startedAt)} — продолжаю без него\n`,
      );
      return;
    }
    await new Promise((resolve) => setTimeout(resolve, TREE_DEATH_POLL_MS));
  }
}

/** The kill side of the watch: signal forwarding and grace escalation. */
export interface TreeKiller {
  /** The first forwarded signal, if any. */
  receivedSignal(): ForwardedSignal | null;
  /** True once a kill was initiated (budget expiry or forwarded signal). */
  killInitiated(): boolean;
  /** Polite kill of the tree, then the grace countdown to SIGKILL. */
  terminate(signal: "SIGTERM" | "SIGINT"): void;
  /** Stops the grace timer and unsubscribes the signal handlers. */
  dispose(): void;
}

/**
 * Owns the kill state machine of one watch: forwards the first
 * SIGINT/SIGTERM to the driver's tree exactly once, escalates to
 * SIGKILL when the grace expires, and escalates immediately on a
 * second signal. Extracted from `watchDriver` (uwuwu#2807 review)
 * so the watch loop itself stays readable.
 */
export function createTreeKiller(
  pid: number | undefined,
  graceMs: number,
  signals: SignalSource,
): TreeKiller {
  let receivedSignal: ForwardedSignal | null = null;
  let initiated = false;
  let escalated = false;
  let graceTimer: NodeJS.Timeout | null = null;

  const escalate = (): void => {
    if (escalated || pid === undefined) return;
    escalated = true;
    killDriverTree(pid, "SIGKILL", true);
  };
  const terminate = (signal: "SIGTERM" | "SIGINT"): void => {
    if (pid !== undefined) {
      killDriverTree(pid, signal, false);
    }
    if (initiated) return;
    initiated = true;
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
      terminate(signal);
    };
  };
  const onSigint = onSignal("SIGINT");
  const onSigterm = onSignal("SIGTERM");
  signals.on("SIGINT", onSigint);
  signals.on("SIGTERM", onSigterm);

  return {
    receivedSignal: () => receivedSignal,
    killInitiated: () => initiated,
    terminate,
    dispose: () => {
      if (graceTimer !== null) clearTimeout(graceTimer);
      signals.removeListener("SIGINT", onSigint);
      signals.removeListener("SIGTERM", onSigterm);
    },
  };
}
