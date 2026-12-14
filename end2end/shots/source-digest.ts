/**
 * Forced recapture of canonical frames carrying a named viewport tag
 * outside the desktop+mobile pair (uwuwu#2501).
 *
 * A frame in scope carries the digest of its row carriers in the
 * `origa-proof` stamp. The delivery gate recomputes the digest from the
 * current tree and goes red naming the row until the frame is recaptured
 * with the shots tool. The stamp lives inside the PNG, so it survives the
 * frame rename of the documentation migration (uwuwu#1844); the store
 * gate cuts the proof chunk out of its pixel digest, so this field does
 * not move that contour.
 *
 * The guarantee is executor attestation in the ADR-100 sense: the gate
 * catches a forgotten recapture, it does not prove a live capture against
 * a formally stamped digest.
 */

import { createHash } from "node:crypto";
import { readFile } from "node:fs/promises";
import { join } from "node:path";

import type { CoverageRow } from "./coverage-types.ts";
import { sha256Hex } from "./manifest.ts";
import { rowCarriers } from "./source-carriers.ts";
import { scopedRowForFrame } from "./source-scope.ts";

/** Deterministic sha256 over sorted «path, file sha256» pairs. */
export async function digestFiles(
  root: string,
  relPaths: readonly string[],
): Promise<string> {
  const hash = createHash("sha256");
  for (const rel of [...relPaths].sort()) {
    const bytes = await readFile(join(root, rel)).catch(() => null);
    if (bytes === null) continue;
    hash.update(`${rel}\0${sha256Hex(bytes)}\n`);
  }
  return hash.digest("hex");
}

/** The carrier digest one row stamps into its scoped frames. */
export async function sourceDigestForRow(
  root: string,
  row: CoverageRow,
): Promise<string> {
  return digestFiles(root, await rowCarriers(root, row));
}

/**
 * Digest provider for a capture run: frames outside the scope get null,
 * scoped frames get their row digest (computed once per row).
 */
export function scopedDigestProvider(
  root: string,
  rows: readonly CoverageRow[],
  scenario: string,
  viewport: string,
): (screen: string) => Promise<string | null> {
  const cache = new Map<string, Promise<string>>();
  return async (screen: string) => {
    const row = scopedRowForFrame(rows, scenario, screen, viewport);
    if (row === null) return null;
    let pending = cache.get(row.id);
    if (pending === undefined) {
      pending = sourceDigestForRow(root, row);
      cache.set(row.id, pending);
    }
    return pending;
  };
}
