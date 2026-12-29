import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdir, mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test, type TestContext } from "node:test";

import { applySelectiveCapture } from "./capture-selective.ts";
import {
  pixelDigest,
  readProof,
  sha256Hex,
  stampProof,
  type ShotEntry,
} from "./manifest.ts";
import { readStoreProof } from "./proof.ts";
import {
  documentationDir,
  dropPublishedLinksFromInventory,
  readFrames,
} from "./frames.ts";
import {
  parseInventoryToml,
  serializeInventoryToml,
} from "./inventory-toml.ts";
import { minimalPng } from "./test-png.ts";
import { renderGenModule } from "../scripts/gen-inventory.ts";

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
    // A legacy schema 1 file on disk: the reader normalizes it, then the
    // conflicting incoming verdict from the same round (same base and
    // capture commit) must be refused.
    await mkdir(join(root, "docs/store-screenshots/proofs"), {
      recursive: true,
    });
    await writeFile(
      join(root, proofPath),
      `${JSON.stringify({
        schema: 1,
        scope: "full",
        captureCommit: CAPTURE,
        baseCommit: git("rev-parse", "HEAD"),
        capturedAt: "2026-12-10T00:00:00.000Z",
        frames: { [key]: { changed: false, pixelDigest: "f".repeat(64) } },
      })}\n`,
    );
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
    assert.equal(proof?.schema, 2);
    const sameVerdict = proof?.frames[key];
    assert.equal(sameVerdict?.changed, false);
    assert.equal(sameVerdict?.pixelDigest, pixelDigest(same));
    assert.equal(sameVerdict?.basePixelDigest, pixelDigest(same));
    assert.equal(sameVerdict?.captureCommit, CAPTURE);
    assert.equal(sameVerdict?.baseCommit, baseCommit);
    assert.equal(typeof sameVerdict?.capturedAt, "string");
    const changedVerdict = proof?.frames["home--changed--desktop--ru-RU"];
    assert.equal(changedVerdict?.changed, true);
    assert.equal(changedVerdict?.pixelDigest, pixelDigest(different));
    assert.equal(changedVerdict?.captureCommit, CAPTURE);
    assert.equal(changedVerdict?.baseCommit, baseCommit);
  } finally {
    await rm(root, { recursive: true, force: true });
    await rm(out, { recursive: true, force: true });
  }
});

test("a scoped frame with stale carrier digest is restamped when its pixels did not move", async () => {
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
    const proofPath = "docs/store-screenshots/proofs/issue-3235.json";
    const stale = stampProof(minimalPng(1, 1), {
      schema: 1,
      commit: "a".repeat(40),
      screen: "home",
      sourceDigest: "a".repeat(64),
    });
    await mkdir(frameDir, { recursive: true });
    await writeFile(join(frameDir, `${key}.png`), stale);
    git("add", "end2end");
    git("commit", "-q", "-m", "base");
    const baseCommit = git("rev-parse", "HEAD");

    const fresh = stampProof(minimalPng(1, 1), {
      schema: 1,
      commit: CAPTURE,
      screen: "home",
      sourceDigest: "b".repeat(64),
    });
    const freshFile = join(out, "fresh.png");
    await writeFile(freshFile, fresh);

    const result = await applySelectiveCapture({
      repoRoot: root,
      baseRef: "HEAD",
      baseCommit,
      captureCommit: CAPTURE,
      proofPath,
      scope: "full",
      entries: [entry("home", freshFile)],
    });

    assert.deepEqual(result.restamps, [key]);
    assert.deepEqual(result.changed, [key]);
    assert.deepEqual(result.unchanged, []);
    assert.deepEqual(await readFile(join(frameDir, `${key}.png`)), fresh);
    const proof = await readStoreProof(join(root, proofPath));
    assert.equal(proof?.frames[key]?.changed, true);
    assert.equal(proof?.frames[key]?.pixelDigest, pixelDigest(stale));
  } finally {
    await rm(root, { recursive: true, force: true });
    await rm(out, { recursive: true, force: true });
  }
});

