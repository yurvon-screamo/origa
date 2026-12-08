import assert from "node:assert/strict";
import { registerHooks } from "node:module";
import { mock, test } from "node:test";

const end2endRoot = new URL("../", import.meta.url).href;
registerHooks({
  resolve(specifier, context, nextResolve) {
    const parent = context.parentURL ?? "";
    if (
      specifier.startsWith(".") &&
      !/\.[cm]?[jt]s$/i.test(specifier) &&
      parent.startsWith(end2endRoot) &&
      !parent.includes("/node_modules/")
    ) {
      return nextResolve(`${specifier}.ts`, context);
    }
    return nextResolve(specifier, context);
  },
});

interface Call {
  command: string;
  args: string[];
  options: unknown;
}

let calls: Call[] = [];
let failure: {
  status: number | null;
  stderr: string;
  error?: Error;
  signal?: NodeJS.Signals | null;
} | null = null;

mock.module("node:child_process", {
  namedExports: {
    spawnSync: (command: string, args: string[], options: unknown) => {
      calls.push({ command, args, options });
      if (failure) {
        return {
          status: failure.status,
          stderr: failure.stderr,
          error: failure.error,
          signal: failure.signal ?? null,
        };
      }
      return { status: 0, stderr: "" };
    },
  },
});

const { setAdminPassword } = await import("./admin-password.ts");

function setupEnv(password?: string): void {
  process.env.ORIGA_ADMIN_EMAIL = "admin@localhost";
  if (password === undefined) {
    delete process.env.ORIGA_ADMIN_PASSWORD;
  } else {
    process.env.ORIGA_ADMIN_PASSWORD = password;
  }
  calls = [];
  failure = null;
}

test("setAdminPassword passes the credentials as CLI arguments", () => {
  setupEnv("s3cr3t");

  setAdminPassword();

  assert.equal(calls.length, 1);
  assert.equal(calls[0].command, "trail");
  assert.deepEqual(calls[0].args, [
    "user",
    "change-password",
    "admin@localhost",
    "s3cr3t",
  ]);
});

test("setAdminPassword is fatal on a CLI failure and does not print the password", () => {
  setupEnv("s3cr3t");
  failure = { status: 1, stderr: "permission denied" };

  assert.throws(
    () => setAdminPassword(),
    (error: unknown) => {
      const message = error instanceof Error ? error.message : String(error);
      assert.match(message, /admin@localhost/);
      assert.match(message, /trail exited with 1: permission denied/);
      assert.doesNotMatch(message, /s3cr3t/);
      return true;
    },
  );
});

test("setAdminPassword reports why the CLI could not start", () => {
  setupEnv("s3cr3t");
  failure = {
    status: null,
    stderr: "",
    error: new Error("spawnSync trail ENOENT"),
  };

  assert.throws(
    () => setAdminPassword(),
    (error: unknown) => {
      const message = error instanceof Error ? error.message : String(error);
      assert.match(message, /Error: spawnSync trail ENOENT/);
      assert.doesNotMatch(message, /unknown/);
      return true;
    },
  );
});

test("setAdminPassword reports a CLI timeout", () => {
  setupEnv("s3cr3t");
  failure = {
    status: null,
    stderr: "",
    error: new Error("spawnSync trail ETIMEDOUT"),
  };

  assert.throws(() => setAdminPassword(), /Error: spawnSync trail ETIMEDOUT/);
});

test("setAdminPassword names the signal when the CLI is killed", () => {
  setupEnv("s3cr3t");
  failure = {
    status: null,
    stderr: "probe: killed mid-run",
    signal: "SIGKILL",
  };

  assert.throws(
    () => setAdminPassword(),
    (error: unknown) => {
      const message = error instanceof Error ? error.message : String(error);
      assert.match(message, /trail was killed by signal SIGKILL/);
      assert.match(message, /probe: killed mid-run/);
      assert.doesNotMatch(message, /exited with null/);
      return true;
    },
  );
});

test("setAdminPassword redacts the password from stderr", () => {
  setupEnv("s3cr3t");
  failure = { status: 1, stderr: "trail used s3cr3t and failed" };

  assert.throws(
    () => setAdminPassword(),
    (error: unknown) => {
      const message = error instanceof Error ? error.message : String(error);
      assert.match(message, /\[redacted\] and failed/);
      assert.doesNotMatch(message, /s3cr3t/);
      return true;
    },
  );
});

test("setAdminPassword refuses to run without a password", () => {
  setupEnv();

  assert.throws(() => setAdminPassword(), /ORIGA_ADMIN_PASSWORD is not set/);
  assert.equal(calls.length, 0);
});
