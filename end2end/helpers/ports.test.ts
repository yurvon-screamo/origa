import assert from "node:assert/strict";
import { createServer } from "node:net";
import { test } from "node:test";

import {
  assertPortAvailable,
  PortInUseError,
  waitForPortAvailable,
} from "./ports.ts";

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

test("a port still held after the budget fails loudly", async () => {
  const holder = createServer();
  await new Promise<void>((resolve) =>
    holder.listen({ host: "127.0.0.1", port: 0 }, resolve),
  );
  const address = holder.address();
  assert.ok(address && typeof address !== "string");
  try {
    await assert.rejects(
      waitForPortAvailable(address.port, 2, 10),
      PortInUseError,
    );
  } finally {
    await new Promise<void>((resolve, reject) =>
      holder.close((error) => (error ? reject(error) : resolve())),
    );
  }
});

test("a stale process releasing the port during the budget unblocks the run", async () => {
  const holder = createServer();
  await new Promise<void>((resolve) =>
    holder.listen({ host: "127.0.0.1", port: 0 }, resolve),
  );
  const address = holder.address();
  assert.ok(address && typeof address !== "string");

  const waiting = waitForPortAvailable(address.port, 20, 20);
  const release = setTimeout(() => holder.close(), 60);
  try {
    await waiting;
  } finally {
    clearTimeout(release);
    if (holder.listening) {
      await new Promise<void>((resolve, reject) =>
        holder.close((error) => (error ? reject(error) : resolve())),
      );
    }
  }
});