function entryAt(
  screen: string,
  file: string,
  commit: string,
  width: number,
): ShotEntry {
  const png = stampProof(minimalPng(width, 1), {
    schema: 1,
    commit,
    screen,
  });
  return {
    ...entry(screen, file),
    width,
    sha256: sha256Hex(png),
    commit,
  };
}

test("a second capture round at a new commit on the same base updates the frame anchor", async () => {
  // Regression pin (task #2834): a review-fix rerun moves captureCommit
  // while the base stays put. The rewritten frame carries the new stamp,
  // so the kept verdict must anchor at the new captureCommit too.
  const root = await mkdtemp(join(tmpdir(), "selective-recommit-"));
  const out = await mkdtemp(join(tmpdir(), "selective-recommit-run-"));
  const git = (...args: string[]) =>
    execFileSync("git", ["-C", root, ...args], { encoding: "utf-8" }).trim();
  try {
    git("init", "-q", "-b", "master");
    git("config", "user.name", "Capture Test");
    git("config", "user.email", "capture@test.local");
    const key = "home--changed--desktop--ru-RU";
    const frameDir = join(
      root,
      "end2end/documentation/features/home/screenshots",
    );
    const proofPath = "docs/store-screenshots/proofs/issue-2834.json";
    await mkdir(frameDir, { recursive: true });
    await writeFile(join(frameDir, `${key}.png`), minimalPng(1, 1));
    git("add", "end2end");
    git("commit", "-q", "-m", "base");
    const baseCommit = git("rev-parse", "HEAD");
    const first = "a".repeat(40);
    const second = "b".repeat(40);
    const firstPng = stampProof(minimalPng(2, 1), {
      schema: 1,
      commit: first,
      screen: "changed",
    });
    const secondPng = stampProof(minimalPng(2, 1), {
      schema: 1,
      commit: second,
      screen: "changed",
    });
    const firstFile = join(out, "first.png");
    const secondFile = join(out, "second.png");
    await writeFile(firstFile, firstPng);
    await writeFile(secondFile, secondPng);

    await applySelectiveCapture({
      repoRoot: root,
      baseRef: "HEAD",
      baseCommit,
      captureCommit: first,
      proofPath,
      scope: "partial",
      entries: [entryAt("changed", firstFile, first, 2)],
    });
    await applySelectiveCapture({
      repoRoot: root,
      baseRef: "HEAD",
      baseCommit,
      captureCommit: second,
      proofPath,
      scope: "partial",
      entries: [entryAt("changed", secondFile, second, 2)],
    });

    const proof = await readStoreProof(join(root, proofPath));
    const verdict = proof?.frames[key];
    assert.equal(verdict?.captureCommit, second);
    const shot = await readFile(join(frameDir, `${key}.png`));
    assert.equal(readProof(shot)?.commit, verdict?.captureCommit);
  } finally {
    await rm(root, { recursive: true, force: true });
    await rm(out, { recursive: true, force: true });
  }
});

