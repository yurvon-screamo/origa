import assert from "node:assert/strict";
import { mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { crc32 } from "node:zlib";

import { matchesScreen } from "./coverage-checks.ts";
import { buildStaticInput } from "./coverage-input.ts";
import { inventory } from "./coverage-inventory.ts";
import { repoRoot } from "./config.ts";
import {
  readProof,
  readPngSize,
  repoImageName,
  sha256Hex,
  stampProof,
  type ShotProof,
} from "./manifest.ts";
import { readRegistry, type RegistryShot } from "./registry.ts";
import { VIEWPORTS, type ViewportTag } from "./viewports.ts";

const imagesDir = join(repoRoot, "docs/ui-screenshots/images");
const registryDir = join(repoRoot, "docs/ui-screenshots/shots");

/** The store's own naming rule, with the registry's string viewport narrowed. */
function imageName(entry: RegistryShot): string {
  return repoImageName({ ...entry, viewport: entry.viewport as ViewportTag });
}

/** Frames the committed inventory claims as proof of its covered rows. */
function proofFrames(registry: readonly RegistryShot[]): RegistryShot[] {
  const frames: RegistryShot[] = [];
  for (const row of inventory.filter((item) => item.status === "covered")) {
    assert.ok(row.scenario, `${row.id} has no scenario`);
    for (const viewport of row.viewports) {
      for (const screen of row.screens) {
        const found = registry.find(
          (entry) =>
            entry.scenario === row.scenario &&
            entry.viewport === viewport &&
            entry.locale === "ru-RU" &&
            matchesScreen(screen, entry.screen),
        );
        assert.ok(
          found,
          `${row.id}: no ${viewport} ru-RU frame in the registry for "${screen}"`,
        );
        frames.push(found);
      }
    }
  }
  return frames;
}

interface DeliveryCounts {
  readonly frames: number;
  readonly stamped: number;
  readonly legacy: number;
}

/**
 * Checks the bytes on disk against one registry row. A legacy frame is
 * exempt from the stamp comparison only: every delivery fact still applies.
 */
async function checkFrame(
  entry: RegistryShot,
  framesDir: string,
): Promise<"stamped" | "legacy"> {
  const name = imageName(entry);
  let png: Buffer;
  try {
    png = await readFile(join(framesDir, name));
  } catch (error) {
    if ((error as NodeJS.ErrnoException).code === "ENOENT") {
      assert.fail(`registered PNG is missing: ${name}`);
    }
    throw error;
  }

  assert.equal(sha256Hex(png), entry.sha256, `sha256 differs for ${name}`);
  assert.equal(
    png.length,
    entry.bytes,
    `PNG size differs from the registry: ${name}`,
  );
  const size = readPngSize(png);
  assert.deepEqual(
    size,
    { width: entry.width, height: entry.height },
    `PNG dimensions differ from the registry: ${name}`,
  );
  if (!entry.fullPage) {
    const viewport = VIEWPORTS[entry.viewport as keyof typeof VIEWPORTS];
    assert.ok(viewport, `unknown viewport: ${entry.viewport}`);
    assert.equal(
      size.width,
      viewport.width,
      `frame does not match its viewport: ${name}`,
    );
    assert.equal(
      size.height,
      viewport.height,
      `frame does not match its viewport height: ${name}`,
    );
  }

  if (entry.url === null) {
    assert.equal(
      entry.uploadedSha256,
      null,
      `unpublished frame claims a hash: ${name}`,
    );
    assert.equal(
      entry.uploadedAt,
      null,
      `unpublished frame claims an upload: ${name}`,
    );
  } else {
    assert.equal(
      entry.uploadedSha256,
      entry.sha256,
      `published hash differs from the frame: ${name}`,
    );
    assert.equal(
      entry.url?.split("/").pop(),
      `${entry.scenario}--${entry.screen}--${entry.viewport}-${entry.sha256.slice(0, 8)}.png`,
      `CDN key does not carry the current sha8: ${name}`,
    );
  }

  let proof: ShotProof | null;
  try {
    proof = readProof(png);
  } catch (error) {
    assert.fail(`corrupt proof chunk in ${name}: ${String(error)}`);
  }
  if (proof === null) return "legacy";

  assert.equal(
    proof.commit,
    entry.commit,
    `proof commit differs from the registry: ${name}`,
  );
  assert.equal(
    proof.screen,
    entry.screen,
    `proof screen differs from the registry: ${name}`,
  );
  assert.equal(
    proof.screen,
    name.split("--")[1],
    `proof screen differs from the file name: ${name}`,
  );
  return "stamped";
}

async function checkDelivery(
  registry: readonly RegistryShot[],
  framesDir: string,
): Promise<DeliveryCounts> {
  let stamped = 0;
  let legacy = 0;
  for (const entry of registry) {
    if ((await checkFrame(entry, framesDir)) === "stamped") stamped++;
    else legacy++;
  }
  return { frames: registry.length, stamped, legacy };
}

test("every registry frame is delivered and checked, legacy frames counted", async (t) => {
  const registry = await readRegistry(registryDir);
  const required = new Set(proofFrames(registry).map(imageName));

  const checked = await checkDelivery(registry, imagesDir);

  t.diagnostic(
    `frames ${checked.frames}: ${checked.stamped} stamped, ${checked.legacy} legacy; covered rows require ${required.size}`,
  );
  assert.ok(
    checked.frames >= required.size,
    `checked ${checked.frames} frames, but covered rows require ${required.size}`,
  );
});

/** A structurally valid PNG with no pixels: signature, IHDR, IEND. */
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
  return Buffer.concat([
    Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]),
    chunk("IHDR", Buffer.alloc(13)),
    chunk("IEND", Buffer.alloc(0)),
  ]);
}

