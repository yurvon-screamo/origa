import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import { rmSync } from "node:fs";
import {
  appendFile,
  mkdtemp,
  readFile,
  readdir,
  rm,
  writeFile,
} from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { crc32 } from "node:zlib";

import { localProofContext } from "../scripts/shots-commands.ts";
import { compareManifest, provedRows, type CoverageRow } from "./coverage.ts";
import { repoRoot } from "./config.ts";
import {
  readProof,
  sha256Hex,
  stampProof,
  type ShotEntry,
} from "./manifest.ts";

/** The gate never decodes pixels; a structurally valid PNG is enough. */
function minimalPng(): Buffer {
  const chunk = (type: string, data: Buffer): Buffer => {
    const result = Buffer.alloc(12 + data.length);
    result.writeUInt32BE(data.length, 0);
    result.write(type, 4, "latin1");
    data.copy(result, 8);
    result.writeUInt32BE(
      crc32(result.subarray(4, 8 + data.length)),
      8 + data.length,
    );
    return result;
  };
  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(1280, 0);
  ihdr.writeUInt32BE(800, 4);
  return Buffer.concat([
    Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]),
    chunk("IHDR", ihdr),
    chunk("IEND", Buffer.alloc(0)),
  ]);
}

function stripProof(png: Buffer): Buffer {
  let offset = 8;
  const chunks: Buffer[] = [Buffer.from(png.subarray(0, 8))];
  while (offset + 12 <= png.length) {
    const length = png.readUInt32BE(offset);
    const type = png.toString("latin1", offset + 4, offset + 8);
    const keyword = png.toString("latin1", offset + 8, offset + 8 + length);
    if (!(type === "tEXt" && keyword.startsWith("origa-proof\u0000"))) {
      chunks.push(Buffer.from(png.subarray(offset, offset + 12 + length)));
    }
    if (type === "IEND") break;
    offset += 12 + length;
  }
  return Buffer.concat(chunks);
}

async function manifestFiles(dir: string): Promise<string[]> {
  return (await readdir(dir)).filter(
    (name) => name.startsWith("manifest.") && name.endsWith(".json"),
  );
}

async function entriesOf(dir: string): Promise<ShotEntry[]> {
  const result: ShotEntry[] = [];
  for (const file of await manifestFiles(dir)) {
    const manifest = JSON.parse(await readFile(join(dir, file), "utf-8"));
    result.push(...manifest.entries);
  }
  return result;
}

async function writeEntries(dir: string, entries: ShotEntry[]): Promise<void> {
  await writeFile(
    join(dir, "manifest.home.json"),
    JSON.stringify({ version: 1, label: "proof-boundary", entries }, null, 2),
  );
}

/** A two-viewport proof of the home screen, stamped with the given commit. */
async function homeProof(dir: string, commit: string): Promise<ShotEntry[]> {
  const entries: ShotEntry[] = [];
  for (const viewport of ["desktop", "mobile"] as const) {
    const file = join(dir, `home--home--${viewport}--ru-RU.png`);
    const png = stampProof(minimalPng(), { schema: 1, commit, screen: "home" });
    await writeFile(file, png);
    entries.push({
      scenario: "home",
      title: "Главный экран",
      screen: "home",
      route: "/home",
      viewport,
      locale: "ru-RU",
      width: viewport === "desktop" ? 1280 : 390,
      height: viewport === "desktop" ? 800 : 844,
      fullPage: false,
      bytes: png.byteLength,
      sha256: sha256Hex(png),
      file,
      capturedAt: "2026-11-29T00:00:00Z",
      commit: "forged-in-the-manifest",
      baseURL: "http://localhost:1420",
      cdnBaseUrl: "http://localhost:8080",
    });
  }
  await writeEntries(dir, entries);
  return entries;
}

async function restampEntry(dir: string, commit: string, index: number) {
  const entries = await entriesOf(dir);
  const entry = entries[index];
  const png = stampProof(stripProof(await readFile(entry.file)), {
    schema: 1,
    commit,
    screen: entry.screen,
  });
  await writeFile(entry.file, png);
  entry.sha256 = sha256Hex(png);
  entry.bytes = png.byteLength;
  await writeEntries(dir, entries);
}

