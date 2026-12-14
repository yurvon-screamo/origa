import { readFile } from "node:fs/promises";
import { join } from "node:path";

import { matchesScreen } from "./coverage-checks.ts";
import { inventory } from "./coverage-inventory.ts";
import {
  readProof,
  readPngSize,
  repoImageName,
  sha256Hex,
  type ShotProof,
} from "./manifest.ts";
import type { RegistryShot } from "./registry.ts";
import { extraViewports, sourceDigestForRow } from "./source-digest.ts";
import type { CoverageRow } from "./coverage-types.ts";
import { VIEWPORTS, type ViewportTag } from "./viewports.ts";

export interface DeliveryCounts {
  readonly frames: number;
  readonly stamped: number;
  readonly legacy: number;
  readonly invalid: number;
  readonly problems: readonly string[];
}

/** The store's own naming rule, with the registry's string viewport narrowed. */
export function imageName(entry: RegistryShot): string {
  return repoImageName({ ...entry, viewport: entry.viewport as ViewportTag });
}

/** Frames the committed inventory claims as proof of its covered rows. */
export function proofFrames(registry: readonly RegistryShot[]): RegistryShot[] {
  const frames: RegistryShot[] = [];
  for (const row of inventory.filter((item) => item.status === "covered")) {
    if (!row.scenario) throw new Error(`${row.id} has no scenario`);
    for (const viewport of row.viewports) {
      for (const screen of row.screens) {
        const found = registry.find(
          (entry) =>
            entry.scenario === row.scenario &&
            entry.viewport === viewport &&
            entry.locale === "ru-RU" &&
            matchesScreen(screen, entry.screen),
        );
        if (!found) {
          throw new Error(
            `${row.id}: no ${viewport} ru-RU frame in the registry for "${screen}"`,
          );
        }
        frames.push(found);
      }
    }
  }
  return frames;
}

function checkBytes(
  entry: RegistryShot,
  png: Buffer,
  name: string,
  problems: string[],
): void {
  if (sha256Hex(png) !== entry.sha256)
    problems.push(`sha256 differs for ${name}`);
  if (png.length !== entry.bytes) {
    problems.push(`PNG size differs from the registry: ${name}`);
  }
  const size = readPngSize(png);
  if (size.width !== entry.width || size.height !== entry.height) {
    problems.push(`PNG dimensions differ from the registry: ${name}`);
  }
  if (entry.fullPage) return;

  const viewport = VIEWPORTS[entry.viewport as keyof typeof VIEWPORTS];
  if (viewport === undefined) {
    problems.push(`unknown viewport: ${entry.viewport}`);
    return;
  }
  if (size.width !== viewport.width) {
    problems.push(`frame does not match its viewport: ${name}`);
  }
  if (size.height !== viewport.height) {
    problems.push(`frame does not match its viewport height: ${name}`);
  }
}

function checkLink(
  entry: RegistryShot,
  name: string,
  problems: string[],
): void {
  if (entry.url === null) {
    if (entry.uploadedSha256 !== null) {
      problems.push(`unpublished frame claims a hash: ${name}`);
    }
    if (entry.uploadedAt !== null) {
      problems.push(`unpublished frame claims an upload: ${name}`);
    }
    return;
  }
  // ADR-067 §4: a local recapture keeps the last published link until
  // the new frame is uploaded. The URL describes that upload, not the
  // bytes currently on disk.
  if (entry.uploadedSha256 === null) {
    problems.push(`published link has no hash: ${name}`);
    return;
  }
  const key = `${entry.scenario}--${entry.screen}--${entry.viewport}-${entry.uploadedSha256.slice(0, 8)}.png`;
  if (entry.url.split("/").pop() !== key) {
    problems.push(`CDN key does not carry the published sha8: ${name}`);
  }
}

function checkStamp(
  entry: RegistryShot,
  png: Buffer,
  name: string,
  problems: string[],
): "stamped" | "legacy" | "invalid" {
  let proof: ShotProof | null;
  try {
    proof = readProof(png);
  } catch (error) {
    problems.push(`corrupt proof chunk in ${name}: ${String(error)}`);
    return "invalid";
  }
  if (proof === null) return "legacy";

  if (proof.commit !== entry.commit) {
    problems.push(`proof commit differs from the registry: ${name}`);
  }
  if (proof.screen !== entry.screen) {
    problems.push(`proof screen differs from the registry: ${name}`);
  }
  return "stamped";
}

