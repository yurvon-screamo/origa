import { spawnSync } from "node:child_process";
import { mkdir, readFile, writeFile } from "node:fs/promises";
import { join } from "node:path";

import { documentationDir, frameImagePath, mergeFrame } from "./frames.ts";
import { pixelDigest, type ShotEntry } from "./manifest.ts";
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

  const verdicts: StoreProof["frames"] = {};
  const changed: string[] = [];
  const unchanged: string[] = [];
  const sources = new Map<string, { entry: ShotEntry; png: Buffer }>();
  for (const entry of options.entries) {
    const key = proofFrameKey(entry);
    const current = await readFile(entry.file);
    const base = baseFrame(options.repoRoot, options.baseRef, key, basePaths);
    const digest = pixelDigest(current);
    const isChanged = base === null || pixelDigest(base) !== digest;
    verdicts[key] = { changed: isChanged, pixelDigest: digest };
    sources.set(key, { entry, png: current });
    if (isChanged) changed.push(key);
    else unchanged.push(key);
  }

  // Merge before any write: a conflicting verdict must not leave the tree
  // with frames of the second run and a proof of the first.
  const previous = await readStoreProof(
    join(options.repoRoot, options.proofPath),
  );
  const incoming: StoreProof = {
    schema: 1,
    scope: options.scope,
    captureCommit: options.captureCommit,
    baseCommit: options.baseCommit,
    capturedAt: previous?.capturedAt ?? new Date().toISOString(),
    frames: verdicts,
  };
  const proof = mergeProof(previous, incoming);

  for (const key of changed) {
    const source = sources.get(key)!;
    const target = frameImagePath(source.entry, docDir);
    await mkdir(join(target, ".."), { recursive: true });
    await writeFile(target, source.png);
    await mergeFrame(docDir, source.entry, options.uploadFor?.(source.entry));
  }
  await writeStoreProof(join(options.repoRoot, options.proofPath), proof);
  return { proof, changed, unchanged };
}
