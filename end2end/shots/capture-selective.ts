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

const FEATURES_RELPATH = "end2end/documentation/features";
/** Legacy base location (pre-#1844): masters before the documentation
 * contour keep the tracked frames here; the selective capture reads them
 * as the comparison base so a pure-move PR proves pixels unchanged. */
const LEGACY_IMAGES_RELPATH = "docs/ui-screenshots/images";

/** Lists the frame paths tracked at a base ref, keyed by frame key. */
function baseFramePaths(repoRoot: string, ref: string): Map<string, string> {
  const paths = new Map<string, string>();
  for (const dir of [FEATURES_RELPATH, LEGACY_IMAGES_RELPATH]) {
    const result = spawnSync(
      "git",
      ["-C", repoRoot, "ls-tree", "-r", "--name-only", ref, "--", dir],
      { maxBuffer: 64 * 1024 * 1024, encoding: "utf-8" },
    );
    if (result.status !== 0) {
      // A base predating the directory simply has no frames there.
      if (String(result.stderr ?? "").includes("Not a valid object name"))
        continue;
      throw new Error(
        `git ls-tree ${ref} failed: ${String(result.stderr ?? "").trim()}`,
      );
    }
    for (const line of result.stdout.split("\n")) {
      if (!line.endsWith(".png")) continue;
      const base = line.split("/").pop() as string;
      const key = base.replace(/\.png$/, "");
      if (!paths.has(key)) paths.set(key, line);
    }
  }
  return paths;
}

/** Reads a frame from the base ref; only a genuinely absent file is null. */
function baseFrame(
  repoRoot: string,
  ref: string,
  key: string,
  paths: Map<string, string>,
): Buffer | null {
  const relpath = paths.get(key);
  if (relpath === undefined) return null;
  const result = spawnSync(
    "git",
    ["-C", repoRoot, "show", `${ref}:${relpath}`],
    {
      maxBuffer: 64 * 1024 * 1024,
    },
  );
  if (result.status === 0) return result.stdout;
  const stderr = String(result.stderr ?? "");
  if (
    /exists on disk, but not in|does not exist|not a valid object name/.test(
      stderr,
    )
  ) {
    return null;
  }
  throw new Error(`git show ${ref}:${relpath} failed: ${stderr.trim()}`);
}

const INVENTORY_RELPATH = "end2end/documentation/inventory.toml";
const GEN_RELPATH = "end2end/shots/inventory.generated.ts";

/** Reads a text blob at a ref; null only when the path is absent there. */
function gitBlobText(
  repoRoot: string,
  ref: string,
  relpath: string,
): string | null {
  const verify = spawnSync(
    "git",
    ["-C", repoRoot, "rev-parse", "--verify", `${ref}^{commit}`],
    { encoding: "utf-8" },
  );
  if (verify.status !== 0) {
    throw new Error(
      `proof capture: anchor commit ${ref} is not present in this checkout ` +
        `(git rev-parse --verify ${ref}^{commit} failed) — capture at a committed HEAD`,
    );
  }
  const result = spawnSync(
    "git",
    ["-C", repoRoot, "show", `${ref}:${relpath}`],
    { maxBuffer: 64 * 1024 * 1024, encoding: "utf-8" },
  );
  if (result.status === 0) return result.stdout;
  const stderr = String(result.stderr ?? "");
  if (
    /exists on disk, but not in|does not exist|not a valid object name/.test(
      stderr,
    )
  ) {
    return null;
  }
  throw new Error(`git show ${ref}:${relpath} failed: ${stderr.trim()}`);
}

/**
 * Check 1 of the proof guard: simulating the published fact of every
 * changed frame must keep the serialization byte-identical (the mergeFrame
 * write condition), so the round cannot rewrite the inventory mid-run.
 */
function assertSimulationStable(
  options: SelectiveCaptureOptions,
  tomlText: string,
  changedEntries: readonly ShotEntry[],
): void {
  let simulated = tomlText;
  const staleLinks: string[] = [];
  const uploads: string[] = [];
  for (const entry of changedEntries) {
    const upload = options.uploadFor?.(entry);
    const serialized = serializeInventoryToml(
      applyPublishedFact(parseInventoryToml(simulated), entry, upload),
    );
    if (serialized !== simulated) {
      (upload ? uploads : staleLinks).push(proofFrameKey(entry));
      simulated = serialized;
    }
  }
  const cures: string[] = [];
  if (staleLinks.length > 0) {
    cures.push(
      `frames with a stale published link: ${staleLinks.join(", ")} — ` +
        `cure: npm run shots -- drop-published --frame ${staleLinks.join(",")}, ` +
        `commit ${INVENTORY_RELPATH} with the regenerated projection, ` +
        `then repeat the proof round`,
    );
  }
  if (uploads.length > 0) {
    cures.push(
      `frames recorded with an upload: ${uploads.join(", ")} — ` +
        `cure: repeat the proof round without --upload ` +
        `(publishing stays a plain capture)`,
    );
  }
  if (cures.length > 0) {
    throw new Error(
      `proof capture refused before any write: inventory.toml would change ` +
        `after the proof anchor (${cures.join("; ")})`,
    );
  }
}

