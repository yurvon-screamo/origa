import assert from "node:assert/strict";
import { createServer } from "node:net";
import { test } from "node:test";

import { assertPortAvailable, PortInUseError } from "./ports.ts";

test("an occupied port fails with a remedy-bearing error", async () => {
  const holder = createServer();
  await new Promise<void>((resolve) =>
    holder.listen({ host: "127.0.0.1", port: 0 }, resolve),
  );
  const address = holder.address();
  assert.ok(address && typeof address !== "string");

  try {
    await assert.rejects(
      assertPortAvailable(address.port),
      (error: unknown) =>
        error instanceof PortInUseError &&
        error.port === address.port &&
        /E2E_\*_PORT/.test(error.message),
    );
  } finally {
    await new Promise<void>((resolve, reject) =>
      holder.close((error) => (error ? reject(error) : resolve())),
    );
  }
});

test("a free port is accepted", async () => {
  const probe = createServer();
  await new Promise<void>((resolve) =>
    probe.listen({ host: "127.0.0.1", port: 0 }, resolve),
  );
  const address = probe.address();
  assert.ok(address && typeof address !== "string");
  await new Promise<void>((resolve, reject) =>
    probe.close((error) => (error ? reject(error) : resolve())),
  );

  await assertPortAvailable(address.port);
});