/**
 * Compares one delivered frame with its registry row. A legacy frame is
 * exempt from the stamp comparison only; every delivery fact still applies.
 * Problems are collected so one bad frame cannot hide the rest of the run.
 */
async function checkFrame(
  entry: RegistryShot,
  framesDir: string,
  problems: string[],
): Promise<"stamped" | "legacy" | "invalid"> {
  const name = imageName(entry);
  let png: Buffer;
  try {
    png = await readFile(join(framesDir, name));
  } catch (error) {
    if ((error as NodeJS.ErrnoException).code === "ENOENT") {
      problems.push(`registered PNG is missing: ${name}`);
      return "invalid";
    }
    throw error;
  }

  checkBytes(entry, png, name, problems);
  checkLink(entry, name, problems);
  return checkStamp(entry, png, name, problems);
}

export interface DeliveryOptions {
  /** Tree the scoped carrier digests are recomputed from (uwuwu#2501). */
  readonly repoRoot?: string;
  /** Inventory rows to scope by; defaults to the committed inventory. */
  readonly rows?: readonly CoverageRow[];
}

function cureCommand(row: CoverageRow, viewport: ViewportTag): string {
  return (
    `recapture with npm run shots -- capture --scenario ${row.scenario}` +
    ` --viewports ${viewport} --label <label>`
  );
}

/**
 * Forced recapture (uwuwu#2501): a frame scoped by a named tag outside the
 * default pair must carry its row's carrier digest in the proof stamp,
 * equal to the digest recomputed from the current tree. Missing, legacy
 * or stale stamps are red with the row, tag and frame named — fail closed.
 */
/** Proof of a delivered frame; undefined when the frame or stamp is already red above. */
async function frameProof(
  framesDir: string,
  name: string,
): Promise<ShotProof | null | undefined> {
  let png: Buffer;
  try {
    png = await readFile(join(framesDir, name));
  } catch {
    return undefined;
  }
  try {
    return readProof(png);
  } catch {
    return undefined;
  }
}

interface ScopedFrameInput {
  readonly registry: readonly RegistryShot[];
  readonly framesDir: string;
  readonly row: CoverageRow;
  readonly viewport: ViewportTag;
  readonly screen: string;
  readonly expected: string;
  readonly problems: string[];
}

async function checkScopedFrame(input: ScopedFrameInput): Promise<void> {
  const { registry, framesDir, row, viewport, screen, expected, problems } =
    input;
  const entry = registry.find(
    (candidate) =>
      candidate.scenario === row.scenario &&
      candidate.viewport === viewport &&
      candidate.locale === "ru-RU" &&
      matchesScreen(screen, candidate.screen),
  );
  if (!entry) return;
  const name = imageName(entry);
  const proof = await frameProof(framesDir, name);
  if (proof === undefined) return;
  const verdict =
    proof?.sourceDigest === undefined
      ? "missing"
      : proof.sourceDigest !== expected
        ? "stale"
        : null;
  if (verdict !== null) {
    problems.push(
      `source digest ${verdict} for row ${row.id} [${viewport}] ` +
        `frame ${name}: ${cureCommand(row, viewport)}`,
    );
  }
}

async function checkSourceDigests(
  registry: readonly RegistryShot[],
  framesDir: string,
  root: string,
  rows: readonly CoverageRow[],
  problems: string[],
): Promise<void> {
  for (const row of rows.filter((item) => item.status === "covered")) {
    if (!row.scenario) continue;
    const extras = extraViewports(row);
    if (extras.length === 0) continue;
    const expected = await sourceDigestForRow(root, row);
    for (const viewport of extras) {
      for (const screen of row.screens) {
        await checkScopedFrame({
          registry,
          framesDir,
          row,
          viewport,
          screen,
          expected,
          problems,
        });
      }
    }
  }
}

/** Checks every registry row, keeping the stamped/legacy split visible. */
export async function checkDelivery(
  registry: readonly RegistryShot[],
  framesDir: string,
  options: DeliveryOptions = {},
): Promise<DeliveryCounts> {
  const problems: string[] = [];
  let stamped = 0;
  let legacy = 0;
  let invalid = 0;
  for (const entry of registry) {
    const state = await checkFrame(entry, framesDir, problems);
    if (state === "stamped") stamped++;
    else if (state === "legacy") legacy++;
    else invalid++;
  }
  if (options.repoRoot) {
    await checkSourceDigests(
      registry,
      framesDir,
      options.repoRoot,
      options.rows ?? inventory,
      problems,
    );
  }
  return { frames: registry.length, stamped, legacy, invalid, problems };
}
