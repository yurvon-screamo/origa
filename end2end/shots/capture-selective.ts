import { mkdir, readFile, writeFile } from "node:fs/promises";
import { join } from "node:path";

import {
  baseFrame,
  baseFramePaths,
  resolveLegacyBaseDigests,
} from "./capture-base-frames.ts";
import { assertProofInventoryStable } from "./capture-stability-guard.ts";
import { documentationDir, frameImagePath, mergeFrame } from "./frames.ts";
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

export async function applySelectiveCapture(
  options: SelectiveCaptureOptions,
): Promise<SelectiveCaptureResult> {
  const stale = options.entries.filter(
    (entry) => entry.commit !== options.captureCommit,
  );
  if (stale.length > 0) {
    throw new Error(
      `run entries are from another commit (${stale[0]?.commit?.slice(0, 8)}): use a fresh --out directory`,
    );
  }
  const docDir = documentationDir(options.repoRoot);
  const basePaths = baseFramePaths(options.repoRoot, options.baseRef);

  const runCapturedAt = new Date().toISOString();
  const verdicts: StoreProof["frames"] = {};
  const changed: string[] = [];
  const unchanged: string[] = [];
  const noise: string[] = [];
  const restamps: string[] = [];
  const sources = new Map<string, { entry: ShotEntry; png: Buffer }>();
  for (const entry of options.entries) {
    const key = proofFrameKey(entry);
    const current = await readFile(entry.file);
    const base = baseFrame(options.repoRoot, options.baseRef, key, basePaths);
    const baseDigest = base === null ? null : pixelDigest(base);
    let frame: Buffer = current;
    let digest = pixelDigest(current);
    let isChanged = base === null || baseDigest !== digest;
    if (isChanged && base !== null && baseDigest !== null) {
      // Render noise: the screen did not change, the rasterizer did. The
      // frame keeps the bytes of its base, so the gate sees an unchanged
      // frame and no second round is spent on returning it.
      const difference = pixelDifference(current, base);
      const tier1 = difference !== null && isRenderNoise(difference);
      // Tier 2 is scoped to the one measured frame (uwuwu#2913): its
      // kanji stroke diagram rasterizes into two or three states
      // run-to-run. The envelope and the declaration live in
      // png-pixels.ts and docs/store-screenshots/README.md.
      const tier2 =
        !tier1 &&
        difference !== null &&
        entry.screen === "lesson-header-report-disabled" &&
        entry.viewport === "mobile-short" &&
        isRasterJitter(difference);
      if (tier1 || tier2) {
        isChanged = false;
        frame = base;
        digest = baseDigest;
        noise.push(
          tier2
            ? `${key}: ${difference.differing} пикселей в измеренной огибающей дрожания растеризации (не более ${RASTER_JITTER_MAX_DELTA}/255) — сохранены байты базы`
            : `${key}: ${difference.differing} пикселей с отличием не более ${NOISE_MAX_CHANNEL_DELTA}/255 — сохранены байты базы`,
        );
      }
    }
    // A scoped frame whose pixels did not move but whose carrier digest
    // did (a source-only change) is written as a restamp: the same pixels
    // with the stamp of this run. Without it the delivery gate stays red on
    // the stale digest, and no standard capture can ever clear it. A noise
    // verdict is no exception: its base bytes carry the stale stamp, so the
    // restamp writes the bytes of this run instead.
    if (!isChanged && base !== null) {
      const sourceDigest = readProof(current)?.sourceDigest;
      if (
        sourceDigest !== undefined &&
        readProof(base)?.sourceDigest !== sourceDigest
      ) {
        isChanged = true;
        frame = current;
        digest = pixelDigest(current);
        restamps.push(key);
      }
    }
    verdicts[key] = {
      changed: isChanged,
      pixelDigest: digest,
      basePixelDigest: baseDigest ?? sha256Hex(Buffer.alloc(0)),
      captureCommit: options.captureCommit,
      baseCommit: options.baseCommit,
      capturedAt: runCapturedAt,
    };
    sources.set(key, { entry, png: frame });
    if (isChanged) changed.push(key);
    else unchanged.push(key);
  }

  // Merge before any write: a conflicting verdict must not leave the tree
  // with frames of the second run and a proof of the first.
  const previous = await readStoreProof(
    join(options.repoRoot, options.proofPath),
  );
  resolveLegacyBaseDigests(options.repoRoot, previous);
  const incoming: StoreProof = {
    schema: 2,
    scope: options.scope,
    capturedAt: runCapturedAt,
    frames: verdicts,
  };
  const proof = mergeProof(previous, incoming);

  await assertProofInventoryStable(
    options,
    changed.map((key) => sources.get(key)!.entry),
  );

  for (const key of changed) {
    const source = sources.get(key)!;
    const target = frameImagePath(source.entry, docDir);
    await mkdir(join(target, ".."), { recursive: true });
    await writeFile(target, source.png);
    await mergeFrame(docDir, source.entry, options.uploadFor?.(source.entry));
  }
  await writeStoreProof(join(options.repoRoot, options.proofPath), proof);
  return { proof, changed, unchanged, noise, restamps };
}