test("a capture round on a moved base replaces the older verdict for its frame", async () => {
  const root = await mkdtemp(join(tmpdir(), "selective-moved-base-"));
  const out = await mkdtemp(join(tmpdir(), "selective-moved-base-run-"));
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
    const proofPath = "docs/store-screenshots/proofs/issue-2834.json";
    await mkdir(frameDir, { recursive: true });
    await writeFile(join(frameDir, `${key}.png`), minimalPng(1, 1));
    git("add", "end2end");
    git("commit", "-q", "-m", "base");
    const firstBase = git("rev-parse", "HEAD");
    const first = "a".repeat(40);
    const firstFile = join(out, "first.png");
    await writeFile(
      firstFile,
      stampProof(minimalPng(1, 1), {
        schema: 1,
        commit: first,
        screen: "home",
      }),
    );
    await applySelectiveCapture({
      repoRoot: root,
      baseRef: "HEAD",
      baseCommit: firstBase,
      captureCommit: first,
      proofPath,
      scope: "partial",
      entries: [entryAt("home", firstFile, first, 1)],
    });

    await writeFile(join(frameDir, `${key}.png`), minimalPng(2, 1));
    git("add", "end2end");
    git("commit", "-q", "-m", "master moved");
    const secondBase = git("rev-parse", "HEAD");
    const second = "b".repeat(40);
    const secondPng = stampProof(minimalPng(3, 1), {
      schema: 1,
      commit: second,
      screen: "home",
    });
    const secondFile = join(out, "second.png");
    await writeFile(secondFile, secondPng);
    await applySelectiveCapture({
      repoRoot: root,
      baseRef: "HEAD",
      baseCommit: secondBase,
      captureCommit: second,
      proofPath,
      scope: "partial",
      entries: [entryAt("home", secondFile, second, 3)],
    });

    const proof = await readStoreProof(join(root, proofPath));
    const verdict = proof?.frames[key];
    assert.equal(proof?.schema, 2);
    assert.equal(verdict?.baseCommit, secondBase);
    assert.equal(verdict?.captureCommit, second);
    assert.equal(verdict?.changed, true);
    assert.equal(verdict?.pixelDigest, pixelDigest(secondPng));
    assert.equal(verdict?.basePixelDigest, pixelDigest(minimalPng(2, 1)));
  } finally {
    await rm(root, { recursive: true, force: true });
    await rm(out, { recursive: true, force: true });
  }
});

