import assert from "node:assert/strict";
import { mkdtemp, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";

import {
  mergeProof,
  proofFrameKey,
  readStoreProof,
  staleProofReason,
  writeStoreProof,
  type StoreProof,
} from "./proof.ts";

function proof(frames: StoreProof["frames"] = {}): StoreProof {
  return {
    schema: 1,
    scope: "full",
    captureCommit: "a".repeat(40),
    baseCommit: "b".repeat(40),
    capturedAt: "2026-12-09T00:00:00.000Z",
    frames,
  };
}

test("a written proof round-trips through the reader", async () => {
  const dir = await mkdtemp(join(tmpdir(), "proof-rw-"));
  const path = join(dir, "issue-2182.json");
  const verdict = { changed: true, pixelDigest: "c".repeat(64) };
  try {
    await writeStoreProof(
      path,
      proof({
        [proofFrameKey({
          scenario: "home",
          screen: "home",
          viewport: "desktop",
          locale: "ru-RU",
        })]: verdict,
      }),
    );
    assert.deepEqual(
      await readStoreProof(path),
      proof({
        [proofFrameKey({
          scenario: "home",
          screen: "home",
          viewport: "desktop",
          locale: "ru-RU",
        })]: verdict,
      }),
    );
  } finally {
    await rm(dir, { recursive: true, force: true });
  }
});

test("a damaged proof is an error, not an empty verdict", async () => {
  const dir = await mkdtemp(join(tmpdir(), "proof-bad-"));
  const path = join(dir, "issue-2182.json");
  try {
    await writeFile(path, JSON.stringify({ ...proof(), scope: "wrong" }));
    await assert.rejects(readStoreProof(path), /invalid proof/);
    assert.equal(await readStoreProof(join(dir, "absent.json")), null);
  } finally {
    await rm(dir, { recursive: true, force: true });
  }
});

test("the same frame in two runs must carry the same verdict", () => {
  const key = proofFrameKey({
    scenario: "home",
    screen: "home",
    viewport: "desktop",
    locale: "ru-RU",
  });
  const first = proof({
    [key]: { changed: false, pixelDigest: "c".repeat(64) },
  });
  const second = proof({
    [key]: { changed: false, pixelDigest: "c".repeat(64) },
  });
  const merged = mergeProof(first, second);
  assert.deepEqual(merged.frames, first.frames);
  const conflicting = proof({
    [key]: { changed: true, pixelDigest: "d".repeat(64) },
  });
  assert.throws(
    () => mergeProof(first, conflicting),
    /conflicting proof verdict/,
  );
});

test("a stale proof is detected by capture, base and scope", () => {
  const base = proof();
  assert.equal(
    staleProofReason(null, base.captureCommit, base.baseCommit, "full"),
    null,
  );
  assert.equal(
    staleProofReason(base, base.captureCommit, base.baseCommit, "full"),
    null,
  );
  assert.match(
    staleProofReason(base, "d".repeat(40), base.baseCommit, "full") ?? "",
    /another capture, base or scope/,
  );
  assert.match(
    staleProofReason(base, base.captureCommit, "e".repeat(40), "full") ?? "",
    /another capture, base or scope/,
  );
  assert.match(
    staleProofReason(base, base.captureCommit, base.baseCommit, "partial") ??
      "",
    /another capture, base or scope/,
  );
});

test("runs from different checkouts cannot be merged", () => {
  const other = { ...proof(), baseCommit: "e".repeat(40) };
  assert.throws(() => mergeProof(proof(), other), /disagree/);
});
