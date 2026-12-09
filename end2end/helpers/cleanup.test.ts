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

const state = {
  users: [] as { id: string; email: string }[],
  deleteFailures: new Set<string>(),
  count: 0,
  countStatus: 200,
  deleteStatus: 200,
  keepRows: false,
};

function reset(): void {
  state.users = [];
  state.deleteFailures.clear();
  state.count = 0;
  state.countStatus = 200;
  state.deleteStatus = 200;
  state.keepRows = false;
}

function fakeResponse(ok: boolean, status: number, data: unknown): Response {
  return {
    ok,
    status,
    json: async () => data,
  } as Response;
}

mock.module("../fixtures/admin.ts", {
  namedExports: {
    listAllTestUsers: async () => state.users,
    deleteTestUserWithRetry: async (
      _token: string,
      _csrfToken: string,
      _id: string,
      email: string,
    ) => {
      if (state.deleteFailures.has(email)) {
        throw new Error(`delete rejected for ${email}`);
      }
    },
  },
});

mock.module("../config.ts", {
  namedExports: { getTrailBaseUrl: () => "http://127.0.0.1:4000" },
});

mock.module("./http.ts", {
  namedExports: {
    fetchWithTimeout: async (_url: string, init: RequestInit) => {
      const query = JSON.parse(String(init.body)).query as string;
      if (query.startsWith("SELECT COUNT")) {
        return fakeResponse(state.countStatus === 200, state.countStatus, {
          rows: [[{ Integer: state.count }]],
        });
      }
      if (state.deleteStatus !== 200) {
        return fakeResponse(false, state.deleteStatus, {});
      }
      if (!state.keepRows) state.count = 0;
      return fakeResponse(true, 200, {});
    },
  },
});

mock.method(console, "log", () => undefined);

const { cleanupOrphanedAccountsWithToken } = await import("./cleanup.ts");

test("cleanup fails with the count and addresses of undeleted accounts", async () => {
  reset();
  state.users = [
    { id: "1", email: "e2e-one@origa.local" },
    { id: "2", email: "e2e-two@origa.local" },
  ];
  state.deleteFailures.add("e2e-two@origa.local");

  await assert.rejects(
    cleanupOrphanedAccountsWithToken("global-setup", "token", "csrf"),
    (error: unknown) => {
      const message = error instanceof Error ? error.message : String(error);
      assert.match(message, /1 of 2 orphaned accounts were not deleted/);
      assert.match(message, /e2e-two@origa.local: delete rejected/);
      return true;
    },
  );
});

test("cleanup resolves when every orphaned account is deleted", async () => {
  reset();
  state.users = [{ id: "1", email: "e2e-one@origa.local" }];

  await cleanupOrphanedAccountsWithToken("global-setup", "token", "csrf");
});

test("cleanup fails loudly when orphaned records cannot be counted", async () => {
  reset();
  state.countStatus = 500;

  await assert.rejects(
    cleanupOrphanedAccountsWithToken("global-setup", "token", "csrf"),
    /failed to count orphaned user records: 500/,
  );
});

test("cleanup fails loudly when the orphaned-record delete is rejected", async () => {
  reset();
  state.count = 3;
  state.deleteStatus = 500;

  await assert.rejects(
    cleanupOrphanedAccountsWithToken("global-setup", "token", "csrf"),
    /failed to delete 3 orphaned user records: 500/,
  );
});

test("cleanup fails when the delete succeeds but leaves orphaned records", async () => {
  reset();
  state.count = 3;
  state.keepRows = true;

  await assert.rejects(
    cleanupOrphanedAccountsWithToken("global-setup", "token", "csrf"),
    /3 of 3 orphaned user records were not deleted/,
  );
});
