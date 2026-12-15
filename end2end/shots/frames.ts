import {
  copyFile,
  mkdir,
  readdir,
  readFile,
  writeFile,
} from "node:fs/promises";
import { join } from "node:path";

import {
  parseInventoryToml,
  serializeInventoryToml,
  type Inventory,
  type InventoryState,
} from "./inventory-toml.ts";
import { descriptors, scenarioFeatures } from "./inventory.generated.ts";
import {
  readPngSize,
  readProof,
  repoImageName,
  sha256Hex,
  type ShotEntry,
} from "./manifest.ts";
import { VIEWPORTS, type ViewportTag } from "./viewports.ts";

/**
 * The committed frames of the documentation contour (uwuwu#1844): PNG files
 * under `end2end/documentation/features/<feature>/screenshots/`, named by the
 * stable frame key `<scenario>--<screen>--<viewport>--<locale>.png`.
 *
 * There is no JSON registry anymore: a frame entry is derived from the PNG
 * bytes on disk (size, dimensions, proof stamp) plus the published CDN link
 * recorded in `inventory.toml`. The inventory stays the single source of
 * truth; this module is the filesystem projection of it.
 */

export interface FrameEntry {
  schema: 1;
  scenario: string;
  screen: string;
  route: string;
  viewport: string;
  locale: string;
  width: number;
  height: number;
  fullPage: boolean;
  bytes: number;
  sha256: string;
  capturedAt: string;
  commit: string;
  baseURL: string;
  cdnBaseUrl: string;
  url: string | null;
  uploadedSha256: string | null;
  uploadedAt: string | null;
}

/** A published capture (CDN upload facts). */
export interface UploadInfo {
  url: string;
  sha256: string;
  uploadedAt: string;
}

/** Documentation contour root inside a checkout. */
export function documentationDir(repoRoot: string): string {
  return join(repoRoot, "end2end", "documentation");
}

/** Feature folder of a scenario (falls back to `misc` for unknown ids). */
export function featureForScenario(scenario: string): string {
  return scenarioFeatures[scenario] ?? "misc";
}

/** Full frame key of an entry: `<scenario>--<screen>--<viewport>--<locale>`. */
export function frameKey(entry: {
  scenario: string;
  screen: string;
  viewport: string;
  locale: string;
}): string {
  return `${entry.scenario}--${entry.screen}--${entry.viewport}--${entry.locale}`;
}

/** PNG path of a frame inside the documentation contour. */
export function frameImagePath(
  entry: { scenario: string; screen: string; viewport: string; locale: string },
  docDir: string,
): string {
  return join(
    docDir,
    "features",
    featureForScenario(entry.scenario),
    "screenshots",
    `${frameKey(entry)}.png`,
  );
}

function parseFrameName(name: string): {
  scenario: string;
  screen: string;
  viewport: string;
  locale: string;
} | null {
  const stem = name.replace(/\.png$/, "");
  const parts = stem.split("--");
  if (parts.length < 4) return null;
  const locale = parts[parts.length - 1] as string;
  const viewport = parts[parts.length - 2] as string;
  const scenario = parts[0] as string;
  const screen = parts.slice(1, -2).join("--");
  return { scenario, screen, viewport, locale };
}

async function publishedByFrame(
  docDir: string,
): Promise<Record<string, UploadInfo>> {
  // A missing inventory (unit fixtures) means no published links; a broken
  // one is a loud error — never a silent "nothing was ever published".
  let text: string;
  try {
    text = await readFile(join(docDir, "inventory.toml"), "utf-8");
  } catch (error) {
    if ((error as NodeJS.ErrnoException).code === "ENOENT") return {};
    throw error;
  }
  const inventory = parseInventoryToml(text);
  const published: Record<string, UploadInfo> = {};
  for (const state of inventory.states) {
    for (const frame of state.published) {
      published[frame.frame] = {
        url: frame.url,
        sha256: frame.uploadedSha256,
        uploadedAt: frame.uploadedAt,
      };
    }
  }
  return published;
}

