import { execFileSync, execSync } from "node:child_process";
import { existsSync, readFileSync, realpathSync } from "node:fs";

import { isInside } from "./shots/probe.ts";

/**
 * Kills only the TrailBase process recorded by this checkout.
 *
 * The old port-scoped `pkill`/`taskkill` matched any process whose command
 * line carried the address. On a shared default port — or after a hash
 * slot collision — that took down a parallel task's live harness in the
 * middle of its BDD run. The pid file lives in this checkout; Linux
 * additionally checks procfs cwd and argv, macOS checks `ps` argv and
 * `lsof` cwd, so a recycled pid cannot kill a stranger. Windows keeps
 * the pid-file identity plus the exact address in the WQL filter.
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
    `ForEach-Object { Stop-Process -Id $_.ProcessId -Force -PassThru | Select-Object -ExpandProperty ProcessId }"`
  );
}

/** Linux: procfs carries both the cwd and the exact argv of a process. */
function linuxProcessMatches(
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

/**
 * macOS: no procfs. `ps` supplies argv; `lsof -d cwd` supplies the working
 * directory. If lsof is unavailable the pid file plus argv still identify
 * the process — a stale TrailBase of this checkout must not survive just
 * because an optional probe is missing.
 */
function darwinProcessMatches(
  pid: number,
  port: number,
  fixtureDir: string,
): boolean {
  try {
    const commandLine = execFileSync(
      "ps",
      ["-p", String(pid), "-o", "command="],
      { encoding: "utf8", timeout: 5_000 },
    ).trim();
    if (!isOwnTrailCommand(commandLine, port)) return false;

    try {
      const cwdOutput = execFileSync(
        "lsof",
        ["-a", "-p", String(pid), "-d", "cwd", "-Fn"],
        { encoding: "utf8", timeout: 5_000 },
      );
      const cwd = cwdOutput
        .split("\n")
        .find((line) => line.startsWith("n"))
        ?.slice(1);
      if (cwd && !isInside(cwd, realpathSync(fixtureDir))) return false;
    } catch {
      // Optional probe: the recorded pid and exact argv remain the identity.
    }
    return true;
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
      const stopped = execSync(winOwnTrailKillCommand(pid, port), {
        stdio: "pipe",
      })
        .toString()
        .trim();
      return stopped.length > 0;
    } catch {
      return false;
    }
  }

  const matches =
    process.platform === "darwin"
      ? darwinProcessMatches(pid, port, fixtureDir)
      : linuxProcessMatches(pid, port, fixtureDir);
  if (!matches) return false;
  try {
    process.kill(pid, "SIGTERM");
    return true;
  } catch {
    return false;
  }
}