/**
 * Check 2 of the proof guard: the working inventory must equal its blob at
 * the anchor, so an uncommitted prologue cannot slip past the simulation
 * and land after the anchor as a committed change.
 */
function assertAnchorEquality(
  options: SelectiveCaptureOptions,
  tomlText: string,
): void {
  const anchorText = gitBlobText(
    options.repoRoot,
    options.captureCommit,
    INVENTORY_RELPATH,
  );
  if (anchorText !== tomlText) {
    throw new Error(
      `proof capture refused before any write: working ${INVENTORY_RELPATH} ` +
        `differs from its blob at captureCommit ${options.captureCommit.slice(0, 8)} — ` +
        `cure: commit the prologue (inventory and regenerated projection) ` +
        `before the anchor, then repeat the proof round; unrelated uncommitted ` +
        `inventory edits must be committed or reverted so the captured tree ` +
        `equals the anchor tree`,
    );
  }
}

/**
 * Check 3 of the proof guard: the projection must already match the render
 * of the current inventory, or the unconditional regenerateInventory after
 * the round would rewrite it after the anchor; and the working projection
 * must equal its blob at the anchor, or committing the repaired projection
 * after the proof would land it in the anchor diff the same way (the
 * round-1 review hole: a desynced anchor projection repaired in the working
 * tree only).
 */
async function assertProjectionSync(
  options: SelectiveCaptureOptions,
  tomlText: string,
): Promise<void> {
  const expected = renderGenModule(parseInventoryToml(tomlText));
  let currentGen: string;
  try {
    currentGen = await readFile(join(options.repoRoot, GEN_RELPATH), "utf-8");
  } catch (error) {
    if ((error as NodeJS.ErrnoException).code !== "ENOENT") throw error;
    currentGen = "";
  }
  if (currentGen !== expected) {
    throw new Error(
      `proof capture refused before any write: ${GEN_RELPATH} is out of sync ` +
        `with ${INVENTORY_RELPATH} — cure: npm run shots -- gen-inventory, ` +
        `commit ${GEN_RELPATH} before the anchor, then repeat the proof round`,
    );
  }
  const anchorGen = gitBlobText(
    options.repoRoot,
    options.captureCommit,
    GEN_RELPATH,
  );
  if (anchorGen !== currentGen) {
    throw new Error(
      `proof capture refused before any write: working ${GEN_RELPATH} ` +
        `differs from its blob at captureCommit ${options.captureCommit.slice(0, 8)} — ` +
        `cure: commit ${GEN_RELPATH} before the anchor, then repeat the proof round`,
    );
  }
}

/**
 * Fail-fast guard of the proof mode (uwuwu#2555): the proof anchors at
 * `captureCommit`, so nothing may mutate the inventory after the anchor —
 * a post-anchor inventory commit is a capture input of every slot and
 * repaints all unchanged slots. Three checks, each naming its cure, all
 * before any write. A missing inventory (unit fixtures) skips the guard,
 * mirroring mergeFrame's tolerance.
 */
async function assertProofInventoryStable(
  options: SelectiveCaptureOptions,
  changedEntries: readonly ShotEntry[],
): Promise<void> {
  const docDir = documentationDir(options.repoRoot);
  let tomlText: string;
  try {
    tomlText = await readFile(join(docDir, "inventory.toml"), "utf-8");
  } catch (error) {
    if ((error as NodeJS.ErrnoException).code === "ENOENT") return;
    throw error;
  }
  assertSimulationStable(options, tomlText, changedEntries);
  assertAnchorEquality(options, tomlText);
  await assertProjectionSync(options, tomlText);
}

/**
 * Fills `basePixelDigest` of verdicts normalized from a schema 1 proof:
 * the reader cannot see the base tree, this capture can. A frame absent
 * at its base digests as empty bytes, matching the Python gate.
 */
function resolveLegacyBaseDigests(
  repoRoot: string,
  proof: StoreProof | null,
): void {
  if (proof === null) return;
  const byRef = new Map<string, Map<string, string>>();
  for (const [key, verdict] of Object.entries(proof.frames)) {
    if (verdict.basePixelDigest !== "") continue;
    let paths = byRef.get(verdict.baseCommit);
    if (paths === undefined) {
      paths = baseFramePaths(repoRoot, verdict.baseCommit);
      byRef.set(verdict.baseCommit, paths);
    }
    const base = baseFrame(repoRoot, verdict.baseCommit, key, paths);
    verdict.basePixelDigest =
      base === null ? sha256Hex(Buffer.alloc(0)) : pixelDigest(base);
  }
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
