import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdir, mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { deflateSync } from "node:zlib";

import { applySelectiveCapture } from "./capture-selective.ts";
import {
  pixelDigest,
  readProof,
  sha256Hex,
  stampProof,
  type ShotEntry,
} from "./manifest.ts";
import { isRenderNoise, pixelDifference } from "./png-pixels.ts";
import type { StoreProof } from "./proof.ts";

// origa#3235: a scoped frame can meet both branches of a selective capture
// at once. The rasterizer jitters (render noise, the frame keeps the bytes
// of its base) and the carrier digest moved (restamp). The frame written to
// the tree must carry the stamp of this run, otherwise the delivery gate
// stays red on the stale digest after a round that reported it fixed.

const CAPTURE = "b".repeat(40);

function crc32(buf: Buffer): number {
  let c: number;
  const table: number[] = [];
  for (let n = 0; n < 256; n++) {
    c = n;
    for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
    table[n] = c >>> 0;
  }
  let crc = 0xffffffff;
  for (const byte of buf) crc = table[(crc ^ byte) & 0xff] ^ (crc >>> 8);
  return (crc ^ 0xffffffff) >>> 0;
}

/** Minimal PNG encoder: 8-bit RGB, filter 0, one flat colour, the top-left
 * pixel one level brighter (a single noisy pixel of a 200×200 frame). */
function noisyRgb(corner: number): Buffer {
  const width = 200;
  const height = 200;
  const chunk = (type: string, data: Buffer) => {
    const out = Buffer.alloc(12 + data.length);
    out.writeUInt32BE(data.length, 0);
    out.write(type, 4, "latin1");
    data.copy(out, 8);
    out.writeUInt32BE(
      crc32(Buffer.concat([Buffer.from(type, "latin1"), data])),
      8 + data.length,
    );
    return out;
  };
  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(width, 0);
  ihdr.writeUInt32BE(height, 4);
  ihdr[8] = 8;
  ihdr[9] = 2;
  const raw = Buffer.alloc(height * (width * 3 + 1), 100);
  raw[0] = 0;
  for (let y = 1; y < height; y++) raw[y * (width * 3 + 1)] = 0;
  for (let c = 0; c < 3; c++) raw[1 + c] = corner;
  return Buffer.concat([
    Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]),
    chunk("IHDR", ihdr),
    chunk("IDAT", deflateSync(raw)),
    chunk("IEND", Buffer.alloc(0)),
  ]);
}

function stamped(corner: number, sourceDigest: string): Buffer {
  return stampProof(noisyRgb(corner), {
    schema: 1,
    commit: CAPTURE,
    screen: "home",
    sourceDigest,
  });
}

test("a noisy frame with a moved carrier digest is restamped with the bytes of this run", async () => {
  const root = await mkdtemp(join(tmpdir(), "capture-restamp-noise-"));
  try {
    const git = (...args: string[]) =>
      execFileSync("git", ["-C", root, ...args], { encoding: "utf-8" }).trim();
    git("init", "-q", "-b", "master");
    git("config", "user.name", "Capture Test");
    git("config", "user.email", "capture@test.local");

    const key = "home--home--desktop--ru-RU";
    const frameDir = join(
      root,
      "end2end/documentation/features/home/screenshots",
    );
    const proofPath = "docs/store-screenshots/proofs/issue-3235.json";
    const base = stamped(100, "a".repeat(64));
    const current = stamped(101, "b".repeat(64));
    // The precondition of the pin: the pair is render noise, and the stamp
    // of the base carries another carrier digest than the run.
    assert.ok(isRenderNoise(pixelDifference(current, base)));
    assert.notEqual(
      readProof(current)?.sourceDigest,
      readProof(base)?.sourceDigest,
    );

    await mkdir(frameDir, { recursive: true });
    await writeFile(join(frameDir, `${key}.png`), base);
    git("add", "end2end");
    git("commit", "-q", "-m", "base");
    const baseCommit = git("rev-parse", "HEAD");
    const currentFile = join(root, "current.png");
    await writeFile(currentFile, current);

    const entry: ShotEntry = {
      scenario: "home",
      title: "Home",
      screen: "home",
      route: "/home",
      viewport: "desktop",
      locale: "ru-RU",
      width: 200,
      height: 200,
      fullPage: false,
      bytes: current.length,
      sha256: sha256Hex(current),
      file: currentFile,
      capturedAt: "2026-12-29T00:00:00.000Z",
      commit: CAPTURE,
      baseURL: "http://localhost:1420",
      cdnBaseUrl: "http://localhost:8080",
    };
    const result = await applySelectiveCapture({
      repoRoot: root,
      baseRef: "HEAD",
      baseCommit,
      captureCommit: CAPTURE,
      proofPath,
      scope: "full",
      entries: [entry],
    });

    assert.deepEqual(result.restamps, [key]);
    assert.deepEqual(result.changed, [key]);
    const written = await readFile(join(frameDir, `${key}.png`));
    assert.deepEqual(written, current);
    assert.equal(readProof(written)?.sourceDigest, "b".repeat(64));
    const proofText = await readFile(join(root, proofPath), "utf-8");
    const verdict = (JSON.parse(proofText) as StoreProof).frames[key];
    assert.ok(verdict);
    assert.equal(verdict.changed, true);
    assert.equal(verdict.pixelDigest, pixelDigest(current));
  } finally {
    await rm(root, { recursive: true, force: true });
  }
});
