import assert from "node:assert/strict";
import { mkdtemp, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test, type TestContext } from "node:test";

import { checkDelivery, imageName } from "./coverage-delivery-checks.ts";
import { sha256Hex, stampProof, type ShotProof } from "./manifest.ts";
import type { RegistryShot } from "./registry.ts";
import { minimalPng } from "./test-png.ts";

const PROOF: ShotProof = { schema: 1, commit: "base-commit", screen: "home" };

/**
 * A delivered frame whose registry row can be broken after its bytes are
 * known, so the hash and CDN-key checks can use the real value.
 */
async function frame(
  t: TestContext,
  mutate: (entry: RegistryShot) => void,
  dir?: string,
): Promise<{ dir: string; entry: RegistryShot }> {
  const framesDir = dir ?? (await mkdtemp(join(tmpdir(), "delivery-aspect-")));
  if (dir === undefined) {
    t.after(() => rm(framesDir, { recursive: true, force: true }));
  }
  const png = stampProof(minimalPng(), PROOF);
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
  };
  mutate(entry);
  await writeFile(join(framesDir, imageName(entry)), png);
  return { dir: framesDir, entry };
}

/** Every message of the delivery check must come from a real broken fact. */
test("every delivery check is pinned by a defect in its own fact", async (t) => {
  const cases: ReadonlyArray<{
    readonly fact: string;
    readonly break: (entry: RegistryShot) => void;
    readonly expected: RegExp;
  }> = [
    {
      fact: "byte count",
      break: (entry) => {
        entry.bytes += 1;
      },
      expected: /^PNG size differs/,
    },
    {
      fact: "width",
      break: (entry) => {
        entry.width += 1;
      },
      expected: /^PNG dimensions differ/,
    },
    {
      fact: "height",
      break: (entry) => {
        entry.height += 1;
      },
      expected: /^PNG dimensions differ/,
    },
    {
      fact: "viewport size",
      break: (entry) => {
        entry.viewport = "mobile";
        entry.fullPage = false;
      },
      expected: /^frame does not match its viewport/,
    },
    {
      fact: "viewport name",
      break: (entry) => {
        entry.viewport = "ultra";
        entry.fullPage = false;
      },
      expected: /^unknown viewport/,
    },
    {
      fact: "unpublished hash",
      break: (entry) => {
        entry.uploadedSha256 = entry.sha256;
      },
      expected: /^unpublished frame claims a hash/,
    },
    {
      fact: "unpublished upload",
      break: (entry) => {
        entry.uploadedAt = "2026-11-29T00:00:00Z";
      },
      expected: /^unpublished frame claims an upload/,
    },
    {
      fact: "published hash",
      break: (entry) => {
        entry.url = `https://cdn.example/${imageName(entry)}`;
        entry.uploadedSha256 = "0".repeat(64);
      },
      expected: /^published hash differs/,
    },
    {
      fact: "CDN key",
      break: (entry) => {
        entry.url = "https://cdn.example/home--home--desktop-deadbeef.png";
        entry.uploadedSha256 = entry.sha256;
      },
      expected: /^CDN key does not carry/,
    },
  ];

  for (const { fact, break: breakFact, expected } of cases) {
    const frames = await frame(t, breakFact);
    const report = await checkDelivery([frames.entry], frames.dir);
    assert.ok(
      report.problems.some((problem) => expected.test(problem)),
      `${fact}: ${report.problems.join(" | ")}`,
    );
  }
});

test("one broken frame does not hide the problems of the next one", async (t) => {
  const first = await frame(t, (entry) => {
    entry.bytes += 1;
  });
  const second = await frame(
    t,
    (entry) => {
      entry.scenario = "other";
      entry.uploadedSha256 = entry.sha256;
    },
    first.dir,
  );

  const report = await checkDelivery([first.entry, second.entry], first.dir);

  assert.ok(report.problems.some((p) => /^PNG size differs/.test(p)));
  assert.ok(
    report.problems.some((p) => /^unpublished frame claims a hash/.test(p)),
  );
});
