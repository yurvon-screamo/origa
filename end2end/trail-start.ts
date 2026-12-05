import { spawn } from "node:child_process";
import { writeFileSync } from "node:fs";

/**
 * Starts the TrailBase of this checkout and records its pid for the stop pair.
 *
 * The manual `trailbase:start` used to bind the canonical CI port and leave
 * no pid file, while `trailbase:stop` reads `.trailbase.pid` and the derived
 * port. The two scripts now share the same port resolver and identity record,
 * as `global-setup.ts` does for the harness. The pid file is the only handle
 * the stop side has, so an unspawned process must fail loudly.
 */
export function startOwnTrailBase(
  port: number,
  pidFile: string,
  fixtureDir: string,
): void {
  const child = spawn(
    "trail",
    ["run", "--dev", "--address", `127.0.0.1:${port}`],
    { cwd: fixtureDir, stdio: "ignore", detached: true },
  );
  if (child.pid === undefined) throw new Error("trail spawn failed: no pid");
  child.unref();
  writeFileSync(pidFile, String(child.pid));
}
