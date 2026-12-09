import assert from "node:assert/strict";
import { test } from "node:test";

import {
  APP_SERVER_TIMEOUT,
  TRAILBASE_PORT,
  parseTimeout,
  resolveE2ePorts,
} from "./config.ts";

test("parseTimeout accepts positive milliseconds as number and string", () => {
  assert.equal(parseTimeout("E2E_APP_SERVER_TIMEOUT", 1500), 1500);
  assert.equal(parseTimeout("E2E_APP_SERVER_TIMEOUT", "3600000"), 3600000);
});

test("parseTimeout rejects zero, negative, non-finite and garbage", () => {
  const rejected: Array<string | number> = [
    0,
    -1,
    "0",
    "-5",
    Number.NaN,
    Infinity,
    "abc",
    "",
  ];
  for (const raw of rejected) {
    assert.throws(
      () => parseTimeout("E2E_APP_SERVER_TIMEOUT", raw),
      /должно быть положительным числом миллисекунд/,
      `raw: ${String(raw)}`,
    );
  }
});

test("APP_SERVER_TIMEOUT resolves the shared startup default without an override", () => {
  // The unit run has no E2E_APP_SERVER_TIMEOUT in its environment, so the
  // constant must carry the hour ceiling shared by both playwright configs.
  assert.equal(APP_SERVER_TIMEOUT, 3_600_000);
});

test("two different checkouts get different default port trios", () => {
  // The slot is a hash of the checkout path; search a pair that lands in
  // different slots instead of pinning one hash value.
  const first = resolveE2ePorts({}, "/repo/checkout-0");
  let second = first;
  for (let index = 1; index < 500; index++) {
    second = resolveE2ePorts({}, `/repo/checkout-${index}`);
    if (second.trailbase !== first.trailbase) break;
  }
  assert.notEqual(first.trailbase, second.trailbase);
  assert.notEqual(first.app, second.app);
  assert.notEqual(first.cdn, second.cdn);
});

test("explicit E2E_*_PORT values win over the derived defaults", () => {
  const ports = resolveE2ePorts(
    {
      E2E_TRAILBASE_PORT: "14000",
      E2E_CDN_PORT: "18080",
      E2E_APP_PORT: "11420",
    },
    "/repo/checkout-0",
  );

  assert.deepEqual(ports, {
    trailbase: 14000,
    cdn: 18080,
    app: 11420,
  });
});

test("CI keeps the canonical ports baked into its jobs", () => {
  assert.deepEqual(resolveE2ePorts({ CI: "true" }, "/repo/checkout-0"), {
    trailbase: 4000,
    cdn: 8080,
    app: 1420,
  });
});

test("equal service ports are a loud error, not a silent fallback", () => {
  assert.throws(
    () =>
      resolveE2ePorts(
        {
          E2E_TRAILBASE_PORT: "14000",
          E2E_CDN_PORT: "14000",
          E2E_APP_PORT: "11420",
        },
        "/repo/checkout-0",
      ),
    /порты сервисов коллидируют/,
  );
});

test("TRAILBASE_PORT is the resolved constant of this checkout", () => {
  assert.equal(TRAILBASE_PORT, resolveE2ePorts().trailbase);
});
