import assert from "node:assert/strict";
import { mkdir, mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test, type TestContext } from "node:test";

import {
  documentationDir,
  dropPublishedLinks,
  dropPublishedLinksFromInventory,
  mergeFrame,
  readFrames,
} from "./frames.ts";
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

const INVENTORY_WITH_PUBLISHED = `${INVENTORY}
[[states.published]]
frame = "home--home--desktop--ru-RU"
url = "https://cdn.example/home--home--desktop-aaaaaaaa.png"
uploadedSha256 = "aaaa"
uploadedAt = "2026-12-14T01:00:00.000Z"

[[states.published]]
frame = "home--home--mobile--ru-RU"
url = "https://cdn.example/home--home--mobile-bbbbbbbb.png"
uploadedSha256 = "bbbb"
uploadedAt = "2026-12-14T01:00:00.000Z"
`;

async function publishedFixture(t: TestContext): Promise<string> {
  const root = await mkdtemp(join(tmpdir(), "frames-published-"));
  t.after(() => rm(root, { recursive: true, force: true }));
  const docDir = documentationDir(root);
  await mkdir(docDir, { recursive: true });
  await writeFile(
    join(docDir, "inventory.toml"),
    INVENTORY_WITH_PUBLISHED,
    "utf-8",
  );
  return docDir;
}

test("drop-published drops the named links and keeps the rest", async (t) => {
  const docDir = await publishedFixture(t);
  const dropped = await dropPublishedLinksFromInventory(docDir, [
    "home--home--desktop--ru-RU",
  ]);
  assert.deepEqual(dropped, ["home--home--desktop--ru-RU"]);
  const inventory = parseInventoryToml(
    await readFile(join(docDir, "inventory.toml"), "utf-8"),
  );
  assert.deepEqual(
    inventory.states[0]?.published.map((frame) => frame.frame),
    ["home--home--mobile--ru-RU"],
  );
});

test("drop-published names an unknown key and a repeated prologue", async (t) => {
  const docDir = await publishedFixture(t);
  await assert.rejects(
    dropPublishedLinksFromInventory(docDir, ["home--nope--desktop--ru-RU"]),
    /home--nope--desktop--ru-RU.*no published link/,
  );
  assert.throws(
    () =>
      dropPublishedLinks(parseInventoryToml(INVENTORY), [
        "home--home--desktop--ru-RU",
      ]),
    /no published link/,
  );
  await dropPublishedLinksFromInventory(docDir, [
    "home--home--desktop--ru-RU",
  ]);
  await assert.rejects(
    dropPublishedLinksFromInventory(docDir, [
      "home--home--desktop--ru-RU",
    ]),
    /no published link/,
    "a repeated prologue is loud, not a silent no-op",
  );
});

/** Negative fixtures for the documentation contract classes (uwuwu#1844
 * review): the live-tree contract proves presence; these prove the checks
 * actually fire on each desync class. */

import {
  FORBIDDEN_TEXT_PATTERNS,
  duplicateFrameKeys,
  frameSizeProblem,
  owningStatesForFrame,
} from "./frames.ts";
import type { InventoryState } from "./inventory-toml.ts";

function state(overrides: Partial<InventoryState> = {}): InventoryState {
  return {
    id: "page:home",
    kind: "page",
    route: "/home",
    source: "Home",
    scenario: "home",
    screens: ["home"],
    viewports: ["desktop", "mobile"],
    status: "covered",
    feature: "home",
    published: [],
    ...overrides,
  };
}

test("contract fixture: a frame with no owning state is an orphan", () => {
  const states = [state()];
  assert.equal(
    owningStatesForFrame(
      { scenario: "words", screen: "words", viewport: "desktop" },
      states,
    ).length,
    0,
  );
  assert.equal(
    owningStatesForFrame(
      { scenario: "home", screen: "home", viewport: "mobile-short" },
      states,
    ).length,
    0,
    "viewport outside the row is not owned",
  );
});

test("contract fixture: wildcard, alias and excluded ownership rules", () => {
  const wildcard = state({
    id: "variation:card",
    kind: "variation",
    screens: ["card-*"],
  });
  assert.equal(
    owningStatesForFrame(
      { scenario: "home", screen: "card-7", viewport: "desktop" },
      [wildcard],
    ).length,
    1,
  );
  const alias = state({ id: "page:root", aliasOf: "/home" });
  assert.equal(
    owningStatesForFrame(
      { scenario: "home", screen: "home", viewport: "desktop" },
      [alias],
    ).length,
    0,
    "alias rows own no frames",
  );
  const excluded = state({
    id: "excluded:x",
    status: "excluded",
    scenario: null,
  });
  assert.equal(
    owningStatesForFrame(
      { scenario: "home", screen: "home", viewport: "desktop" },
      [excluded],
    ).length,
    0,
  );
});

test("contract fixture: duplicate frame keys on disk are detected", () => {
  const frame = {
    scenario: "home",
    screen: "home",
    viewport: "desktop",
    locale: "ru-RU",
  };
  assert.deepEqual(duplicateFrameKeys([frame, frame]), [
    "home--home--desktop--ru-RU",
  ]);
  assert.deepEqual(duplicateFrameKeys([frame]), []);
});

test("contract fixture: wrong dimensions and unknown viewports are problems", () => {
  assert.equal(frameSizeProblem("desktop", 1280, 800), null);
  assert.equal(
    frameSizeProblem("desktop", 1280, 1600),
    null,
    "fullPage taller is fine",
  );
  assert.match(frameSizeProblem("desktop", 390, 800) ?? "", /width/);
  assert.match(frameSizeProblem("mobile", 390, 400) ?? "", /height/);
  assert.match(frameSizeProblem("phablet", 390, 844) ?? "", /unknown viewport/);
});

test("contract fixture: forbidden vocabulary is caught in human texts", () => {
  const hits = (text: string) =>
    FORBIDDEN_TEXT_PATTERNS.some((pattern) => pattern.test(text));
  assert.ok(hits("Смотри shots/catalog.ts на диске"));
  assert.ok(hits("Тип ScenarioDescriptor описывает экран"));
  assert.ok(hits('import { x } from "./y.ts";'));
  assert.ok(!hits("Пользователь видит форму входа и кнопку продолжения"));
});