interface DeliveryFixture {
  readonly dir: string;
  readonly registry: RegistryShot[];
}

async function fixture(
  proof: ShotProof | null,
  overrides: Partial<RegistryShot> = {},
): Promise<DeliveryFixture> {
  const dir = await mkdtemp(join(tmpdir(), "delivery-"));
  const png = proof === null ? minimalPng() : stampProof(minimalPng(), proof);
  await writeFile(join(dir, "home--home--desktop--ru-RU.png"), png);
  const entry: RegistryShot = {
    schema: 1,
    scenario: "home",
    screen: "home",
    route: "/home",
    viewport: "desktop",
    locale: "ru-RU",
    width: 0,
    height: 0,
    fullPage: true,
    bytes: png.length,
    sha256: sha256Hex(png),
    capturedAt: "2026-11-29T00:00:00Z",
    commit: "base-commit",
    baseURL: "http://localhost:1420",
    cdnBaseUrl: "http://localhost:8080",
    url: null,
    uploadedSha256: null,
    uploadedAt: null,
    ...overrides,
  };
  return { dir, registry: [entry] };
}

function homeProof(commit = "base-commit", screen = "home"): ShotProof {
  return { schema: 1, commit, screen };
}

test("stamped and legacy frames are both counted", async (t) => {
  const stamped = await fixture(homeProof());
  const legacy = await fixture(null);
  t.after(async () => {
    await rm(stamped.dir, { recursive: true, force: true });
    await rm(legacy.dir, { recursive: true, force: true });
  });

  const stampedCounts = await checkDelivery(stamped.registry, stamped.dir);
  const legacyCounts = await checkDelivery(legacy.registry, legacy.dir);

  assert.deepEqual(stampedCounts, { frames: 1, stamped: 1, legacy: 0 });
  assert.deepEqual(legacyCounts, { frames: 1, stamped: 0, legacy: 1 });
});

test("a proof commit that differs from the registry is red", async (t) => {
  const frames = await fixture(homeProof("forged-commit"));
  t.after(() => rm(frames.dir, { recursive: true, force: true }));

  await assert.rejects(
    checkDelivery(frames.registry, frames.dir),
    /proof commit differs/,
  );
});

test("a proof screen that differs from the registry is red", async (t) => {
  const frames = await fixture(homeProof("base-commit", "other"));
  t.after(() => rm(frames.dir, { recursive: true, force: true }));

  await assert.rejects(
    checkDelivery(frames.registry, frames.dir),
    /proof screen differs/,
  );
});

test("a wrong sha256 is red even for a legacy frame", async (t) => {
  const frames = await fixture(null, { sha256: "0".repeat(64) });
  t.after(() => rm(frames.dir, { recursive: true, force: true }));

  await assert.rejects(
    checkDelivery(frames.registry, frames.dir),
    /sha256 differs/,
  );
});

test("a damaged proof chunk is red, not a legacy frame", async (t) => {
  const frames = await fixture(homeProof());
  t.after(() => rm(frames.dir, { recursive: true, force: true }));
  const entry = frames.registry[0];
  const file = join(frames.dir, imageName(entry));
  const png = await readFile(file);
  png[png.length - 15] ^= 0xff;
  await writeFile(file, png);
  entry.bytes = png.length;
  entry.sha256 = sha256Hex(png);

  await assert.rejects(
    checkDelivery(frames.registry, frames.dir),
    /corrupt proof chunk/,
  );
});

test("byte-identical captures keep their own capture time", async () => {
  const registry = await readRegistry(registryDir);
  const bySha = new Map<string, RegistryShot[]>();
  for (const entry of registry) {
    bySha.set(entry.sha256, [...(bySha.get(entry.sha256) ?? []), entry]);
  }

  // A provenance fix that copies capturedAt from a neighbour leaves two
  // different screens with one timestamp although their frames were taken
  // separately. uwuwu#1691 had ten such records before the repair.
  for (const [sha, entries] of bySha) {
    const seen = new Map<string, string>();
    for (const entry of entries) {
      const screen = `${entry.scenario}--${entry.screen}--${entry.viewport}--${entry.locale}`;
      const previous = seen.get(entry.capturedAt);
      assert.ok(
        previous === undefined || previous === screen,
        `${sha.slice(0, 8)}: ${screen} reuses ${previous}'s capture time ${entry.capturedAt}`,
      );
      seen.set(entry.capturedAt, screen);
    }
  }
});

test("scenario-less variations stay exclusions, never coverage", async () => {
  const input = await buildStaticInput();
  const registry = await readRegistry(registryDir);

  // The five rows listed in uwuwu#1691 carry code `no-scenario`. When
  // #1736 adds a scenario for one of them, an exam key or a captured
  // screen appears and this test fails: the exclusion must be revisited.
  const scenarioLess = inventory.filter(
    (row) => row.exclusion?.code === "no-scenario",
  );

  for (const row of scenarioLess) {
    assert.equal(row.status, "excluded", `${row.id} must not claim coverage`);
    assert.equal(row.scenario, null, `${row.id} has a scenario now`);
    assert.ok(row.exclusion?.reason, `${row.id} has no exclusion reason`);

    const examined = input.examKeys.filter((key) => {
      const screen = key.slice(key.indexOf(":") + 1);
      return row.screens.some((pattern) => matchesScreen(pattern, screen));
    });
    assert.deepEqual(examined, [], `${row.id} now has an examined screen`);
    const captured = registry
      .filter((entry) =>
        row.screens.some((pattern) => matchesScreen(pattern, entry.screen)),
      )
      .map(imageName);
    assert.deepEqual(captured, [], `${row.id} now has a captured screen`);
  }
});
