import assert from "node:assert/strict";
import { mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test, type TestContext } from "node:test";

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

const BYTE_PROBLEM =
  /^(registered PNG is missing|sha256 differs|PNG (size|dimensions) differs|frame does not match its viewport|unknown viewport)/;
const LINK_PROBLEM =
  /^(unpublished frame|published link has no hash|CDN key does not carry the published sha8)/;
const PROOF_PROBLEM = /^(corrupt proof chunk|proof (commit|screen) differs)/;

function matchingProblems(report: DeliveryCounts, pattern: RegExp): string[] {
  return report.problems.filter((problem) => pattern.test(problem));
}

test("every registered frame is delivered with matching bytes and dimensions", async (t) => {
  const registry = await readRegistry(registryDir);
  const required = new Set(proofFrames(registry).map(imageName));

  const report = await checkDelivery(registry, imagesDir);

  t.diagnostic(
    `frames ${report.frames}: ${report.stamped} stamped, ${report.legacy} legacy, ${report.invalid} invalid; covered rows require ${required.size}`,
  );
  assert.deepEqual(matchingProblems(report, BYTE_PROBLEM), []);
});

test("every published link describes its last upload", async () => {
  const registry = await readRegistry(registryDir);

  const report = await checkDelivery(registry, imagesDir);

  assert.deepEqual(matchingProblems(report, LINK_PROBLEM), []);
});

test("every stamp matches its registry commit and screen", async () => {
  const registry = await readRegistry(registryDir);

  const report = await checkDelivery(registry, imagesDir);

  assert.deepEqual(matchingProblems(report, PROOF_PROBLEM), []);
});

test("every delivery problem is classified by one of the three checks", async () => {
  const registry = await readRegistry(registryDir);

  const report = await checkDelivery(registry, imagesDir);
  const classified = report.problems.filter(
    (problem) =>
      BYTE_PROBLEM.test(problem) ||
      LINK_PROBLEM.test(problem) ||
      PROOF_PROBLEM.test(problem),
  );

  assert.deepEqual(classified, [...report.problems]);
});

interface DeliveryFixture {
  readonly dir: string;
  readonly registry: RegistryShot[];
}

async function fixture(
  t: TestContext,
  proof: ShotProof | null,
  overrides: Partial<RegistryShot> = {},
): Promise<DeliveryFixture> {
  const dir = await mkdtemp(join(tmpdir(), "delivery-"));
  t.after(() => rm(dir, { recursive: true, force: true }));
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
  const stamped = await fixture(t, homeProof());
  const legacy = await fixture(t, null);

  const stampedReport = await checkDelivery(stamped.registry, stamped.dir);
  const legacyReport = await checkDelivery(legacy.registry, legacy.dir);

  assert.equal(stampedReport.frames, 1);
  assert.equal(stampedReport.stamped, 1);
  assert.equal(stampedReport.legacy, 0);
  assert.equal(stampedReport.invalid, 0);
  assert.equal(legacyReport.frames, 1);
  assert.equal(legacyReport.stamped, 0);
  assert.equal(legacyReport.legacy, 1);
  assert.equal(legacyReport.invalid, 0);
});

test("a proof commit that differs from the registry is red", async (t) => {
  const frames = await fixture(t, homeProof("forged-commit"));

  const report = await checkDelivery(frames.registry, frames.dir);

  assert.ok(
    report.problems.some((problem) => /proof commit differs/.test(problem)),
  );
});

test("a proof screen that differs from the registry is red", async (t) => {
  const frames = await fixture(t, homeProof(BASE_COMMIT, "other"));

  const report = await checkDelivery(frames.registry, frames.dir);

  assert.ok(
    report.problems.some((problem) => /proof screen differs/.test(problem)),
  );
});

test("a wrong sha256 is red even for a legacy frame", async (t) => {
  const frames = await fixture(t, null, { sha256: "0".repeat(64) });

  const report = await checkDelivery(frames.registry, frames.dir);

  assert.ok(report.problems.some((problem) => /sha256 differs/.test(problem)));
});

test("a damaged proof chunk is red, not a legacy frame", async (t) => {
  const frames = await fixture(t, homeProof());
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
  assert.equal(report.stamped, 0);
  assert.equal(report.legacy, 0);
  assert.equal(report.invalid, 1);
});

test("a missing PNG is red even for a legacy row", async (t) => {
  const frames = await fixture(t, null);
  await rm(join(frames.dir, imageName(frames.registry[0])));

  const report = await checkDelivery(frames.registry, frames.dir);

  assert.ok(
    report.problems.some((problem) =>
      /registered PNG is missing/.test(problem),
    ),
  );
  assert.equal(report.stamped, 0);
  assert.equal(report.legacy, 0);
  assert.equal(report.invalid, 1);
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

  // The five scenario-less rows of uwuwu#1691. Their exclusion code was
  // changed in #1736, so filtering by code would iterate an empty list
  // and assert nothing. Pin the rows by id instead: a scenario, an exam
  // key or a delivered frame must force a fresh look at the exclusion.
  const scenarioLessIds = [
    "variation:lesson-card-reversed",
    "variation:lesson-card-grammar-mutated",
    "variation:lesson-grammar-quiz",
    "variation:words-filters-inbox",
    "variation:sets-import-empty",
  ] as const;

  const scenarioLess = scenarioLessIds.map((id) => {
    const row = inventory.find((item) => item.id === id);
    assert.ok(row, `${id} disappeared from the inventory`);
    return row;
  });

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
