import { readFile } from "node:fs/promises";

import { matchesScreen } from "./coverage-checks.ts";
import type { CoverageRow } from "./coverage-types.ts";
import { readProof, repoImageName, type ShotProof } from "./manifest.ts";
import { frameImagePath } from "./frames.ts";
import type { FrameEntry } from "./frames.ts";
import { extraViewports } from "./source-scope.ts";
import { sourceDigestForRow } from "./source-digest.ts";
import { type ViewportTag } from "./viewports.ts";

function cureCommand(row: CoverageRow, viewport: ViewportTag): string {
  return (
    `recapture with npm run shots -- capture --scenario ${row.scenario}` +
    ` --viewports ${viewport} --label <label>`
  );
}

/** Proof of a delivered frame; undefined when the frame or stamp is already red above. */
async function frameProof(
  framesDir: string,
  name: string,
  entry: FrameEntry,
): Promise<ShotProof | null | undefined> {
  let png: Buffer;
  try {
    png = await readFile(frameImagePath(entry, framesDir));
  } catch {
    return undefined;
  }
  try {
    return readProof(png);
  } catch {
    return undefined;
  }
}

interface ScopedEntryInput {
  readonly framesDir: string;
  readonly row: CoverageRow;
  readonly viewport: ViewportTag;
  readonly entry: FrameEntry;
  readonly expected: string;
  readonly problems: string[];
}

async function checkScopedEntry(input: ScopedEntryInput): Promise<void> {
  const { framesDir, row, viewport, entry, expected, problems } = input;
  const name = repoImageName({
    ...entry,
    viewport: entry.viewport as ViewportTag,
  });
  const proof = await frameProof(framesDir, name, entry);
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

/**
 * Forced recapture (uwuwu#2501): every frame scoped by a named tag outside
 * the default pair must carry its row's carrier digest in the proof stamp,
 * equal to the digest recomputed from the current tree. Missing, legacy
 * or stale stamps are red with the row, tag and frame named — fail closed.
 * All documentation frames of the row at the tag are checked, including every
 * screen a prefix pattern claims — not only the first match.
 */
export async function checkSourceDigests(
  frames: readonly FrameEntry[],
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
      const entries = frames.filter(
        (entry) =>
          entry.scenario === row.scenario &&
          entry.viewport === viewport &&
          entry.locale === "ru-RU" &&
          row.screens.some((pattern) => matchesScreen(pattern, entry.screen)),
      );
      for (const entry of entries) {
        await checkScopedEntry({
          framesDir,
          row,
          viewport,
          entry,
          expected,
          problems,
        });
      }
    }
  }
}
