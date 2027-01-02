/**
 * Base-ref frames for the selective capture: list and read the tracked
 * frames at a base ref (the documentation contour, plus the legacy
 * pre-#1844 image location), and fill legacy verdicts' base digests.
 */
import { spawnSync } from "node:child_process";

import { pixelDigest, sha256Hex } from "./manifest.ts";
import type { StoreProof } from "./proof.ts";

const FEATURES_RELPATH = "end2end/documentation/features";
/** Legacy base location (pre-#1844): masters before the documentation
 * contour keep the tracked frames here; the selective capture reads them
 * as the comparison base so a pure-move PR proves pixels unchanged. */
const LEGACY_IMAGES_RELPATH = "docs/ui-screenshots/images";

/** Lists the frame paths tracked at a base ref, keyed by frame key. */
export function baseFramePaths(
  repoRoot: string,
  ref: string,
): Map<string, string> {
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
export function baseFrame(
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

/**
 * Fills `basePixelDigest` of verdicts normalized from a schema 1 proof:
 * the reader cannot see the base tree, this capture can. A frame absent
 * at its base digests as empty bytes, matching the Python gate.
 */
export function resolveLegacyBaseDigests(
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
