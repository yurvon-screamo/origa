import assert from "node:assert/strict";
import { access, readFile, readdir } from "node:fs/promises";
import { join } from "node:path";
import { test } from "node:test";

import { repoRoot } from "./config.ts";
import { documentationDir, frameKey } from "./frames.ts";
import {
  descriptors,
  scenarioFeatures,
  states,
} from "./inventory.generated.ts";
import {
  parseInventoryToml,
  serializeInventoryToml,
} from "./inventory-toml.ts";
import { sha256Hex } from "./manifest.ts";
import { renderGenModule } from "../scripts/gen-inventory.ts";
import { VIEWPORTS, type ViewportTag } from "./viewports.ts";

/**
 * The documentation contour contract (uwuwu#1844): inventory.toml is the
 * single source of truth; this test proves the folders, README/feature
 * indexes, PNGs, dimensions and published links agree with it — and that
 * the legacy carriers (JSON registry, central index, catalog) are gone.
 * Pixel freshness against HEAD is deliberately NOT claimed here (ADR-089);
 * structural consistency is.
 */

const docDir = documentationDir(repoRoot);

const FORBIDDEN: readonly RegExp[] = [
  /\.(ts|tsx|js|jsx|py|rs)\b/,
  /\b(ScenarioDescriptor|CoverageRow|FrameEntry|ShotEntry|lessonSeed|walkPinnedHand)\b/,
  /(^|\n)\s*(import|export|interface|function|const|let|class)\s/,
];

function tagOf(id: string): string {
  return id.replace(":", "-");
}

function matchesScreen(pattern: string, screen: string): boolean {
  return pattern.endsWith("*")
    ? screen.startsWith(pattern.slice(0, -1))
    : pattern === screen;
}

interface DiskFrame {
  readonly scenario: string;
  readonly screen: string;
  readonly viewport: string;
  readonly locale: string;
  readonly path: string;
}

async function diskFrames(): Promise<DiskFrame[]> {
  const frames: DiskFrame[] = [];
  const featuresDir = join(docDir, "features");
  for (const feature of (await readdir(featuresDir)).sort()) {
    const shotsDir = join(featuresDir, feature, "screenshots");
    for (const file of (await readdir(shotsDir))
      .filter((n) => n.endsWith(".png"))
      .sort()) {
      const parts = file.replace(/\.png$/, "").split("--");
      frames.push({
        scenario: parts[0] as string,
        screen: parts.slice(1, -2).join("--"),
        viewport: parts[parts.length - 2] as string,
        locale: parts[parts.length - 1] as string,
        path: join(shotsDir, file),
      });
    }
  }
  return frames;
}

function owningStates(frame: DiskFrame) {
  return states.filter(
    (state) =>
      state.status === "covered" &&
      state.aliasOf === undefined &&
      state.scenario === frame.scenario &&
      state.viewports.includes(frame.viewport) &&
      state.screens.some((pattern) => matchesScreen(pattern, frame.screen)),
  );
}

test("inventory.toml is canonical and the generated module matches it", async () => {
  const text = await readFile(join(docDir, "inventory.toml"), "utf-8");
  const parsed = parseInventoryToml(text);
  assert.equal(serializeInventoryToml(parsed), text);
  const genText = await readFile(
    join(repoRoot, "end2end/shots/inventory.generated.ts"),
    "utf-8",
  );
  assert.equal(renderGenModule(parsed), genText);
});

test("every feature folder carries README and feature file indexing its states", async () => {
  const features = [...new Set(states.map((state) => state.feature))].sort();
  for (const feature of features) {
    const dir = join(docDir, "features", feature);
    const readme = await readFile(join(dir, "README.md"), "utf-8");
    const featureText = await readFile(
      join(dir, `${feature}.feature`),
      "utf-8",
    );
    const expected = states
      .filter((state) => state.feature === feature)
      .map((state) => tagOf(state.id))
      .sort();
    const tagged = [...featureText.matchAll(/@([\w-]+)/g)]
      .map((m) => m[1] as string)
      .sort();
    assert.deepEqual(tagged, expected, `${feature}: feature tags`);
    for (const tag of expected) {
      assert.ok(readme.includes(tag), `${feature}: README misses ${tag}`);
    }
    for (const pattern of FORBIDDEN) {
      assert.doesNotMatch(
        readme,
        pattern,
        `${feature} README forbidden pattern ${pattern}`,
      );
      assert.doesNotMatch(
        featureText,
        pattern,
        `${feature} feature forbidden pattern ${pattern}`,
      );
    }
    assert.match(readme, /Что видит пользователь/);
    assert.match(readme, /Что может сделать пользователь/);
  }
});

