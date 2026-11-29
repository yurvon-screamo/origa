import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import { mkdtemp, readFile, readdir, rm, writeFile } from "node:fs/promises";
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

async function restampAll(dir: string, commit: string): Promise<void> {
  const entries = await entriesOf(dir);
  for (const entry of entries) {
    const png = stampProof(stripProof(await readFile(entry.file)), {
      schema: 1,
      commit,
      screen: entry.screen,
    });
    await writeFile(entry.file, png);
    entry.sha256 = sha256Hex(png);
    entry.bytes = png.byteLength;
  }
  await writeEntries(dir, entries);
}

async function tempRun(): Promise<string> {
  return await mkdtemp(join(tmpdir(), "proof-boundary-"));
}

function head(): string {
  return execFileSync("git", ["rev-parse", "HEAD"], {
    cwd: repoRoot,
    encoding: "utf-8",
  }).trim();
}

function cli(dir: string): { code: number; out: string } {
  const result = spawnSync(
    "node",
    ["scripts/shots.ts", "coverage", "--run", dir],
    { cwd: join(repoRoot, "end2end"), encoding: "utf-8" },
  );
  return { code: result.status ?? 1, out: result.stdout + result.stderr };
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

test("the proof context reads HEAD and real git ancestry, never the manifest", async () => {
  const dir = await tempRun();
  try {
    const ctx = localProofContext(dir);
    assert.equal(ctx.expectedCommit, head());
    assert.equal(ctx.proofRoot, dir);
    // HEAD proves itself; a hash that is not in the history does not.
    assert.equal(ctx.isAncestor(ctx.expectedCommit, ctx.expectedCommit), true);
    assert.equal(ctx.isAncestor("0".repeat(40), ctx.expectedCommit), false);
    const file = join(dir, "sample.png");
    await writeFile(file, minimalPng());
    assert.deepEqual(await ctx.readPng(file), await readFile(file));
  } finally {
    await rm(dir, { recursive: true, force: true });
  }
});

test("the real git boundary proves a stamped frame and rejects a forged stamp", async () => {
  const dir = await tempRun();
  try {
    const commit = head();
    const honest = await homeProof(dir, commit);
    const ctx = localProofContext(dir);
    assert.deepEqual(await compareManifest([homeRow], honest, ctx), []);
    assert.deepEqual(
      provedRows([homeRow], await compareManifest([homeRow], honest, ctx)),
      ["page:home"],
    );
    // The manifest field was forged from the first frame; the gate never read it.
    assert.equal(honest[0].commit, "forged-in-the-manifest");
    assert.equal(readProof(await readFile(honest[0].file))?.commit, commit);

    await restampAll(dir, "d".repeat(40));
    const forged = await entriesOf(dir);
    const issues = await compareManifest([homeRow], forged, ctx);
    assert.ok(issues.some((issue) => /not an ancestor/.test(issue.problem)));
    assert.deepEqual(provedRows([homeRow], issues), []);
  } finally {
    await rm(dir, { recursive: true, force: true });
  }
});

test("the CLI gate proves captured rows, ignores an edited field and rejects a new stamp", async () => {
  const dir = await tempRun();
  try {
    await homeProof(dir, head());
    const honest = cli(dir);
    assert.match(honest.out, /доказано манифестом 2/);
    assert.match(
      honest.out,
      /page:home — Home \[desktop,mobile\] · кадры есть/,
    );
    assert.doesNotMatch(honest.out, /^ {2}manifest:/m);

    // Editing only the self-described field changes nothing.
    const entries = await entriesOf(dir);
    for (const entry of entries) entry.commit = "another-forgery";
    await writeEntries(dir, entries);
    const edited = cli(dir);
    assert.equal(edited.out, honest.out);

    await restampAll(dir, "deadbeef".repeat(5).slice(0, 40));
    const forged = cli(dir);
    assert.match(forged.out, /not an ancestor of HEAD/);
    assert.match(forged.out, /доказано манифестом 0/);
    assert.doesNotMatch(
      forged.out,
      /page:home — Home \[desktop,mobile\] · кадры есть/,
    );
  } finally {
    await rm(dir, { recursive: true, force: true });
  }
});