async function tempRun(): Promise<string> {
  return await mkdtemp(join(tmpdir(), "proof-boundary-"));
}

interface GitFixture {
  readonly head: string;
  readonly base: string;
  readonly side: string;
  readonly restore: () => void;
}

/**
 * A real history with three distinct commits: base is an ancestor of head,
 * side is not. A CI checkout is depth 1, so HEAD~1 cannot be used; the
 * fixture is switched in through GIT_DIR (inherited by the CLI child too).
 */
async function gitFixture(): Promise<GitFixture> {
  const dir = await mkdtemp(join(tmpdir(), "proof-git-"));
  const env = { ...process.env };
  delete env.GIT_DIR;
  const git = (...args: string[]): string =>
    execFileSync("git", args, {
      cwd: dir,
      env,
      encoding: "utf-8",
      stdio: ["ignore", "pipe", "pipe"],
    }).trim();
  git("init", "-q", "-b", "master");
  git("config", "user.name", "Proof Test");
  git("config", "user.email", "proof@test.local");
  await writeFile(join(dir, "base.txt"), "base\n");
  git("add", "base.txt");
  git("commit", "-q", "-m", "base");
  const base = git("rev-parse", "HEAD");
  git("checkout", "-q", "-b", "side");
  await writeFile(join(dir, "side.txt"), "side\n");
  git("add", "side.txt");
  git("commit", "-q", "-m", "side");
  const side = git("rev-parse", "HEAD");
  git("checkout", "-q", "master");
  await writeFile(join(dir, "head.txt"), "head\n");
  git("add", "head.txt");
  git("commit", "-q", "-m", "head");
  const head = git("rev-parse", "HEAD");

  const previous = process.env.GIT_DIR;
  process.env.GIT_DIR = join(dir, ".git");
  return {
    head,
    base,
    side,
    restore: () => {
      if (previous === undefined) delete process.env.GIT_DIR;
      else process.env.GIT_DIR = previous;
      rmSync(dir, { recursive: true, force: true });
    },
  };
}

function cli(dir: string): string {
  const result = spawnSync(
    "node",
    ["scripts/shots.ts", "coverage", "--run", dir],
    {
      cwd: join(repoRoot, "end2end"),
      encoding: "utf-8",
      timeout: 30_000,
      maxBuffer: 10 * 1024 * 1024,
    },
  );
  return result.stdout + result.stderr;
}

const homeRow: CoverageRow = {
  id: "page:home",
  kind: "page",
  route: "/home",
  source: "Home",
  scenario: "home",
  screens: ["home"],
  viewports: ["desktop", "mobile"],
  status: "covered",
};

const provedHome = /page:home — Home \[desktop,mobile\] · кадры есть/;
const unprovedHome = /page:home — Home \[desktop,mobile\] · кадров нет/;

test("the proof context reads HEAD from the checkout, not the manifest", async () => {
  const fixture = await gitFixture();
  const dir = await tempRun();
  try {
    const ctx = localProofContext(dir);
    assert.equal(ctx.expectedCommit, fixture.head);
    assert.equal(ctx.proofRoot, dir);
    const file = join(dir, "sample.png");
    await writeFile(file, minimalPng());
    assert.deepEqual(await ctx.readPng(file), await readFile(file));
  } finally {
    fixture.restore();
    await rm(dir, { recursive: true, force: true });
  }
});

test("a real ancestor other than HEAD proves the row through localProofContext", async () => {
  const fixture = await gitFixture();
  const dir = await tempRun();
  try {
    const entries = await homeProof(dir, fixture.base);
    const ctx = localProofContext(dir);
    assert.equal(ctx.isAncestor(fixture.base, fixture.head), true);
    const issues = await compareManifest([homeRow], entries, ctx);
    assert.deepEqual(issues, []);
    assert.deepEqual(provedRows([homeRow], issues), ["page:home"]);
    assert.equal(
      readProof(await readFile(entries[0].file))?.commit,
      fixture.base,
    );
  } finally {
    fixture.restore();
    await rm(dir, { recursive: true, force: true });
  }
});

