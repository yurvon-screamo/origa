import assert from "node:assert/strict";
import { spawn, type ChildProcess } from "node:child_process";
import { once } from "node:events";
import {
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  symlinkSync,
  writeFileSync,
} from "node:fs";
import { connect, createServer } from "node:net";
import { tmpdir } from "node:os";
import { delimiter, join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";

const end2endRoot = fileURLToPath(new URL(".", import.meta.url));
const scripts = (
  JSON.parse(
    readFileSync(new URL("./package.json", import.meta.url), "utf8"),
  ) as {
    scripts: Record<string, string>;
  }
).scripts;

const MODULES = [
  "shots/config.ts",
  "shots/probe.ts",
  "helpers/ports.ts",
  "trail-start.ts",
  "trail-kill.ts",
];

interface Sandbox {
  readonly root: string;
  readonly pidFile: string;
  readonly bin: string;
}

function createSandbox(dir: string): Sandbox {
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

function pairEnv(bin: string, port: number): NodeJS.ProcessEnv {
  return {
    ...process.env,
    PATH: `${bin}${delimiter}${process.env.PATH ?? ""}`,
    E2E_TRAILBASE_PORT: String(port),
    TRAIL_STUB_ADDRESS: `127.0.0.1:${port}`,
  };
}

function runScript(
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

function isListening(port: number): Promise<boolean> {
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

async function waitUntil(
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

function isAlive(pid: number): boolean {
  try {
    process.kill(pid, 0);
    return true;
  } catch {
    return false;
  }
}

async function freePort(): Promise<number> {
  const server = createServer();
  await new Promise<void>((resolve) => server.listen(0, "127.0.0.1", resolve));
  const address = server.address();
  const port =
    typeof address === "object" && address !== null ? address.port : 0;
  await new Promise<void>((resolve) => server.close(() => resolve()));
  return port;
}

function cleanup(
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

test("both npm scripts pin the derived port and this checkout's pid file", () => {
  for (const name of ["trailbase:start", "trailbase:stop"]) {
    const script = scripts[name];
    assert.match(script, /TRAILBASE_PORT/, `${name} must use the derived port`);
    assert.match(
      script,
      /\.trailbase\.pid/,
      `${name} must name this checkout's pid file`,
    );
    assert.match(
      script,
      /trailbase-fixture/,
      `${name} must run in the fixture dir`,
    );
    assert.doesNotMatch(
      script,
      /127\.0\.0\.1:4000/,
      `${name} must not pin the canonical CI port`,
    );
  }
});

test("the pair stops its own TrailBase and leaves another checkout alive", async (t) => {
  if (process.platform === "win32") {
    t.skip("the POSIX trail stub and process probing need a POSIX host");
    return;
  }

  const dir = mkdtempSync(join(tmpdir(), "origa-trail-pair-"));
  const sandbox = createSandbox(dir);
  const port = await freePort();
  const env = pairEnv(sandbox.bin, port);
  const foreign = spawn("sleep", ["120"], {
    cwd: dir,
    argv0: `trail run --dev --address 127.0.0.1:${port + 1}`,
    stdio: "ignore",
  });
  await once(foreign, "spawn");
  const ownPids: Array<number> = [];

  try {
    assert.equal(await runScript("trailbase:start", sandbox, env), 0);
    assert.ok(existsSync(sandbox.pidFile));
    const ownPid = Number(readFileSync(sandbox.pidFile, "utf8").trim());
    ownPids.push(ownPid);
    assert.ok(Number.isInteger(ownPid) && ownPid > 0);
    assert.ok(await waitUntil(() => isListening(port), 5000));

    assert.equal(await runScript("trailbase:stop", sandbox, env), 0);
    assert.ok(await waitUntil(async () => !(await isListening(port)), 5000));
    assert.ok(!isAlive(ownPid));
    assert.ok(foreign.pid !== undefined && isAlive(foreign.pid));
  } finally {
    cleanup(dir, ownPids, foreign);
  }
});

test("a second start replaces the handle and leaves one listener", async (t) => {
  if (process.platform === "win32") {
    t.skip("the POSIX trail stub and process probing need a POSIX host");
    return;
  }

  const dir = mkdtempSync(join(tmpdir(), "origa-trail-restart-"));
  const sandbox = createSandbox(dir);
  const port = await freePort();
  const env = pairEnv(sandbox.bin, port);
  const ownPids: Array<number> = [];

  try {
    assert.equal(await runScript("trailbase:start", sandbox, env), 0);
    await waitUntil(() => isListening(port), 5000);
    const firstPid = Number(readFileSync(sandbox.pidFile, "utf8").trim());
    ownPids.push(firstPid);

    const otherPort = await freePort();
    assert.notEqual(
      await runScript(
        "trailbase:start",
        sandbox,
        pairEnv(sandbox.bin, otherPort),
      ),
      0,
      "a live handle on another port must not be dropped",
    );
    assert.equal(
      Number(readFileSync(sandbox.pidFile, "utf8").trim()),
      firstPid,
    );
    assert.ok(await isListening(port), "the first listener must survive");
    assert.ok(
      !(await isListening(otherPort)),
      "the refused start must bind nothing",
    );

    assert.equal(await runScript("trailbase:start", sandbox, env), 0);
    const secondPid = Number(readFileSync(sandbox.pidFile, "utf8").trim());
    ownPids.push(secondPid);
    assert.notEqual(secondPid, firstPid);
    assert.ok(
      await waitUntil(() => !isAlive(firstPid) && isAlive(secondPid), 5000),
    );
    assert.ok(await isListening(port));

    assert.equal(await runScript("trailbase:stop", sandbox, env), 0);
    assert.ok(await waitUntil(async () => !(await isListening(port)), 5000));
  } finally {
    cleanup(dir, ownPids);
  }
});

test("an occupied port is refused without writing a stale pid", async (t) => {
  if (process.platform === "win32") {
    t.skip("the POSIX trail stub and process probing need a POSIX host");
    return;
  }

  const dir = mkdtempSync(join(tmpdir(), "origa-trail-occupied-"));
  const sandbox = createSandbox(dir);
  const port = await freePort();
  const occupier = createServer();
  await new Promise<void>((resolve) =>
    occupier.listen(port, "127.0.0.1", resolve),
  );

  try {
    assert.notEqual(
      await runScript("trailbase:start", sandbox, pairEnv(sandbox.bin, port)),
      0,
      "start must refuse an occupied port",
    );
    assert.ok(
      !existsSync(sandbox.pidFile),
      "a refused start must not write a pid",
    );
    assert.ok(await isListening(port), "the stranger on the port must survive");
  } finally {
    await new Promise<void>((resolve) => occupier.close(() => resolve()));
    cleanup(dir, []);
  }
});
