import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { once } from "node:events";
import {
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { connect, createServer } from "node:net";
import { tmpdir } from "node:os";
import { delimiter, join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";

const end2endRoot = fileURLToPath(new URL(".", import.meta.url));

async function freePort(): Promise<number> {
  const server = createServer();
  await new Promise<void>((resolve) => server.listen(0, "127.0.0.1", resolve));
  const address = server.address();
  const port =
    typeof address === "object" && address !== null ? address.port : 0;
  await new Promise<void>((resolve) => server.close(() => resolve()));
  return port;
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

test("both npm scripts pin the derived port and this checkout's pid file", () => {
  const { scripts } = JSON.parse(
    readFileSync(new URL("./package.json", import.meta.url), "utf8"),
  ) as { scripts: Record<string, string> };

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

test("the start/stop pair kills its own TrailBase and spares another checkout", async (t) => {
  if (process.platform === "win32") {
    t.skip("the POSIX trail stub and process probing need a POSIX host");
    return;
  }

  // Arrange
  const dir = mkdtempSync(join(tmpdir(), "origa-trail-pair-"));
  const bin = join(dir, "bin");
  const foreignFixture = join(dir, "foreign-fixture");
  mkdirSync(bin);
  mkdirSync(foreignFixture);
  const stub = join(bin, "trail");
  writeFileSync(
    stub,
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

  const ownPort = await freePort();
  let foreignPort = await freePort();
  while (foreignPort === ownPort) foreignPort = await freePort();

  const pidFile = join(end2endRoot, ".trailbase.pid");
  const previousPid = existsSync(pidFile)
    ? readFileSync(pidFile, "utf8")
    : null;
  const foreign = spawn("sleep", ["120"], {
    cwd: foreignFixture,
    argv0: `trail run --dev --address 127.0.0.1:${foreignPort}`,
    stdio: "ignore",
  });
  await once(foreign, "spawn");

  const env = {
    ...process.env,
    PATH: `${bin}${delimiter}${process.env.PATH ?? ""}`,
    E2E_TRAILBASE_PORT: String(ownPort),
    TRAIL_STUB_ADDRESS: `127.0.0.1:${ownPort}`,
  };

  let ownPid: number | null = null;
  try {
    // Act
    const start = spawn("npm", ["run", "trailbase:start"], {
      cwd: end2endRoot,
      env,
      stdio: "ignore",
    });
    const [startCode] = await once(start, "exit");
    assert.equal(startCode, 0, "trailbase:start must exit successfully");
    assert.ok(
      existsSync(pidFile),
      "trailbase:start must record this checkout's pid",
    );
    ownPid = Number(readFileSync(pidFile, "utf8").trim());
    assert.ok(Number.isInteger(ownPid) && ownPid > 0);
    assert.ok(
      await waitUntil(() => isListening(ownPort), 5000),
      "trailbase:start must listen on the derived port",
    );

    const stop = spawn("npm", ["run", "trailbase:stop"], {
      cwd: end2endRoot,
      env,
      stdio: "ignore",
    });
    const [stopCode] = await once(stop, "exit");
    assert.equal(stopCode, 0, "trailbase:stop must exit successfully");

    // Assert
    assert.ok(
      await waitUntil(async () => !(await isListening(ownPort)), 5000),
      "trailbase:stop must release the derived port",
    );
    assert.ok(
      !isAlive(ownPid),
      "trailbase:stop must kill the process started by start",
    );
    assert.ok(
      foreign.pid !== undefined && isAlive(foreign.pid),
      "another checkout must survive",
    );
  } finally {
    if (ownPid !== null && isAlive(ownPid)) process.kill(ownPid, "SIGKILL");
    if (foreign.exitCode === null && foreign.signalCode === null)
      foreign.kill("SIGKILL");
    if (previousPid === null) rmSync(pidFile, { force: true });
    else writeFileSync(pidFile, previousPid);
    rmSync(dir, { recursive: true, force: true });
  }
});
