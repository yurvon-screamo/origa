import { spawn } from "node:child_process";
import { rmSync, writeFileSync } from "node:fs";
import { connect } from "node:net";

import { waitForPortAvailable } from "./helpers/ports.ts";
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
 * port is refused, and the pid is written only after the process listens.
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
      `trailbase:start: .trailbase.pid records live pid ${recordedPid} on another port; stop it with the matching E2E_TRAILBASE_PORT first`,
    );
  }
  rmSync(pidFile, { force: true });
  await waitForPortAvailable(port);

  const child = spawn(
    "trail",
    ["run", "--dev", "--address", `127.0.0.1:${port}`],
    { cwd: fixtureDir, stdio: "inherit", detached: true },
  );
  if (child.pid === undefined) throw new Error("trail spawn failed: no pid");
  child.unref();

  if (!(await waitForListener(port, 50, 200))) {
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
