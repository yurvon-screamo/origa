import assert from "node:assert/strict";
import { existsSync, mkdirSync, mkdtempSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { test } from "node:test";

import {
  cleanup,
  createSandbox,
  freePort,
  pairEnv,
  runScriptCaptured,
} from "./trail-pair-harness.ts";

test("start names the missing trail binary", async (t) => {
  if (process.platform === "win32") {
    t.skip("the POSIX shell needs a POSIX host");
    return;
  }

  const dir = mkdtempSync(join(tmpdir(), "origa-trail-missing-"));
  const sandbox = createSandbox(dir);
  const emptyBin = join(dir, "empty-bin");
  mkdirSync(emptyBin);
  const port = await freePort();
  const env = {
    ...pairEnv(emptyBin, port),
    PATH: `${emptyBin}:${dirname(process.execPath)}`,
  };

  try {
    const failed = runScriptCaptured("trailbase:start", sandbox, env);
    assert.notEqual(failed.code, 0);
    assert.match(failed.output, /cannot spawn 'trail'.*PATH/);
    assert.ok(!existsSync(sandbox.pidFile));
  } finally {
    cleanup(dir, []);
  }
});
