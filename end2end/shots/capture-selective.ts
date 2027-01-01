import { spawnSync } from "node:child_process";
import { mkdir, readFile, writeFile } from "node:fs/promises";
import { join } from "node:path";

import {
  applyPublishedFact,
  documentationDir,
  frameImagePath,
  mergeFrame,
} from "./frames.ts";
import {
  parseInventoryToml,
  serializeInventoryToml,
} from "./inventory-toml.ts";
import {
  pixelDigest,
  readProof,
  sha256Hex,
  type ShotEntry,
} from "./manifest.ts";
import {
  NOISE_MAX_CHANNEL_DELTA,
  RASTER_JITTER_MAX_DELTA,
  isRasterJitter,
  isRenderNoise,
  pixelDifference,
} from "./png-pixels.ts";
import {
  mergeProof,
  proofFrameKey,
  readStoreProof,
  writeStoreProof,
  type ProofScope,
  type StoreProof,
} from "./proof.ts";
import { renderGenModule } from "../scripts/gen-inventory.ts";
import {
  FEATURES_RELPATH,
  LEGACY_IMAGES_RELPATH,
  baseFramePaths,
  baseFrame,
  INVENTORY_RELPATH,
  GEN_RELPATH,
  gitBlobText,
} from "./capture-selective-part-a.ts";
import {
  assertSimulationStable,
  assertAnchorEquality,
  assertProjectionSync,
  resolveLegacyBaseDigests,
} from "./capture-selective-part-b.ts";
import {
  assertProofInventoryStable,
  applySelectiveCapture,
} from "./capture-selective-part-c.ts";
export { applySelectiveCapture };

/**
 * Applies a capture against a base ref.
 *
 * A frame whose pixels did not change keeps its tracked PNG in the
 * documentation contour: only the proof grows. This is the producer half of
 * the store gate — the consumer (`prepare --proof`) and the gate read the
 * same verdicts.
 */
export interface SelectiveCaptureOptions {
  repoRoot: string;
  baseRef: string;
  baseCommit: string;
  captureCommit: string;
  proofPath: string;
  scope: ProofScope;
  entries: ShotEntry[];
  uploadFor?: (
    entry: ShotEntry,
  ) => { url: string; sha256: string; uploadedAt: string } | undefined;
}

export interface SelectiveCaptureResult {
  proof: StoreProof;
  changed: string[];
  unchanged: string[];
  /**
   * Frames whose bytes differ from the base only by render noise: they
   * count as unchanged and keep the bytes of the base. One line per frame.
   */
  noise: string[];
  /**
   * Frames from `changed` whose pixels equal the base and only the stamped
   * carrier digest moved (a source-only change of a scoped frame).
   */
  restamps: string[];
}

/** Legacy base location (pre-#1844): masters before the documentation
 * contour keep the tracked frames here; the selective capture reads them
 * as the comparison base so a pure-move PR proves pixels unchanged. */

/** Lists the frame paths tracked at a base ref, keyed by frame key. */

/** Reads a frame from the base ref; only a genuinely absent file is null. */

/** Reads a text blob at a ref; null only when the path is absent there. */

/**
 * Check 1 of the proof guard: simulating the published fact of every
 * changed frame must keep the serialization byte-identical (the mergeFrame
 * write condition), so the round cannot rewrite the inventory mid-run.
 */

/**
 * Check 2 of the proof guard: the working inventory must equal its blob at
 * the anchor, so an uncommitted prologue cannot slip past the simulation
 * and land after the anchor as a committed change.
 */

/**
 * Check 3 of the proof guard: the projection must already match the render
 * of the current inventory, or the unconditional regenerateInventory after
 * the round would rewrite it after the anchor; and the working projection
 * must equal its blob at the anchor, or committing the repaired projection
 * after the proof would land it in the anchor diff the same way (the
 * round-1 review hole: a desynced anchor projection repaired in the working
 * tree only).
 */

/**
 * Fail-fast guard of the proof mode (uwuwu#2555): the proof anchors at
 * `captureCommit`, so nothing may mutate the inventory after the anchor —
 * a post-anchor inventory commit is a capture input of every slot and
 * repaints all unchanged slots. Three checks, each naming its cure, all
 * before any write. A missing inventory (unit fixtures) skips the guard,
 * mirroring mergeFrame's tolerance.
 */

/**
 * Fills `basePixelDigest` of verdicts normalized from a schema 1 proof:
 * the reader cannot see the base tree, this capture can. A frame absent
 * at its base digests as empty bytes, matching the Python gate.
 */