/** Reads every committed frame in the documentation contour. */
export async function readFrames(docDir: string): Promise<FrameEntry[]> {
  const published = await publishedByFrame(docDir);
  const featuresDir = join(docDir, "features");
  let featureNames: string[];
  try {
    featureNames = await readdir(featuresDir);
  } catch {
    return [];
  }
  const entries: FrameEntry[] = [];
  for (const feature of featureNames.sort()) {
    const shotsDir = join(featuresDir, feature, "screenshots");
    let files: string[];
    try {
      files = await readdir(shotsDir);
    } catch {
      continue;
    }
    for (const file of files.filter((name) => name.endsWith(".png")).sort()) {
      const parsed = parseFrameName(file);
      if (!parsed) continue;
      const png = await readFile(join(shotsDir, file));
      const size = readPngSize(png);
      let proof: ReturnType<typeof readProof>;
      try {
        proof = readProof(png);
      } catch {
        proof = null;
      }
      const viewport = VIEWPORTS[parsed.viewport as ViewportTag];
      const link = published[frameKey(parsed)];
      entries.push({
        schema: 1,
        scenario: parsed.scenario,
        screen: parsed.screen,
        route: descriptors[parsed.scenario]?.route ?? "",
        viewport: parsed.viewport,
        locale: parsed.locale,
        width: size.width,
        height: size.height,
        fullPage: viewport !== undefined && size.height > viewport.height,
        bytes: png.length,
        sha256: sha256Hex(png),
        capturedAt: "",
        commit: proof?.commit ?? "",
        baseURL: "",
        cdnBaseUrl: "",
        url: link?.url ?? null,
        uploadedSha256: link?.sha256 ?? null,
        uploadedAt: link?.uploadedAt ?? null,
      });
    }
  }
  return entries;
}

export function matchesScreenPattern(pattern: string, screen: string): boolean {
  return pattern.endsWith("*")
    ? screen.startsWith(pattern.slice(0, -1))
    : pattern === screen;
}

/** Forbidden vocabulary of the human-facing README/feature texts. */
export const FORBIDDEN_TEXT_PATTERNS: readonly RegExp[] = [
  /\.(ts|tsx|js|jsx|py|rs)\b/,
  /\b(ScenarioDescriptor|CoverageRow|FrameEntry|ShotEntry|lessonSeed|walkPinnedHand)\b/,
  /(^|\n)\s*(import|export|interface|function|const|let|class)\s/,
];

/** States claiming a frame: covered, non-alias, scenario/screen/viewport match. */
export function owningStatesForFrame(
  frame: { scenario: string; screen: string; viewport: string },
  states: readonly InventoryState[],
): InventoryState[] {
  return states.filter(
    (state) =>
      state.status === "covered" &&
      state.aliasOf === undefined &&
      state.scenario === frame.scenario &&
      state.viewports.includes(frame.viewport) &&
      state.screens.some((pattern) =>
        matchesScreenPattern(pattern, frame.screen),
      ),
  );
}

/** Frame keys occurring more than once (the same PNG copied into two folders). */
export function duplicateFrameKeys(
  frames: readonly {
    scenario: string;
    screen: string;
    viewport: string;
    locale: string;
  }[],
): string[] {
  const seen = new Set<string>();
  const duplicates = new Set<string>();
  for (const frame of frames) {
    const key = frameKey(frame);
    if (seen.has(key)) duplicates.add(key);
    seen.add(key);
  }
  return [...duplicates].sort();
}

/** Dimension problem of a frame against viewports.ts, or null when it fits. */
export function frameSizeProblem(
  viewportTag: string,
  width: number,
  height: number,
): string | null {
  const viewport = VIEWPORTS[viewportTag as ViewportTag];
  if (viewport === undefined) return `unknown viewport: ${viewportTag}`;
  if (width !== viewport.width)
    return `width ${width} != viewport ${viewport.width}`;
  if (height < viewport.height)
    return `height ${height} below viewport ${viewport.height}`;
  return null;
}

/**
 * Applies the published-link facts of one frame to the inventory:
 * sets them on upload, drops a stale link when an unpublished recapture
 * replaced the published picture. Returns the updated inventory text.
 */