test("continuing a schema 1 proof resolves the base pixel digests from the tree", async () => {
  const root = await mkdtemp(join(tmpdir(), "selective-legacy-proof-"));
  const out = await mkdtemp(join(tmpdir(), "selective-legacy-proof-run-"));
  const git = (...args: string[]) =>
    execFileSync("git", ["-C", root, ...args], { encoding: "utf-8" }).trim();
  try {
    git("init", "-q", "-b", "master");
    git("config", "user.name", "Capture Test");
    git("config", "user.email", "capture@test.local");
    const key = "home--home--desktop--ru-RU";
    const other = "home--other--desktop--ru-RU";
    const frameDir = join(
      root,
      "end2end/documentation/features/home/screenshots",
    );
    const proofPath = "docs/store-screenshots/proofs/issue-2834.json";
    await mkdir(frameDir, { recursive: true });
    const homePng = minimalPng(1, 1);
    const otherPng = minimalPng(1, 1);
    await writeFile(join(frameDir, `${key}.png`), homePng);
    await writeFile(join(frameDir, `${other}.png`), otherPng);
    git("add", "end2end");
    git("commit", "-q", "-m", "base");
    const oldBase = git("rev-parse", "HEAD");
    await mkdir(join(root, "docs/store-screenshots/proofs"), {
      recursive: true,
    });
    await writeFile(
      join(root, proofPath),
      `${JSON.stringify({
        schema: 1,
        scope: "partial",
        captureCommit: "0".repeat(40),
        baseCommit: oldBase,
        capturedAt: "2026-12-10T00:00:00.000Z",
        frames: {
          [key]: { changed: false, pixelDigest: pixelDigest(homePng) },
          [other]: { changed: false, pixelDigest: pixelDigest(otherPng) },
        },
      })}\n`,
    );
    await writeFile(join(root, "note.txt"), "master moved\n");
    git("add", "note.txt");
    git("commit", "-q", "-m", "master moved");
    const newBase = git("rev-parse", "HEAD");
    const capture = "c".repeat(40);
    const file = join(out, "frame.png");
    await writeFile(
      file,
      stampProof(minimalPng(1, 1), {
        schema: 1,
        commit: capture,
        screen: "home",
      }),
    );
    await applySelectiveCapture({
      repoRoot: root,
      baseRef: "HEAD",
      baseCommit: newBase,
      captureCommit: capture,
      proofPath,
      scope: "partial",
      entries: [entryAt("home", file, capture, 1)],
    });

    const proof = await readStoreProof(join(root, proofPath));
    const kept = proof?.frames[other];
    assert.equal(proof?.schema, 2);
    assert.equal(kept?.baseCommit, oldBase);
    assert.equal(kept?.basePixelDigest, pixelDigest(otherPng));
    assert.notEqual(kept?.basePixelDigest, "");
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

/** Temp-git repo with a committed inventory (uwuwu#2555 guard tests). */
const PROOF_KEY = "home--home--desktop--ru-RU";
const PROOF_PATH = "docs/store-screenshots/proofs/issue-2555.json";

function proofInventory(published: boolean): string {
  const base = `[[scenarios]]
id = "home"
title = "Главный экран"
route = "/home"
locale = "ru-RU"
preset = "fresh"
feature = "home"

[[states]]
id = "page:home"
kind = "page"
route = "/home"
source = "Home"
scenario = "home"
screens = ["home"]
viewports = ["desktop", "mobile"]
status = "covered"
feature = "home"
`;
  return published
    ? `${base}
[[states.published]]
frame = "${PROOF_KEY}"
url = "https://cdn.example/${PROOF_KEY}-aaaaaaaa.png"
uploadedSha256 = "aaaa"
uploadedAt = "2026-12-14T01:00:00.000Z"
`
    : base;
}

interface ProofFixture {
  root: string;
  out: string;
  git: (...args: string[]) => string;
  baseCommit: string;
  frameDir: string;
  tomlPath: string;
  genPath: string;
}

async function proofFixture(
  t: TestContext,
  published: boolean,
): Promise<ProofFixture> {
  const root = await mkdtemp(join(tmpdir(), "selective-proof-"));
  const out = await mkdtemp(join(tmpdir(), "selective-proof-run-"));
  t.after(async () => {
    await rm(root, { recursive: true, force: true });
    await rm(out, { recursive: true, force: true });
  });
  const git = (...args: string[]) =>
    execFileSync("git", ["-C", root, ...args], { encoding: "utf-8" }).trim();
  git("init", "-q", "-b", "master");
  git("config", "user.name", "Capture Test");
  git("config", "user.email", "capture@test.local");
  const docDir = documentationDir(root);
  const frameDir = join(docDir, "features/home/screenshots");
  const genDir = join(root, "end2end/shots");
  await mkdir(frameDir, { recursive: true });
  await mkdir(genDir, { recursive: true });
  // The contour writes only through the serializer; the fixture mirrors it
  // (a hand-written non-canonical toml trips the simulation by design).
  const tomlText = serializeInventoryToml(
    parseInventoryToml(proofInventory(published)),
  );
  const tomlPath = join(docDir, "inventory.toml");
  const genPath = join(genDir, "inventory.generated.ts");
  await writeFile(tomlPath, tomlText, "utf-8");
  await writeFile(
    genPath,
    renderGenModule(parseInventoryToml(tomlText)),
    "utf-8",
  );
  await writeFile(join(frameDir, `${PROOF_KEY}.png`), minimalPng(1, 1));
  git("add", "end2end");
  git("commit", "-q", "-m", "base");
  return {
    root,
    out,
    git,
    baseCommit: git("rev-parse", "HEAD"),
    frameDir,
    tomlPath,
    genPath,
  };
}

/** A capture file whose pixels differ from the baseline (2x1 vs 1x1). */
async function changedFile(fix: ProofFixture): Promise<string> {
  const file = join(fix.out, "changed.png");
  await writeFile(
    file,
    stampProof(minimalPng(2, 1), {
      schema: 1,
      commit: CAPTURE,
      screen: "home",
    }),
  );
  return file;
}

function atCommit(file: string, commit: string): ShotEntry {
  return { ...entry("home", file), commit };
}

async function assertProofUntouched(fix: ProofFixture): Promise<void> {
  assert.deepEqual(
    await readFile(join(fix.frameDir, `${PROOF_KEY}.png`)),
    minimalPng(1, 1),
  );
  assert.equal(
    await readFile(join(fix.root, PROOF_PATH)).catch(() => null),
    null,
    "no proof is written on a refused round",
  );
}

test("proof guard: a changed frame with a stale link names the prologue cure", async (t) => {
  const fix = await proofFixture(t, true);
  const file = await changedFile(fix);
  const tomlBefore = await readFile(fix.tomlPath, "utf-8");
  await assert.rejects(
    applySelectiveCapture({
      repoRoot: fix.root,
      baseRef: fix.baseCommit,
      baseCommit: fix.baseCommit,
      captureCommit: fix.baseCommit,
      proofPath: PROOF_PATH,
      scope: "full",
      entries: [atCommit(file, fix.baseCommit)],
    }),
    new RegExp(`drop-published --frame ${PROOF_KEY}`),
  );
  assert.equal(await readFile(fix.tomlPath, "utf-8"), tomlBefore);
  await assertProofUntouched(fix);
});

test("proof guard: an uncommitted prologue fails the anchor equality", async (t) => {
  const fix = await proofFixture(t, true);
  const file = await changedFile(fix);
  await dropPublishedLinksFromInventory(documentationDir(fix.root), [
    PROOF_KEY,
  ]);
  const tomlAfterPrologue = await readFile(fix.tomlPath, "utf-8");
  await assert.rejects(
    applySelectiveCapture({
      repoRoot: fix.root,
      baseRef: fix.baseCommit,
      baseCommit: fix.baseCommit,
      captureCommit: fix.baseCommit,
      proofPath: PROOF_PATH,
      scope: "full",
      entries: [atCommit(file, fix.baseCommit)],
    }),
    /differs from its blob at captureCommit/,
  );
  assert.equal(await readFile(fix.tomlPath, "utf-8"), tomlAfterPrologue);
  await assertProofUntouched(fix);
});

test("proof guard: a desynced projection names the gen-inventory cure", async (t) => {
  const fix = await proofFixture(t, true);
  await writeFile(fix.genPath, "// stale projection\n", "utf-8");
  const file = join(fix.out, "same.png");
  await writeFile(
    file,
    stampProof(minimalPng(1, 1), {
      schema: 1,
      commit: CAPTURE,
      screen: "home",
    }),
  );
  await assert.rejects(
    applySelectiveCapture({
      repoRoot: fix.root,
      baseRef: fix.baseCommit,
      baseCommit: fix.baseCommit,
      captureCommit: fix.baseCommit,
      proofPath: PROOF_PATH,
      scope: "full",
      entries: [atCommit(file, fix.baseCommit)],
    }),
    /out of sync.*gen-inventory/s,
  );
  await assertProofUntouched(fix);
});

test("proof guard: a projection repaired only in the working tree fails anchor equality", async (t) => {
  // Round-1 review hole: the anchor carries a desynced projection, the
  // working tree holds the repaired render uncommitted. Render sync alone
  // would pass, then committing proof+projection lands the projection in
  // the anchor diff and repaints every slot.
  const fix = await proofFixture(t, true);
  await writeFile(fix.genPath, "// stale at anchor\n", "utf-8");
  fix.git("add", "end2end/shots/inventory.generated.ts");
  fix.git("commit", "-q", "-m", "desynced anchor");
  const captureCommit = fix.git("rev-parse", "HEAD");
  const synced = renderGenModule(
    parseInventoryToml(await readFile(fix.tomlPath, "utf-8")),
  );
  await writeFile(fix.genPath, synced, "utf-8");
  const file = join(fix.out, "same.png");
  await writeFile(
    file,
    stampProof(minimalPng(1, 1), {
      schema: 1,
      commit: CAPTURE,
      screen: "home",
    }),
  );
  await assert.rejects(
    applySelectiveCapture({
      repoRoot: fix.root,
      baseRef: fix.baseCommit,
      baseCommit: fix.baseCommit,
      captureCommit,
      proofPath: PROOF_PATH,
      scope: "full",
      entries: [atCommit(file, captureCommit)],
    }),
    /inventory\.generated\.ts differs from its blob at captureCommit.*commit .*inventory\.generated\.ts before the anchor/s,
  );
  assert.equal(await readFile(fix.genPath, "utf-8"), synced);
  await assertProofUntouched(fix);
});

test("proof guard: the committed prologue round passes and inventory stays", async (t) => {
  const fix = await proofFixture(t, true);
  const file = await changedFile(fix);
  const docDir = documentationDir(fix.root);
  await dropPublishedLinksFromInventory(docDir, [PROOF_KEY]);
  await writeFile(
    fix.genPath,
    renderGenModule(parseInventoryToml(await readFile(fix.tomlPath, "utf-8"))),
    "utf-8",
  );
  fix.git(
    "add",
    "end2end/documentation/inventory.toml",
    "end2end/shots/inventory.generated.ts",
  );
  fix.git("commit", "-q", "-m", "prologue");
  const captureCommit = fix.git("rev-parse", "HEAD");
  const tomlBefore = await readFile(fix.tomlPath, "utf-8");

  const result = await applySelectiveCapture({
    repoRoot: fix.root,
    baseRef: fix.baseCommit,
    baseCommit: fix.baseCommit,
    captureCommit,
    proofPath: PROOF_PATH,
    scope: "full",
    entries: [atCommit(file, captureCommit)],
  });

  assert.deepEqual(result.changed, [PROOF_KEY]);
  assert.deepEqual(result.unchanged, []);
  assert.equal(
    await readFile(fix.tomlPath, "utf-8"),
    tomlBefore,
    "inventory is byte-identical after the round",
  );
  assert.notDeepEqual(
    await readFile(join(fix.frameDir, `${PROOF_KEY}.png`)),
    minimalPng(1, 1),
  );
  assert.ok(await readStoreProof(join(fix.root, PROOF_PATH)));
});

test("proof guard: a changed frame without a published link needs no prologue", async (t) => {
  const fix = await proofFixture(t, false);
  const file = await changedFile(fix);
  const result = await applySelectiveCapture({
    repoRoot: fix.root,
    baseRef: fix.baseCommit,
    baseCommit: fix.baseCommit,
    captureCommit: fix.baseCommit,
    proofPath: PROOF_PATH,
    scope: "full",
    entries: [atCommit(file, fix.baseCommit)],
  });
  assert.deepEqual(result.changed, [PROOF_KEY]);
});

test("proof guard: an upload in proof mode names the no-upload cure", async (t) => {
  const fix = await proofFixture(t, false);
  const file = await changedFile(fix);
  await assert.rejects(
    applySelectiveCapture({
      repoRoot: fix.root,
      baseRef: fix.baseCommit,
      baseCommit: fix.baseCommit,
      captureCommit: fix.baseCommit,
      proofPath: PROOF_PATH,
      scope: "full",
      entries: [atCommit(file, fix.baseCommit)],
      uploadFor: () => ({
        url: "https://cdn.example/up.png",
        sha256: "c".repeat(64),
        uploadedAt: "2026-12-14T02:00:00.000Z",
      }),
    }),
    /without --upload/,
  );
  await assertProofUntouched(fix);
});

test("proof guard: a missing anchor commit with an inventory is loud", async (t) => {
  const fix = await proofFixture(t, false);
  const file = join(fix.out, "same.png");
  await writeFile(
    file,
    stampProof(minimalPng(1, 1), {
      schema: 1,
      commit: CAPTURE,
      screen: "home",
    }),
  );
  const missing = "f".repeat(40);
  await assert.rejects(
    applySelectiveCapture({
      repoRoot: fix.root,
      baseRef: fix.baseCommit,
      baseCommit: fix.baseCommit,
      captureCommit: missing,
      proofPath: PROOF_PATH,
      scope: "full",
      entries: [atCommit(file, missing)],
    }),
    /anchor commit .* is not present in this checkout/,
  );
  await assertProofUntouched(fix);
});
