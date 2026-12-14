import assert from "node:assert/strict";
import { mkdir, mkdtemp, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test, type TestContext } from "node:test";

import { checkDelivery } from "./coverage-delivery-checks.ts";
import { sha256Hex, stampProof, type ShotProof } from "./manifest.ts";
import { frameImagePath, type FrameEntry } from "./frames.ts";
import { minimalPng } from "./test-png.ts";

const PROOF: ShotProof = { schema: 1, commit: "base-commit", screen: "home" };

interface Size {
  readonly width: number;
  readonly height: number;
}

/**
 * A delivered frame whose frame entry can be broken after its bytes are
 * known, so the hash and CDN-key checks can use the real value. A non-empty
 * size isolates the width and height branches of the viewport check.
 */
async function frame(
  t: TestContext,
  mutate: (entry: FrameEntry) => void,
  dir?: string,
  size: Size = { width: 0, height: 0 },
): Promise<{ dir: string; entry: FrameEntry }> {
  const framesDir = dir ?? (await mkdtemp(join(tmpdir(), "delivery-aspect-")));
  if (dir === undefined) {
    t.after(() => rm(framesDir, { recursive: true, force: true }));
  }
  const png = stampProof(minimalPng(size.width, size.height), PROOF);
  const entry: FrameEntry = {
    schema: 1,
    scenario: "home",
    screen: "home",
    route: "/home",
    viewport: "desktop",
    locale: "ru-RU",
    width: size.width,
    height: size.height,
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
  const file = frameImagePath(entry, framesDir);
  await mkdir(join(file, ".."), { recursive: true });
  await writeFile(file, png);
  return { dir: framesDir, entry };
}

interface Aspect {
  readonly fact: string;
  readonly break: (entry: FrameEntry) => void;
  readonly expected: RegExp;
  readonly absent?: RegExp;
  readonly size?: Size;
}

/** Every message of the delivery check must come from a real broken fact. */
test("every delivery check is pinned by a defect in its own fact", async (t) => {
  const cases: readonly Aspect[] = [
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
      // 390×0 against the mobile viewport: width matches, height is missing.
      fact: "viewport height",
      break: (entry) => {
        entry.viewport = "mobile";
        entry.fullPage = false;
      },
      size: { width: 390, height: 0 },
      expected: /^frame does not match its viewport height/,
      absent: /^frame does not match its viewport:/,
    },
    {
      // 0×844 against the mobile viewport: height matches, width is missing.
      fact: "viewport width",
      break: (entry) => {
        entry.viewport = "mobile";
        entry.fullPage = false;
      },
      size: { width: 0, height: 844 },
      expected: /^frame does not match its viewport:/,
      absent: /^frame does not match its viewport height/,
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
      // ADR-067 §4: a published link must carry its upload facts. A
      // link without a hash is a separate defect from a wrong key.
      fact: "published link without hash",
      break: (entry) => {
        entry.url = "https://cdn.example/home--home--desktop-deadbeef.png";
        entry.uploadedSha256 = null;
      },
      expected: /^published link has no hash/,
      absent: /^CDN key does not carry/,
    },
    {
      // The URL describes the last upload, not the local frame. Both
      // a forged hash and a wrong key break this one invariant.
      fact: "published hash breaks the CDN key",
      break: (entry) => {
        entry.url = `https://cdn.example/home--home--desktop-${entry.sha256.slice(0, 8)}.png`;
        entry.uploadedSha256 = "0".repeat(64);
      },
      expected: /^CDN key does not carry the published sha8/,
    },
  ];

  for (const { fact, break: breakFact, expected, absent, size } of cases) {
    await t.test(fact, async (st) => {
      const frames = await frame(st, breakFact, undefined, size);
      const report = await checkDelivery([frames.entry], frames.dir);
      assert.ok(
        report.problems.some((problem) => expected.test(problem)),
        `${fact}: ${report.problems.join(" | ")}`,
      );
      if (absent !== undefined) {
        assert.ok(
          !report.problems.some((problem) => absent.test(problem)),
          `${fact} also reported a neighbouring problem: ${report.problems.join(" | ")}`,
        );
      }
    });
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
