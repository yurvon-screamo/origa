import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdir, mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";

import { applySelectiveCapture } from "./capture-selective.ts";
import {
  pixelDigest,
  sha256Hex,
  stampProof,
  type ShotEntry,
} from "./manifest.ts";
import { readStoreProof, writeStoreProof } from "./proof.ts";
import { documentationDir, readFrames } from "./frames.ts";
import { minimalPng } from "./test-png.ts";

const CAPTURE = "b".repeat(40);

function entry(screen: string, file: string): ShotEntry {
  return {
    scenario: "home",
    title: "Home",
    screen,
    route: "/home",
    viewport: "desktop",
    locale: "ru-RU",
    width: 1,
    height: 1,
    fullPage: false,
    bytes: 0,
    sha256: sha256Hex(
      stampProof(minimalPng(screen === "changed" ? 2 : 1, 1), {
        schema: 1,
        commit: CAPTURE,
        screen,
      }),
    ),
    file,
    capturedAt: "2026-12-09T00:00:00.000Z",
    commit: CAPTURE,
    baseURL: "http://localhost:1420",
    cdnBaseUrl: "http://localhost:8080",
  };
}

test("a conflicting proof verdict is refused before any write", async () => {
  const root = await mkdtemp(join(tmpdir(), "selective-conflict-"));
  const out = await mkdtemp(join(tmpdir(), "selective-conflict-run-"));
  const git = (...args: string[]) =>
    execFileSync("git", ["-C", root, ...args], { encoding: "utf-8" }).trim();
  const proofPath = "docs/store-screenshots/proofs/issue-2182.json";
  try {
    git("init", "-q", "-b", "master");
    git("config", "user.name", "Capture Test");
    git("config", "user.email", "capture@test.local");
    const key = "home--home--desktop--ru-RU";
    const frameDir = join(
      root,
      "end2end/documentation/features/home/screenshots",
    );
    await mkdir(frameDir, { recursive: true });
    const baseline = minimalPng(1, 1);
    await writeFile(join(frameDir, `${key}.png`), baseline);
    git("add", "end2end");
    git("commit", "-q", "-m", "base");
    await writeStoreProof(join(root, proofPath), {
      schema: 1,
      scope: "full",
      captureCommit: CAPTURE,
      baseCommit: git("rev-parse", "HEAD"),
      capturedAt: "2026-12-10T00:00:00.000Z",
      frames: { [key]: { changed: false, pixelDigest: "f".repeat(64) } },
    });
    const file = join(out, "frame.png");
    await writeFile(
      file,
      stampProof(minimalPng(2, 1), {
        schema: 1,
        commit: CAPTURE,
        screen: "home",
      }),
    );

    await assert.rejects(
      applySelectiveCapture({
        repoRoot: root,
        baseRef: "HEAD",
        baseCommit: git("rev-parse", "HEAD~0"),
        captureCommit: CAPTURE,
        proofPath,
        scope: "full",
        entries: [entry("home", file)],
      }),
      /conflicting proof verdict/,
    );
    assert.deepEqual(await readFile(join(frameDir, `${key}.png`)), baseline);
  } finally {
    await rm(root, { recursive: true, force: true });
    await rm(out, { recursive: true, force: true });
  }
});

test("run entries from another commit are refused before any write", async () => {
  const root = await mkdtemp(join(tmpdir(), "selective-stale-"));
  const out = await mkdtemp(join(tmpdir(), "selective-stale-run-"));
  const git = (...args: string[]) =>
    execFileSync("git", ["-C", root, ...args], { encoding: "utf-8" }).trim();
  try {
    git("init", "-q", "-b", "master");
    git("config", "user.name", "Capture Test");
    git("config", "user.email", "capture@test.local");
    const key = "home--home--desktop--ru-RU";
    const frameDir = join(
      root,
      "end2end/documentation/features/home/screenshots",
    );
    await mkdir(frameDir, { recursive: true });
    await writeFile(join(frameDir, `${key}.png`), minimalPng(1, 1));
    git("add", "end2end");
    git("commit", "-q", "-m", "base");
    const png = stampProof(minimalPng(1, 1), {
      schema: 1,
      commit: CAPTURE,
      screen: "home",
    });
    const file = join(out, "other.png");
    await writeFile(file, png);
    const stale = { ...entry("home", file), commit: "d".repeat(40) };

    await assert.rejects(
      applySelectiveCapture({
        repoRoot: root,
        baseRef: "HEAD",
        baseCommit: git("rev-parse", "HEAD"),
        captureCommit: CAPTURE,
        proofPath: "docs/store-screenshots/proofs/issue-2182.json",
        scope: "full",
        entries: [stale],
      }),
      /another commit/,
    );
    assert.deepEqual(
      await readFile(join(frameDir, `${key}.png`)),
      minimalPng(1, 1),
    );
    assert.equal(
      await readFile(
        join(root, "docs/store-screenshots/proofs/issue-2182.json"),
      ).catch(() => null),
      null,
    );
  } finally {
    await rm(root, { recursive: true, force: true });
    await rm(out, { recursive: true, force: true });
  }
});

