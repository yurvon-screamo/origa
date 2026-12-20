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
  type FrameVerdict,
  type StoreProof,
} from "./proof.ts";

function verdict(overrides: Partial<FrameVerdict> = {}): FrameVerdict {
  return {
    changed: false,
    pixelDigest: "c".repeat(64),
    basePixelDigest: "d".repeat(64),
    captureCommit: "a".repeat(40),
    baseCommit: "b".repeat(40),
    capturedAt: "2026-12-09T00:00:00.000Z",
    ...overrides,
  };
}

function proof(frames: StoreProof["frames"] = {}): StoreProof {
  return {
    schema: 2,
    scope: "full",
    capturedAt: "2026-12-09T00:00:00.000Z",
    frames,
  };
}

const KEY = proofFrameKey({
  scenario: "home",
  screen: "home",
  viewport: "desktop",
  locale: "ru-RU",
});

test("a written proof round-trips through the reader", async () => {
  const dir = await mkdtemp(join(tmpdir(), "proof-rw-"));
  const path = join(dir, "issue-2182.json");
  try {
    await writeStoreProof(path, proof({ [KEY]: verdict() }));
    assert.deepEqual(await readStoreProof(path), proof({ [KEY]: verdict() }));
  } finally {
    await rm(dir, { recursive: true, force: true });
  }
});

test("a legacy schema 1 proof normalizes to per-frame verdicts", async () => {
  const dir = await mkdtemp(join(tmpdir(), "proof-legacy-"));
  const path = join(dir, "issue-2182.json");
  try {
    await writeFile(
      path,
      `${JSON.stringify({
        schema: 1,
        scope: "partial",
        captureCommit: "a".repeat(40),
        baseCommit: "b".repeat(40),
        capturedAt: "2026-12-09T00:00:00.000Z",
        frames: { [KEY]: { changed: true, pixelDigest: "c".repeat(64) } },
      })}\n`,
    );
    const normalized = await readStoreProof(path);
    assert.equal(normalized?.schema, 2);
    assert.equal(normalized?.scope, "partial");
    assert.deepEqual(
      normalized?.frames[KEY],
      verdict({ changed: true, basePixelDigest: "" }),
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
    await writeFile(
      path,
      JSON.stringify(
        proof({ [KEY]: { ...verdict(), basePixelDigest: "short" } }),
      ),
    );
    await assert.rejects(readStoreProof(path), /invalid proof frame/);
    assert.equal(await readStoreProof(join(dir, "absent.json")), null);
  } finally {
    await rm(dir, { recursive: true, force: true });
  }
});

test("a proof missing capturedAt at the root or in a verdict is invalid", async () => {
  const dir = await mkdtemp(join(tmpdir(), "proof-captured-at-"));
  const path = join(dir, "issue-2182.json");
  try {
    const schema2 = { ...proof({ [KEY]: verdict() }) } as Record<
      string,
      unknown
    >;
    delete schema2.capturedAt;
    await writeFile(path, JSON.stringify(schema2));
    await assert.rejects(readStoreProof(path), /invalid proof/);
    await writeFile(
      path,
      JSON.stringify({ ...proof({ [KEY]: verdict() }), capturedAt: "" }),
    );
    await assert.rejects(readStoreProof(path), /invalid proof/);
    const frame = verdict();
    delete (frame as unknown as Record<string, unknown>).capturedAt;
    await writeFile(path, JSON.stringify(proof({ [KEY]: frame })));
    await assert.rejects(readStoreProof(path), /invalid proof frame/);
    const legacy = {
      schema: 1,
      scope: "full",
      captureCommit: "a".repeat(40),
      baseCommit: "b".repeat(40),
      frames: { [KEY]: { changed: false, pixelDigest: "c".repeat(64) } },
    };
    await writeFile(path, `${JSON.stringify(legacy)}\n`);
    await assert.rejects(readStoreProof(path), /invalid proof/);
    await writeFile(path, `${JSON.stringify({ ...legacy, capturedAt: "" })}\n`);
    await assert.rejects(readStoreProof(path), /invalid proof/);
  } finally {
    await rm(dir, { recursive: true, force: true });
  }
});

test("the same frame in one round must carry the same verdict", () => {
  const round = {
    captureCommit: "a".repeat(40),
    baseCommit: "b".repeat(40),
  };
  const first = proof({ [KEY]: verdict(round) });
  const second = proof({ [KEY]: verdict(round) });
  const merged = mergeProof(first, second);
  assert.deepEqual(merged.frames, first.frames);
  const conflicting = proof({
    [KEY]: verdict({ ...round, changed: true, pixelDigest: "d".repeat(64) }),
  });
  assert.throws(
    () => mergeProof(first, conflicting),
    /conflicting proof verdict/,
  );
});

test("a later round on the same base replaces the verdict with new pixels", () => {
  const older = proof({
    [KEY]: verdict({
      captureCommit: "a".repeat(40),
      baseCommit: "b".repeat(40),
    }),
  });
  const newer = proof({
    [KEY]: verdict({
      changed: true,
      pixelDigest: "e".repeat(64),
      captureCommit: "1".repeat(40),
      baseCommit: "b".repeat(40),
      capturedAt: "2026-12-10T00:00:00.000Z",
    }),
  });
  const merged = mergeProof(older, newer);
  assert.deepEqual(merged.frames[KEY], newer.frames[KEY]);
});

test("the same capture commit on a new base replaces the verdict", () => {
  const older = proof({
    [KEY]: verdict({
      captureCommit: "a".repeat(40),
      baseCommit: "b".repeat(40),
    }),
  });
  const newer = proof({
    [KEY]: verdict({
      changed: true,
      pixelDigest: "e".repeat(64),
      captureCommit: "a".repeat(40),
      baseCommit: "f".repeat(40),
      capturedAt: "2026-12-10T00:00:00.000Z",
    }),
  });
  const merged = mergeProof(older, newer);
  assert.deepEqual(merged.frames[KEY], newer.frames[KEY]);
});

test("a verdict from a newer base replaces the older anchor for its frame", () => {
  const older = proof({ [KEY]: verdict() });
  const newer = proof({
    [KEY]: verdict({
      changed: true,
      pixelDigest: "e".repeat(64),
      baseCommit: "f".repeat(40),
      captureCommit: "1".repeat(40),
      capturedAt: "2026-12-10T00:00:00.000Z",
    }),
  });
  const merged = mergeProof(older, newer);
  assert.deepEqual(merged.frames[KEY], newer.frames[KEY]);
  assert.equal(merged.capturedAt, "2026-12-10T00:00:00.000Z");
});

test("only a scope change makes a proof stale", () => {
  const base = proof();
  assert.equal(
    staleProofReason(null, "d".repeat(40), "e".repeat(40), "full"),
    null,
  );
  assert.equal(
    staleProofReason(base, "d".repeat(40), "e".repeat(40), "full"),
    null,
  );
  assert.match(
    staleProofReason(
      base,
      base.frames[KEY]?.captureCommit ?? "",
      "",
      "partial",
    ) ?? "",
    /another scope/,
  );
});

test("runs with different scopes cannot be merged", () => {
  const other = { ...proof(), scope: "partial" as const };
  assert.throws(() => mergeProof(proof(), other), /disagree on scope/);
});