export function applyPublishedFact(
  inventory: Inventory,
  entry: ShotEntry,
  upload?: UploadInfo,
): Inventory {
  const key = frameKey(entry);
  const states = inventory.states.map((state) => {
    const owned =
      !state.aliasOf &&
      state.scenario === entry.scenario &&
      state.screens.some((pattern) =>
        matchesScreenPattern(pattern, entry.screen),
      ) &&
      state.viewports.includes(entry.viewport);
    if (!owned && !state.published.some((frame) => frame.frame === key))
      return state;
    let published = state.published.filter((frame) => frame.frame !== key);
    if (upload && owned) {
      published = [
        ...published,
        {
          frame: key,
          url: upload.url,
          uploadedSha256: upload.sha256,
          uploadedAt: upload.uploadedAt,
        },
      ];
    }
    return { ...state, published };
  });
  return { ...inventory, states };
}

/**
 * Drops the published links of the named frames (the proof prologue,
 * uwuwu#2555): a frame whose published link is already gone — or a key no
 * inventory state publishes — is a loud error naming the key, so a stale
 * prologue can never pass as a successful one.
 */
export function dropPublishedLinks(
  inventory: Inventory,
  keys: readonly string[],
): Inventory {
  const published = new Set(
    inventory.states.flatMap((state) =>
      state.published.map((frame) => frame.frame),
    ),
  );
  for (const key of keys) {
    if (!published.has(key)) {
      throw new Error(
        `drop-published: frame "${key}" has no published link in inventory.toml`,
      );
    }
  }
  const dropped = new Set(keys);
  return {
    ...inventory,
    states: inventory.states.map((state) => ({
      ...state,
      published: state.published.filter((frame) => !dropped.has(frame.frame)),
    })),
  };
}

/**
 * File wrapper of the proof prologue: drops the named published links from
 * `documentation/inventory.toml` with the canonical serializer, writing only
 * on change. Returns the dropped keys. The caller regenerates the
 * projection and commits both files before the proof anchor.
 */
export async function dropPublishedLinksFromInventory(
  docDir: string,
  keys: readonly string[],
): Promise<string[]> {
  const tomlPath = join(docDir, "inventory.toml");
  const text = await readFile(tomlPath, "utf-8");
  const updated = dropPublishedLinks(parseInventoryToml(text), keys);
  const serialized = serializeInventoryToml(updated);
  if (serialized !== text) {
    await writeFile(tomlPath, serialized, "utf-8");
  }
  return [...keys];
}

/**
 * Copies a captured PNG into its feature folder and records the upload
 * facts (when publishing) in `inventory.toml`. The caller regenerates
 * `inventory.generated.ts` once after a batch of merges.
 */
export async function mergeFrame(
  docDir: string,
  entry: ShotEntry,
  upload?: UploadInfo,
): Promise<FrameEntry> {
  const target = frameImagePath(entry, docDir);
  await mkdir(join(target, ".."), { recursive: true });
  await copyFile(entry.file, target);
  const tomlPath = join(docDir, "inventory.toml");
  let tomlText: string | null = null;
  try {
    tomlText = await readFile(tomlPath, "utf-8");
  } catch (error) {
    // A checkout without an inventory (unit fixtures) keeps just the PNG;
    // every other failure — and any parse/write error below — is loud: a
    // lost published fact must never read as a successful publish.
    if ((error as NodeJS.ErrnoException).code !== "ENOENT") throw error;
  }
  if (tomlText !== null) {
    const inventory = parseInventoryToml(tomlText);
    const updated = applyPublishedFact(inventory, entry, upload);
    const serialized = serializeInventoryToml(updated);
    if (serialized !== tomlText) {
      await writeFile(tomlPath, serialized, "utf-8");
    }
  }
  const png = await readFile(target);
  const size = readPngSize(png);
  return {
    schema: 1,
    scenario: entry.scenario,
    screen: entry.screen,
    route: entry.route,
    viewport: entry.viewport,
    locale: entry.locale,
    width: size.width,
    height: size.height,
    fullPage: entry.fullPage,
    bytes: png.length,
    sha256: sha256Hex(png),
    capturedAt: entry.capturedAt,
    commit: entry.commit,
    baseURL: entry.baseURL,
    cdnBaseUrl: entry.cdnBaseUrl,
    url: upload?.url ?? null,
    uploadedSha256: upload?.sha256 ?? null,
    uploadedAt: upload?.uploadedAt ?? null,
  };
}

/** File name of a frame PNG — `repoImageName` over a frame entry. */
export function frameFileName(entry: FrameEntry): string {
  return repoImageName({ ...entry, viewport: entry.viewport as ViewportTag });
}