test("capture against a base rewrites only the changed frame and proof", async () => {
  const root = await mkdtemp(join(tmpdir(), "selective-capture-"));
  const out = await mkdtemp(join(tmpdir(), "selective-run-"));
  const git = (...args: string[]) =>
    execFileSync("git", ["-C", root, ...args], { encoding: "utf-8" }).trim();
  try {
    git("init", "-q", "-b", "master");
    git("config", "user.name", "Capture Test");
    git("config", "user.email", "capture@test.local");
    const key = "home--home--desktop--ru-RU";
    const frameDir = join(
      root,
      "end2end/documentation/features/home/screenshots",
    );
    const proofPath = "docs/store-screenshots/proofs/issue-2182.json";
    await mkdir(frameDir, { recursive: true });
    await writeFile(join(frameDir, `${key}.png`), minimalPng(1, 1));
    git("add", "end2end");
    git("commit", "-q", "-m", "base");
    const baseCommit = git("rev-parse", "HEAD");

    const same = stampProof(minimalPng(1, 1), {
      schema: 1,
      commit: CAPTURE,
      screen: "home",
    });
    const different = stampProof(minimalPng(2, 1), {
      schema: 1,
      commit: CAPTURE,
      screen: "changed",
    });
    const sameFile = join(out, "same.png");
    const differentFile = join(out, "different.png");
    await writeFile(sameFile, same);
    await writeFile(differentFile, different);

    const result = await applySelectiveCapture({
      repoRoot: root,
      baseRef: "HEAD",
      baseCommit,
      captureCommit: CAPTURE,
      proofPath,
      scope: "full",
      entries: [entry("home", sameFile), entry("changed", differentFile)],
    });

    assert.deepEqual(result.unchanged, [key]);
    assert.deepEqual(result.changed, ["home--changed--desktop--ru-RU"]);
    assert.deepEqual(
      await readFile(join(frameDir, `${key}.png`)),
      minimalPng(1, 1),
    );
    assert.deepEqual(
      await readFile(join(frameDir, "home--changed--desktop--ru-RU.png")),
      different,
    );
    const frames = await readFrames(documentationDir(root));
    assert.deepEqual(
      frames.map((row) => row.screen),
      ["changed", "home"],
    );
    assert.equal(
      frames.find((row) => row.screen === "changed")?.sha256,
      sha256Hex(different),
    );
    await assert.rejects(
      readFile(join(root, "docs/ui-screenshots/README.md"), "utf-8"),
    );

    const proof = await readStoreProof(join(root, proofPath));
    assert.equal(proof?.scope, "full");
    assert.equal(proof?.baseCommit, baseCommit);
    assert.equal(proof?.captureCommit, CAPTURE);
    assert.deepEqual(proof?.frames, {
      [key]: { changed: false, pixelDigest: pixelDigest(same) },
      "home--changed--desktop--ru-RU": {
        changed: true,
        pixelDigest: pixelDigest(different),
      },
    });
  } finally {
    await rm(root, { recursive: true, force: true });
    await rm(out, { recursive: true, force: true });
  }
});

test("capture against a legacy-path base proves the moved frame unchanged", async () => {
  // Bases predating the documentation contour (uwuwu#1844) keep the tracked
  // frame at docs/ui-screenshots/images/; the selective capture must find
  // it there so a pure-move PR proves pixels unchanged instead of changed.
  const root = await mkdtemp(join(tmpdir(), "selective-legacy-"));
  const out = await mkdtemp(join(tmpdir(), "selective-legacy-run-"));
  const git = (...args: string[]) =>
    execFileSync("git", ["-C", root, ...args], { encoding: "utf-8" }).trim();
  try {
    git("init", "-q", "-b", "master");
    git("config", "user.name", "Capture Test");
    git("config", "user.email", "capture@test.local");
    const key = "home--home--desktop--ru-RU";
    const legacyDir = join(root, "docs/ui-screenshots/images");
    await mkdir(legacyDir, { recursive: true });
    await writeFile(join(legacyDir, `${key}.png`), minimalPng(1, 1));
    git("add", "docs");
    git("commit", "-q", "-m", "legacy base");
    const baseCommit = git("rev-parse", "HEAD");

    const same = stampProof(minimalPng(1, 1), {
      schema: 1,
      commit: CAPTURE,
      screen: "home",
    });
    const sameFile = join(out, "same.png");
    await writeFile(sameFile, same);

    const result = await applySelectiveCapture({
      repoRoot: root,
      baseRef: "HEAD",
      baseCommit,
      captureCommit: CAPTURE,
      proofPath: "docs/store-screenshots/proofs/issue-1844.json",
      scope: "full",
      entries: [entry("home", sameFile)],
    });

    assert.deepEqual(result.unchanged, [key]);
    assert.deepEqual(result.changed, []);
  } finally {
    await rm(root, { recursive: true, force: true });
    await rm(out, { recursive: true, force: true });
  }
});
