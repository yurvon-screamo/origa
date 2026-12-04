import { execSync } from "node:child_process";
import { existsSync, readFileSync, realpathSync } from "node:fs";

import { isInside } from "./shots/probe.ts";

/**
 * Kills only the TrailBase process recorded by this checkout.
 *
 * The old port-scoped `pkill`/`taskkill` matched any process whose command
 * line carried the address. On a shared default port — or after a hash
 * slot collision — that took down a parallel task's live harness in the
 * middle of its BDD run. The pid file lives in this checkout, and the
 * posix branch also checks the process cwd and exact address argument
 * before sending a signal, so a recycled pid cannot kill a stranger.
 */

/** Reads the pid written by the previous spawn of this checkout. */
export function readOwnTrailPid(pidFile: string): number | null {
  if (!existsSync(pidFile)) return null;
  const raw = readFileSync(pidFile, "utf8").trim();
  if (!/^\d+$/.test(raw)) return null;
  const pid = Number(raw);
  return Number.isSafeInteger(pid) && pid > 0 ? pid : null;
}

/** True when the command line is our `trail run` on exactly this port. */
export function isOwnTrailCommand(commandLine: string, port: number): boolean {
  const arguments_ = commandLine.split(/\s+/);
  return (
    arguments_.some((argument) => argument === "run") &&
    arguments_.some(
      (argument) => argument === "trail" || argument.endsWith("/trail"),
    ) &&
    arguments_.includes(`127.0.0.1:${port}`)
  );
}

/** Windows command: pid-scoped, with the address anchored in WQL. */
export function winOwnTrailKillCommand(pid: number, port: number): string {
  return (
    `powershell -NoProfile -Command "Get-CimInstance Win32_Process ` +
    `-Filter 'ProcessId = ${pid}' | ` +
    `Where-Object { $_.CommandLine -match '--address 127\\.0\\.0\\.1:${port}(\\s|$)' } | ` +
    `ForEach-Object { Stop-Process -Id $_.ProcessId -Force }"`
  );
}

function posixProcessMatches(
  pid: number,
  port: number,
  fixtureDir: string,
): boolean {
  try {
    const cwd = realpathSync(`/proc/${pid}/cwd`);
    const commandLine = readFileSync(`/proc/${pid}/cmdline`, "utf8")
      .split("\0")
      .filter(Boolean)
      .join(" ");
    return (
      isInside(cwd, realpathSync(fixtureDir)) &&
      isOwnTrailCommand(commandLine, port)
    );
  } catch {
    return false;
  }
}

/** Kills the recorded process if it still belongs to this checkout. */
export function killOwnTrailBase(
  port: number,
  pidFile: string,
  fixtureDir: string,
): boolean {
  const pid = readOwnTrailPid(pidFile);
  if (pid === null) return false;

  if (process.platform === "win32") {
    try {
      execSync(winOwnTrailKillCommand(pid, port), { stdio: "pipe" });
      return true;
    } catch {
      return false;
    }
  }

  if (!posixProcessMatches(pid, port, fixtureDir)) return false;
  try {
    process.kill(pid, "SIGTERM");
    return true;
  } catch {
    return false;
  }
}