test("every covered state has its frames; every frame has an owner", async () => {
  const frames = await diskFrames();
  // A frame may be claimed by a page row and a variation row describing the
  // same screen (16 such pairs in the live inventory); what must not happen
  // is a frame with no owner, or the same frame copied into two folders.
  const keys = frames.map((frame) => frameKey(frame));
  assert.equal(new Set(keys).size, keys.length, "duplicate frame key on disk");
  for (const frame of frames) {
    const owners = owningStates(frame);
    assert.ok(owners.length >= 1, `${frameKey(frame)} has no owning state`);
  }
  for (const state of states) {
    if (state.status !== "covered" || state.aliasOf !== undefined) continue;
    assert.ok(state.scenario, `${state.id} covered without scenario`);
    const descriptor = descriptors[state.scenario as string];
    assert.ok(descriptor, `${state.id} scenario not in inventory`);
    const folder = scenarioFeatures[state.scenario as string];
    for (const viewport of state.viewports) {
      for (const screen of state.screens) {
        const found = frames.some(
          (frame) =>
            frame.scenario === state.scenario &&
            frame.viewport === viewport &&
            frame.locale === descriptor.locale &&
            matchesScreen(screen, frame.screen) &&
            frame.path.includes(
              join("features", folder as string, "screenshots"),
            ),
        );
        assert.ok(
          found,
          `${state.id}: no ${viewport} ${descriptor.locale} frame for "${screen}"`,
        );
      }
    }
  }
});

test("frame dimensions follow viewports.ts (fullPage may be taller)", async () => {
  const { readPngSize } = await import("./manifest.ts");
  for (const frame of await diskFrames()) {
    const viewport = VIEWPORTS[frame.viewport as ViewportTag];
    assert.ok(
      viewport,
      `${frameKey(frame)}: unknown viewport ${frame.viewport}`,
    );
    const size = readPngSize(await readFile(frame.path));
    assert.equal(size.width, viewport.width, `${frameKey(frame)} width`);
    assert.ok(
      size.height >= viewport.height,
      `${frameKey(frame)} height below viewport`,
    );
  }
});

test("published links describe the committed bytes", async () => {
  for (const state of states) {
    for (const published of state.published) {
      const parts = published.frame.split("--");
      const frame = {
        scenario: parts[0] as string,
        screen: parts.slice(1, -2).join("--"),
        viewport: parts[parts.length - 2] as string,
        locale: parts[parts.length - 1] as string,
      };
      const png = await readFile(
        join(
          docDir,
          "features",
          scenarioFeatures[frame.scenario] as string,
          "screenshots",
          `${published.frame}.png`,
        ),
      );
      assert.equal(
        sha256Hex(png),
        published.uploadedSha256,
        `${published.frame} sha`,
      );
      assert.equal(
        published.url.split("/").pop(),
        `${frame.scenario}--${frame.screen}--${frame.viewport}-${published.uploadedSha256.slice(0, 8)}.png`,
        `${published.frame} url`,
      );
    }
  }
});

test("excluded states claim no scenario; aliases point at covered targets", () => {
  for (const state of states) {
    if (state.status === "excluded") {
      assert.equal(state.scenario, null, `${state.id} excluded with scenario`);
      assert.ok(state.exclusion?.reason, `${state.id} excluded without reason`);
    }
    if (state.aliasOf !== undefined) {
      const target = states.find(
        (item) => item.route === state.aliasOf && item.aliasOf === undefined,
      );
      assert.ok(
        target?.status === "covered",
        `${state.id} alias target not covered`,
      );
    }
  }
});

test("legacy carriers are gone", async () => {
  const legacy = [
    join(repoRoot, "docs/ui-screenshots"),
    join(repoRoot, "end2end/shots/catalog.ts"),
    join(repoRoot, "end2end/shots/coverage-inventory.ts"),
    join(repoRoot, "end2end/shots/registry.ts"),
    join(repoRoot, "end2end/shots/index.ts"),
  ];
  for (const path of legacy) {
    await assert.rejects(access(path), `${path} still exists`);
  }
});