test("a real side-branch commit is red through localProofContext", async () => {
  const fixture = await gitFixture();
  const dir = await tempRun();
  try {
    const entries = await homeProof(dir, fixture.side);
    const ctx = localProofContext(dir);
    assert.equal(ctx.isAncestor(fixture.side, fixture.head), false);
    const issues = await compareManifest([homeRow], entries, ctx);
    assert.equal(
      issues.filter((issue) => /not an ancestor/.test(issue.problem)).length,
      2,
    );
    assert.deepEqual(provedRows([homeRow], issues), []);
  } finally {
    fixture.restore();
    await rm(dir, { recursive: true, force: true });
  }
});

test("real mixed commits invalidate the whole proof through localProofContext", async () => {
  const fixture = await gitFixture();
  const dir = await tempRun();
  try {
    await homeProof(dir, fixture.base);
    await restampEntry(dir, fixture.head, 1);
    const entries = await entriesOf(dir);
    const issues = await compareManifest(
      [homeRow],
      entries,
      localProofContext(dir),
    );
    assert.ok(issues.some((issue) => /mixed commits/.test(issue.problem)));
    assert.deepEqual(provedRows([homeRow], issues), []);
  } finally {
    fixture.restore();
    await rm(dir, { recursive: true, force: true });
  }
});

test("the CLI gate proves a frame stamped on a real ancestor", async () => {
  const fixture = await gitFixture();
  const dir = await tempRun();
  try {
    await homeProof(dir, fixture.base);
    const out = cli(dir);
    assert.match(out, provedHome);
    assert.match(out, /page:root — AppRoutes \[desktop,mobile\] · кадры есть/);
    assert.doesNotMatch(out, /^ {2}manifest:/m);
  } finally {
    fixture.restore();
    await rm(dir, { recursive: true, force: true });
  }
});

test("a substituted frame with a valid stamp fails the CLI gate on sha256", async () => {
  const fixture = await gitFixture();
  const dir = await tempRun();
  try {
    const entries = await homeProof(dir, fixture.base);
    await appendFile(entries[0].file, Buffer.from([0]));
    const out = cli(dir);
    assert.match(out, /sha256 mismatch:/);
    assert.match(out, unprovedHome);
    assert.doesNotMatch(out, provedHome);
  } finally {
    fixture.restore();
    await rm(dir, { recursive: true, force: true });
  }
});

test("editing only the manifest commit field does not change the CLI verdict", async () => {
  const fixture = await gitFixture();
  const dir = await tempRun();
  try {
    await homeProof(dir, fixture.base);
    const honest = cli(dir);
    assert.match(honest, provedHome);
    const entries = await entriesOf(dir);
    for (const entry of entries) entry.commit = "another-forgery";
    await writeEntries(dir, entries);
    assert.equal(cli(dir), honest);
  } finally {
    fixture.restore();
    await rm(dir, { recursive: true, force: true });
  }
});

test("a real non-ancestor stamp fails the CLI gate", async () => {
  const fixture = await gitFixture();
  const dir = await tempRun();
  try {
    await homeProof(dir, fixture.side);
    const out = cli(dir);
    assert.match(out, /not an ancestor of HEAD/);
    assert.match(out, unprovedHome);
    assert.doesNotMatch(out, provedHome);
  } finally {
    fixture.restore();
    await rm(dir, { recursive: true, force: true });
  }
});

test("real mixed commits fail the CLI gate", async () => {
  const fixture = await gitFixture();
  const dir = await tempRun();
  try {
    await homeProof(dir, fixture.base);
    await restampEntry(dir, fixture.head, 1);
    const out = cli(dir);
    assert.match(out, /mixed commits in one proof/);
    assert.match(out, unprovedHome);
    assert.doesNotMatch(out, provedHome);
  } finally {
    fixture.restore();
    await rm(dir, { recursive: true, force: true });
  }
});
