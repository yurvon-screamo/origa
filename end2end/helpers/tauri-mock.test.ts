import assert from "node:assert/strict";
import { test } from "node:test";

import type { BrowserContext, Page } from "@playwright/test";

import {
  KNOWN_INVOKES,
  assertNoUnknownInvokes,
  installTauriMock,
  type TauriMockWindow,
} from "./tauri-mock.ts";

type InitScript = (arg: {
  currentDeepLink: string;
  pkceVerifier?: string;
  knownInvokes: readonly string[];
}) => void;

type MockWindow = TauriMockWindow & {
  __TAURI__: {
    core: {
      invoke: (
        cmd: string,
        args?: { key?: string; value?: string },
      ) => Promise<unknown>;
    };
  };
};

interface BootedMock {
  win: MockWindow;
  arg: {
    currentDeepLink: string;
    pkceVerifier?: string;
    knownInvokes: readonly string[];
  };
}

/** Runs the browser-side init script against a fake window in Node. */
async function boot(
  options: Parameters<typeof installTauriMock>[1] = {},
): Promise<BootedMock> {
  let script: InitScript | null = null;
  let arg: BootedMock["arg"] | null = null;
  const context = {
    addInitScript: async (fn: InitScript, data: BootedMock["arg"]) => {
      script = fn;
      arg = data;
    },
  };
  await installTauriMock(context as unknown as BrowserContext, options);
  if (script === null || arg === null) {
    throw new Error("installTauriMock did not register an init script");
  }

  const holder = globalThis as unknown as { window?: unknown };
  const previous = holder.window;
  const win = {} as MockWindow;
  holder.window = win;
  try {
    (script as InitScript)(arg);
  } finally {
    holder.window = previous;
  }
  return { win, arg };
}

/** A page whose evaluate reads the mock handle the boot script created. */
function fakePage(win: TauriMockWindow): Page {
  return {
    evaluate: async () => win.__tauriMock.unknownInvokes,
  } as unknown as Page;
}

test("the explicit command table covers every invoke the mock models", () => {
  assert.deepEqual(
    [...KNOWN_INVOKES],
    [
      "get_current_deep_link",
      "auth_store_get",
      "auth_store_set",
      "auth_store_delete",
      "is_store_build",
      "check_for_update",
      "share_listener_ready",
      "get_pending_share",
      "jni_selftest_probe",
    ],
  );
});

test("known commands resolve with their modeled values", async () => {
  const { win, arg } = await boot({
    currentDeepLink: "origa://auth/callback?code=x",
    pkceVerifier: "verifier",
  });
  const invoke = win.__TAURI__.core.invoke;

  assert.deepEqual(arg.knownInvokes, KNOWN_INVOKES);
  assert.equal(
    await invoke("get_current_deep_link"),
    "origa://auth/callback?code=x",
  );
  assert.equal(
    await invoke("auth_store_get", { key: "pkce_verifier" }),
    "verifier",
  );
  await invoke("auth_store_set", { key: "session", value: "s" });
  assert.equal(await invoke("auth_store_get", { key: "session" }), "s");
  await invoke("auth_store_delete", { key: "session" });
  assert.equal(await invoke("auth_store_get", { key: "session" }), null);
  // Boot probes of the updater and share-intake are modeled too: CI caught
  // these four commands silently returning null before the strict gate.
  assert.equal(await invoke("is_store_build"), false);
  for (const cmd of [
    "check_for_update",
    "share_listener_ready",
    "get_pending_share",
  ]) {
    assert.equal(await invoke(cmd), null);
  }
  // The JNI probe resolves with the native ok-payload (uwuwu#2461), not null.
  assert.equal(
    await invoke("jni_selftest_probe"),
    "SecureAuthKv=ok ShareBuffer=empty",
  );
  // Every name in the table must have its own handler: a name without one
  // is an unknown invoke, never a silent null.
  for (const cmd of KNOWN_INVOKES) await invoke(cmd);
  assert.deepEqual(win.__tauriMock.unknownInvokes, []);
});

test("an unknown command rejects and is recorded with its name", async () => {
  const { win } = await boot();
  const invoke = win.__TAURI__.core.invoke;

  await assert.rejects(invoke("plugin:new|do_thing"), (error: unknown) => {
    assert.ok(error instanceof Error);
    assert.equal(error.message, "unknown invoke: plugin:new|do_thing");
    return true;
  });
  assert.deepEqual(win.__tauriMock.unknownInvokes, ["plugin:new|do_thing"]);
  await assert.rejects(
    assertNoUnknownInvokes(fakePage(win)),
    /unknown invoke: plugin:new\|do_thing/,
  );
});

test("a clean mocked session passes the unknown-invoke gate", async () => {
  const { win } = await boot();
  await assertNoUnknownInvokes(fakePage(win));
});
