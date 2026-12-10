import { spawnSync } from "node:child_process";
import { mkdir, readFile, writeFile } from "node:fs/promises";
import { join } from "node:path";

import { renderIndex } from "./index.ts";
import { pixelDigest, type ShotEntry } from "./manifest.ts";
import {
  mergeProof,
  proofFrameKey,
  readStoreProof,
  writeStoreProof,
  type ProofScope,
  type StoreProof,
} from "./proof.ts";
import { mergeEntry, readRegistry, registryDir } from "./registry.ts";

/**
 * Applies a capture against a base ref.
 *
 * A frame whose pixels did not change keeps its tracked PNG and registry
 * entry: only the proof grows. This is the producer half of the store gate —
 * the consumer (`prepare --proof`) and the gate read the same verdicts.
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

const IMAGE_DIR = join("docs", "ui-screenshots", "images");
const INDEX_PATH = join("docs", "ui-screenshots", "README.md");

/** Reads a frame from the base ref; only a genuinely absent file is null. */
function baseFrame(repoRoot: string, ref: string, key: string): Buffer | null {
  const relpath = `${IMAGE_DIR}/${key}.png`.split("\\").join("/");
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
  const directory = registryDir(options.repoRoot);
  const images = join(options.repoRoot, IMAGE_DIR);
  await mkdir(images, { recursive: true });

  const verdicts: StoreProof["frames"] = {};
  const changed: string[] = [];
  const unchanged: string[] = [];
  const sources = new Map<string, { entry: ShotEntry; png: Buffer }>();
  for (const entry of options.entries) {
    const key = proofFrameKey(entry);
    const current = await readFile(entry.file);
    const base = baseFrame(options.repoRoot, options.baseRef, key);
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
    const source = sources.get(key);
    if (!source) continue;
    await writeFile(join(images, `${key}.png`), source.png);
    await mergeEntry(
      directory,
      source.entry,
      options.uploadFor?.(source.entry),
    );
  }
  await writeFile(
    join(options.repoRoot, INDEX_PATH),
    renderIndex(await readRegistry(directory)),
    "utf-8",
  );
  await writeStoreProof(join(options.repoRoot, options.proofPath), proof);
  return { proof, changed, unchanged };
}
