import assert from "node:assert/strict";
import { mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";

import { matchesScreen } from "./coverage-checks.ts";
import {
  checkDelivery,
  imageName,
  proofFrames,
  type DeliveryCounts,
} from "./coverage-delivery-checks.ts";
import { buildStaticInput } from "./coverage-input.ts";
import { inventory } from "./coverage-inventory.ts";
import { repoRoot } from "./config.ts";
import { sha256Hex, stampProof, type ShotProof } from "./manifest.ts";
import { readRegistry, type RegistryShot } from "./registry.ts";
import { minimalPng } from "./test-png.ts";

const imagesDir = join(repoRoot, "docs/ui-screenshots/images");
const registryDir = join(repoRoot, "docs/ui-screenshots/shots");
const BASE_COMMIT = "base-commit";
const BASE_SCREEN = "home";

function matchingProblems(report: DeliveryCounts, pattern: RegExp): string[] {
  return report.problems.filter((problem) => pattern.test(problem));
}

test("every registered frame is delivered with matching bytes and dimensions", async (t) => {
  const registry = await readRegistry(registryDir);
  const required = new Set(proofFrames(registry).map(imageName));

  const report = await checkDelivery(registry, imagesDir);

  t.diagnostic(
    `frames ${report.frames}: ${report.stamped} stamped, ${report.legacy} legacy; covered rows require ${required.size}`,
  );
  assert.deepEqual(
    matchingProblems(report, /missing|sha256|size|dimensions|viewport/),
    [],
  );
});

test("every published link points at the frame it describes", async () => {
  const registry = await readRegistry(registryDir);

  const report = await checkDelivery(registry, imagesDir);

  assert.deepEqual(
    matchingProblems(report, /unpublished|published hash|CDN key/),
    [],
  );
});

test("every stamp matches its registry commit and screen", async () => {
  const registry = await readRegistry(registryDir);

  const report = await checkDelivery(registry, imagesDir);

  assert.deepEqual(matchingProblems(report, /proof/), []);
});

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
  const entry: RegistryShot = {
    schema: 1,
    scenario: "home",
    screen: BASE_SCREEN,
    route: "/home",
    viewport: "desktop",
    locale: "ru-RU",
    width: 0,
    height: 0,
    fullPage: true,
    bytes: png.length,
    sha256: sha256Hex(png),
    capturedAt: "2026-11-29T00:00:00Z",
    commit: BASE_COMMIT,
    baseURL: "http://localhost:1420",
    cdnBaseUrl: "http://localhost:8080",
    url: null,
    uploadedSha256: null,
    uploadedAt: null,
    ...overrides,
  };
  await writeFile(join(dir, imageName(entry)), png);
  return { dir, registry: [entry] };
}

function homeProof(commit = BASE_COMMIT, screen = BASE_SCREEN): ShotProof {
  return { schema: 1, commit, screen };
}

test("stamped and legacy frames are both counted", async (t) => {
  const stamped = await fixture(homeProof());
  const legacy = await fixture(null);
  t.after(async () => {
    await rm(stamped.dir, { recursive: true, force: true });
    await rm(legacy.dir, { recursive: true, force: true });
  });

  const stampedReport = await checkDelivery(stamped.registry, stamped.dir);
  const legacyReport = await checkDelivery(legacy.registry, legacy.dir);

  assert.equal(stampedReport.frames, 1);
  assert.equal(stampedReport.stamped, 1);
  assert.equal(stampedReport.legacy, 0);
  assert.equal(legacyReport.frames, 1);
  assert.equal(legacyReport.stamped, 0);
  assert.equal(legacyReport.legacy, 1);
});

test("a proof commit that differs from the registry is red", async (t) => {
  const frames = await fixture(homeProof("forged-commit"));
  t.after(() => rm(frames.dir, { recursive: true, force: true }));

  const report = await checkDelivery(frames.registry, frames.dir);

  assert.ok(
    report.problems.some((problem) => /proof commit differs/.test(problem)),
  );
});

test("a proof screen that differs from the registry is red", async (t) => {
  const frames = await fixture(homeProof(BASE_COMMIT, "other"));
  t.after(() => rm(frames.dir, { recursive: true, force: true }));

  const report = await checkDelivery(frames.registry, frames.dir);

  assert.ok(
    report.problems.some((problem) => /proof screen differs/.test(problem)),
  );
});

test("a wrong sha256 is red even for a legacy frame", async (t) => {
  const frames = await fixture(null, { sha256: "0".repeat(64) });
  t.after(() => rm(frames.dir, { recursive: true, force: true }));

  const report = await checkDelivery(frames.registry, frames.dir);

  assert.ok(report.problems.some((problem) => /sha256 differs/.test(problem)));
});

test("a damaged proof chunk is red, not a legacy frame", async (t) => {
  const frames = await fixture(homeProof());
  t.after(() => rm(frames.dir, { recursive: true, force: true }));
  const entry = frames.registry[0];
  const file = join(frames.dir, imageName(entry));
  const png = await readFile(file);
  // IEND occupies the last 12 bytes; the four bytes before it are the tEXt CRC.
  png[png.length - 15] ^= 0xff;
  await writeFile(file, png);
  entry.bytes = png.length;
  entry.sha256 = sha256Hex(png);

  const report = await checkDelivery(frames.registry, frames.dir);

  assert.ok(
    report.problems.some((problem) => /corrupt proof chunk/.test(problem)),
  );
});

test("a missing PNG is red even for a legacy row", async (t) => {
  const frames = await fixture(null);
  t.after(() => rm(frames.dir, { recursive: true, force: true }));
  await rm(join(frames.dir, imageName(frames.registry[0])));

  const report = await checkDelivery(frames.registry, frames.dir);

  assert.ok(
    report.problems.some((problem) =>
      /registered PNG is missing/.test(problem),
    ),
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
