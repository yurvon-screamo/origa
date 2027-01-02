/**
 * Static-exam frame selection: the documentation frames (or canary
 * fixtures) turned into StaticFrame rows, sharding over them, and the
 * sha256 pin check that binds a verdict to the committed bytes.
 */

import { readFile } from "node:fs/promises";
import { basename } from "node:path";

import { frameImagePath, type FrameEntry } from "../frames.ts";
import { sha256Hex } from "../manifest.ts";
import { examPreamble } from "./examine.ts";

/** One frame to examine statically (frame entry or canary fixture). */
export interface StaticFrame {
  readonly scenario: string;
  readonly screen: string;
  readonly viewport: string;
  readonly locale: string;
  readonly route: string;
  /** Absolute path of the PNG on disk. */
  readonly file: string;
  /** Expected sha256 of the PNG bytes (the pin). */
  readonly sha256: string;
  readonly width: number;
  readonly height: number;
  readonly fullPage: boolean;
}

/** PNG path of a frame entry inside the documentation contour. */
export function registryImagePath(
  entry: Pick<FrameEntry, "scenario" | "screen" | "viewport" | "locale">,
  docDir: string,
): string {
  return frameImagePath(entry, docDir);
}

/** Converts a registry entry to a static frame. */
export function registryFrame(entry: FrameEntry, docDir: string): StaticFrame {
  return {
    scenario: entry.scenario,
    screen: entry.screen,
    viewport: entry.viewport,
    locale: entry.locale,
    route: entry.route,
    file: registryImagePath(entry, docDir),
    sha256: entry.sha256,
    width: entry.width,
    height: entry.height,
    fullPage: entry.fullPage,
  };
}

export interface ShardSpec {
  readonly index: number;
  readonly total: number;
}

/**
 * Selects frames for one run.
 *
 * `files` (PNG paths or basenames, as a CI diff produces) filters
 * first; the shard filter then applies on top (a sharded PR job
 * combines both). Sharding groups by scenario and balances by frame
 * count — scenarios sorted by descending count (name tie-break) are
 * dealt greedily to the least-loaded shard — so shard sizes stay
 * close even when scenario counts vary widely. Stable across runs.
 */

export function selectFrames(
  frames: readonly StaticFrame[],
  options: {
    readonly files?: readonly string[];
    readonly shard?: ShardSpec;
  } = {},
): StaticFrame[] {
  let selected = [...frames];
  if (options.files && options.files.length > 0) {
    const wanted = new Set(options.files.map((file) => basename(file)));
    selected = selected.filter((frame) => wanted.has(basename(frame.file)));
  }
  if (options.shard && options.shard.total > 1) {
    const { index, total } = options.shard;
    const counts = new Map<string, number>();
    for (const frame of selected) {
      counts.set(frame.scenario, (counts.get(frame.scenario) ?? 0) + 1);
    }
    const loads = new Array<number>(total).fill(0);
    const assignment = new Map<string, number>();
    const ordered = [...counts.entries()].sort(
      (left, right) => right[1] - left[1] || left[0].localeCompare(right[0]),
    );
    for (const [scenario, count] of ordered) {
      let best = 0;
      for (let shard = 1; shard < total; shard++) {
        if (loads[shard] < loads[best]) best = shard;
      }
      assignment.set(scenario, best);
      loads[best] += count;
    }
    selected = selected.filter(
      (frame) => assignment.get(frame.scenario) === index,
    );
  }
  return selected.sort(
    (left, right) =>
      left.scenario.localeCompare(right.scenario) ||
      left.screen.localeCompare(right.screen) ||
      left.viewport.localeCompare(right.viewport),
  );
}

/** Throws when the PNG bytes do not match the pinned sha256. */
export function assertPngPin(frame: StaticFrame, data: Buffer): void {
  const actual = sha256Hex(data);
  if (actual !== frame.sha256) {
    throw new Error(
      `sha256 mismatch for ${frame.scenario}/${frame.screen} [${frame.viewport}]: ` +
        `registry pins ${frame.sha256}, file ${frame.file} hashes to ${actual}`,
    );
  }
}

/** Verifies the pin of every frame up front — a mismatch aborts before any model call. */
export async function verifyFramePins(
  frames: readonly StaticFrame[],
): Promise<void> {
  for (const frame of frames) {
    assertPngPin(frame, await readFile(frame.file));
  }
}

/** The model state of a static frame: registry facts, no DOM. */
export function staticState(frame: StaticFrame): string {
  return (
    examPreamble(frame.locale) +
    `Route: ${frame.route}\nLocale: ${frame.locale}\nViewport: ${frame.viewport}\n`
  );
}
