import { spawn } from "node:child_process";
import { rmSync, writeFileSync } from "node:fs";
import { connect } from "node:net";

import { PortInUseError, waitForPortAvailable } from "./helpers/ports.ts";
import { killOwnTrailBase, readOwnTrailPid } from "./trail-kill.ts";

function isAlive(pid: number): boolean {
  try {
    process.kill(pid, 0);
    return true;
  } catch {
    return false;
  }
}

function waitForListener(
  port: number,
  attempts: number,
  intervalMs: number,
): Promise<boolean> {
  return new Promise((resolve) => {
    const tryOnce = (left: number): void => {
      const socket = connect({ host: "127.0.0.1", port });
      socket.once("connect", () => {
        socket.destroy();
        resolve(true);
      });
      socket.once("error", () => {
        socket.destroy();
        if (left === 0) {
          resolve(false);
          return;
        }
        setTimeout(() => tryOnce(left - 1), intervalMs);
      });
    };
    tryOnce(attempts);
  });
}

/**
 * Starts this checkout's TrailBase and records its pid for the stop pair.
 *
 * The manual `trailbase:start` used to bind the canonical CI port and leave
 * no pid file, while `trailbase:stop` reads `.trailbase.pid` and the derived
 * port. Both scripts now share the same port resolver and identity record.
 *
 * The pid file is the stop side's only handle. A start that binds nothing
 * must never overwrite it, so a stale instance is stopped first, an occupied
 * port is refused only after the port frees, and the pid is written after
 * the process listens. The daemon inherits no pipes: a captured `start`
 * must return. Bind failures surface through the readiness deadline and a
 * non-zero exit, not through the child's output.
 */
export async function startOwnTrailBase(
  port: number,
  pidFile: string,
  fixtureDir: string,
): Promise<void> {
  const stopped = killOwnTrailBase(port, pidFile, fixtureDir);
  const recordedPid = readOwnTrailPid(pidFile);
  if (!stopped && recordedPid !== null && isAlive(recordedPid)) {
    throw new Error(
      `trailbase:start: .trailbase.pid records live pid ${recordedPid} that this checkout could not stop; stop that process or remove the stale pid file, then retry`,
    );
  }
  try {
    await waitForPortAvailable(port);
  } catch (error) {
    if (error instanceof PortInUseError) {
      const detail = stopped
        ? `this checkout still holds port ${port}; retry in a moment. The pid file is intact — do not remove it while the process listens.`
        : `port ${port} is held by another process; do not stop it. Set E2E_TRAILBASE_PORT to a free port for this checkout.`;
      throw new Error(`trailbase:start: ${detail}`, { cause: error });
    }
    throw error;
  }
  rmSync(pidFile, { force: true });

  const child = spawn(
    "trail",
    ["run", "--dev", "--address", `127.0.0.1:${port}`],
    { cwd: fixtureDir, stdio: "ignore", detached: true },
  );
  if (child.pid === undefined) {
    child.once("error", () => {});
    throw new Error(
      "trailbase:start: cannot spawn 'trail' — check that the TrailBase CLI is on PATH (expected ~/.local/bin/trail)",
    );
  }
  child.unref();

  if (!(await waitForListener(port, 30, 1000))) {
    try {
      process.kill(child.pid, "SIGKILL");
    } catch {
      // The child may already have exited before the deadline.
    }
    throw new Error(
      `trailbase:start: nothing listened on 127.0.0.1:${port} (pid ${child.pid})`,
    );
  }

  writeFileSync(pidFile, String(child.pid));
  console.log(
    `[trailbase] listening on 127.0.0.1:${port} (pid ${child.pid}); stop with npm run trailbase:stop`,
  );
}
