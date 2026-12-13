import assert from "node:assert/strict";
import { mkdir, mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test, type TestContext } from "node:test";

import { documentationDir, mergeFrame, readFrames } from "./frames.ts";
import { parseInventoryToml } from "./inventory-toml.ts";
import { sha256Hex, stampProof, type ShotEntry } from "./manifest.ts";
import { minimalPng } from "./test-png.ts";

/** mergeFrame copies the PNG into the feature folder and maintains the
 * published link in inventory.toml (#1844). */

const INVENTORY = `[[scenarios]]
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

async function fixture(
  t: TestContext,
): Promise<{ docDir: string; outDir: string }> {
  const root = await mkdtemp(join(tmpdir(), "frames-"));
  t.after(() => rm(root, { recursive: true, force: true }));
  const docDir = documentationDir(root);
  await mkdir(docDir, { recursive: true });
  await writeFile(join(docDir, "inventory.toml"), INVENTORY, "utf-8");
  const outDir = join(root, "out");
  await mkdir(outDir, { recursive: true });
  return { docDir, outDir };
}

function entry(file: string, png: Buffer): ShotEntry {
  return {
    scenario: "home",
    title: "Главный экран",
    screen: "home",
    route: "/home",
    viewport: "desktop",
    locale: "ru-RU",
    width: 1,
    height: 1,
    fullPage: false,
    bytes: png.length,
    sha256: sha256Hex(png),
    file,
    capturedAt: "2026-12-14T00:00:00.000Z",
    commit: "c".repeat(40),
    baseURL: "http://localhost:1420",
    cdnBaseUrl: "https://cdn.example",
  };
}

test("mergeFrame writes the PNG to the feature folder and records the upload", async (t) => {
  const { docDir, outDir } = await fixture(t);
  const png = stampProof(minimalPng(1, 1), {
    schema: 1,
    commit: "c".repeat(40),
    screen: "home",
  });
  const file = join(outDir, "run.png");
  await writeFile(file, png);
  const upload = {
    url: `https://cdn.example/home--home--desktop-${sha256Hex(png).slice(0, 8)}.png`,
    sha256: sha256Hex(png),
    uploadedAt: "2026-12-14T01:00:00.000Z",
  };
  await mergeFrame(docDir, entry(file, png), upload);

  const stored = await readFile(
    join(docDir, "features/home/screenshots/home--home--desktop--ru-RU.png"),
  );
  assert.deepEqual(stored, png);
  const inventory = parseInventoryToml(
    await readFile(join(docDir, "inventory.toml"), "utf-8"),
  );
  assert.equal(inventory.states[0]?.published[0]?.url, upload.url);

  const frames = await readFrames(docDir);
  assert.equal(frames.length, 1);
  assert.equal(frames[0]?.url, upload.url);
  assert.equal(frames[0]?.sha256, sha256Hex(png));
});

test("an unpublished recapture drops the stale published link", async (t) => {
  const { docDir, outDir } = await fixture(t);
  const first = stampProof(minimalPng(1, 1), {
    schema: 1,
    commit: "c".repeat(40),
    screen: "home",
  });
  const file1 = join(outDir, "run1.png");
  await writeFile(file1, first);
  await mergeFrame(docDir, entry(file1, first), {
    url: `https://cdn.example/home--home--desktop-${sha256Hex(first).slice(0, 8)}.png`,
    sha256: sha256Hex(first),
    uploadedAt: "2026-12-14T01:00:00.000Z",
  });

  const second = stampProof(minimalPng(2, 1), {
    schema: 1,
    commit: "c".repeat(40),
    screen: "home",
  });
  const file2 = join(outDir, "run2.png");
  await writeFile(file2, second);
  await mergeFrame(docDir, entry(file2, second));

  const inventory = parseInventoryToml(
    await readFile(join(docDir, "inventory.toml"), "utf-8"),
  );
  assert.deepEqual(inventory.states[0]?.published, []);
  const frames = await readFrames(docDir);
  assert.equal(frames[0]?.url, null);
  assert.equal(frames[0]?.sha256, sha256Hex(second));
});
