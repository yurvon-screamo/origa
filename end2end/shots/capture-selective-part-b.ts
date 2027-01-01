// Part of `capture-selective.ts`, extracted without behavior change (uwuwu#3493).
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
import type { SelectiveCaptureOptions } from "./capture-selective";

export function assertSimulationStable(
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

export function assertAnchorEquality(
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

export async function assertProjectionSync(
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
