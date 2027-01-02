/**
 * The proof-mode inventory guard (uwuwu#2555): the proof anchors at
 * `captureCommit`, so nothing may mutate the inventory after the anchor.
 * Simulation stability, anchor equality and projection sync, each
 * naming its cure, all before any write.
 */
import { spawnSync } from "node:child_process";
import { readFile } from "node:fs/promises";
import { join } from "node:path";

import type { SelectiveCaptureOptions } from "./capture-selective.ts";
import { documentationDir, applyPublishedFact } from "./frames.ts";
import {
  parseInventoryToml,
  serializeInventoryToml,
} from "./inventory-toml.ts";
import type { ShotEntry } from "./manifest.ts";
import { proofFrameKey } from "./proof.ts";
import { renderGenModule } from "../scripts/gen-inventory.ts";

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
export async function assertProofInventoryStable(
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
