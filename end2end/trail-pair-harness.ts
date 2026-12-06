import { execFileSync, spawn, type ChildProcess } from "node:child_process";
import {
  mkdirSync,
  readFileSync,
  rmSync,
  symlinkSync,
  writeFileSync,
} from "node:fs";
import { connect, createServer } from "node:net";
import { delimiter, join } from "node:path";
import { fileURLToPath } from "node:url";

const end2endRoot = fileURLToPath(new URL(".", import.meta.url));

export const scripts = (
  JSON.parse(
    readFileSync(new URL("./package.json", import.meta.url), "utf8"),
  ) as { scripts: Record<string, string> }
).scripts;

const MODULES = [
  "shots/config.ts",
  "shots/probe.ts",
  "helpers/ports.ts",
  "trail-start.ts",
  "trail-kill.ts",
];

export interface Sandbox {
  readonly root: string;
  readonly pidFile: string;
  readonly bin: string;
}

export function createSandbox(dir: string): Sandbox {
  const root = join(dir, "checkout");
  const bin = join(dir, "bin");
  mkdirSync(root);
  mkdirSync(bin);
  mkdirSync(join(root, "shots"));
  mkdirSync(join(root, "helpers"));
  mkdirSync(join(root, "trailbase-fixture"));
  for (const relative of MODULES) {
    symlinkSync(join(end2endRoot, relative), join(root, relative));
  }
  writeFileSync(
    join(root, "package.json"),
    JSON.stringify({
      type: "module",
      scripts: {
        "trailbase:start": scripts["trailbase:start"],
        "trailbase:stop": scripts["trailbase:stop"],
      },
    }),
  );
  writeFileSync(
    join(bin, "trail"),
    [
      "#!/usr/bin/env node",
      'if (process.env.TRAIL_STUB_IGNORE_TERM) process.on("SIGTERM", () => {});',
      "const args = process.argv.slice(2);",
      'const address = args[args.indexOf("--address") + 1];',
      "if (address !== process.env.TRAIL_STUB_ADDRESS) process.exit(2);",
      'require("node:net").createServer((socket) => socket.end())',
      '.listen(Number(address.slice(address.lastIndexOf(":") + 1)), "127.0.0.1");',
      "",
    ].join("\n"),
    { mode: 0o755 },
  );
  return { root, pidFile: join(root, ".trailbase.pid"), bin };
}

export function pairEnv(bin: string, port: number): NodeJS.ProcessEnv {
  return {
    ...process.env,
    PATH: `${bin}${delimiter}${process.env.PATH ?? ""}`,
    E2E_TRAILBASE_PORT: String(port),
    TRAIL_STUB_ADDRESS: `127.0.0.1:${port}`,
  };
}

export function runScript(
  name: "trailbase:start" | "trailbase:stop",
  sandbox: Sandbox,
  env: NodeJS.ProcessEnv,
): Promise<number> {
  return new Promise((resolve) => {
    const child = spawn("/bin/sh", ["-c", scripts[name]], {
      cwd: sandbox.root,
      env,
      stdio: "ignore",
    });
    child.once("error", () => resolve(-1));
    child.once("exit", (code) => resolve(code ?? -1));
  });
}

export function runScriptCaptured(
  name: "trailbase:start" | "trailbase:stop",
  sandbox: Sandbox,
  env: NodeJS.ProcessEnv,
): { code: number; output: string } {
  try {
    const output = execFileSync("/bin/sh", ["-c", scripts[name]], {
      cwd: sandbox.root,
      env,
      encoding: "utf8",
      timeout: 15000,
      stdio: ["ignore", "pipe", "pipe"],
    });
    return { code: 0, output };
  } catch (error) {
    const failure = error as {
      status?: number | null;
      stdout?: string;
      stderr?: string;
    };
    return {
      code: failure.status ?? -1,
      output: `${failure.stdout ?? ""}${failure.stderr ?? ""}`,
    };
  }
}

export function isListening(port: number): Promise<boolean> {
  return new Promise((resolve) => {
    const socket = connect({ host: "127.0.0.1", port });
    socket.once("connect", () => {
      socket.destroy();
      resolve(true);
    });
    socket.once("error", () => {
      socket.destroy();
      resolve(false);
    });
  });
}

export async function waitUntil(
  check: () => boolean | Promise<boolean>,
  timeoutMs: number,
): Promise<boolean> {
  const deadline = Date.now() + timeoutMs;
  while (Date.now() < deadline) {
    if (await check()) return true;
    await new Promise((resolve) => setTimeout(resolve, 50));
  }
  return false;
}

export function isAlive(pid: number): boolean {
  try {
    process.kill(pid, 0);
    return true;
  } catch {
    return false;
  }
}

export async function freePort(): Promise<number> {
  const server = createServer();
  await new Promise<void>((resolve) => server.listen(0, "127.0.0.1", resolve));
  const address = server.address();
  const port =
    typeof address === "object" && address !== null ? address.port : 0;
  await new Promise<void>((resolve) => server.close(() => resolve()));
  return port;
}

export function cleanup(
  dir: string,
  ownPids: Array<number>,
  foreign?: ChildProcess,
): void {
  for (const pid of ownPids) {
    if (isAlive(pid)) {
      try {
        process.kill(pid, "SIGKILL");
      } catch {
        // Already gone.
      }
    }
  }
  if (foreign && foreign.exitCode === null && foreign.signalCode === null) {
    foreign.kill("SIGKILL");
  }
  rmSync(dir, { recursive: true, force: true });
}
