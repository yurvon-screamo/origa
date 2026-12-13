import { mkdir, readFile, writeFile } from "node:fs/promises";
import { dirname } from "node:path";

/**
 * The PR-level proof of which store frames a capture actually changed.
 *
 * The harness writes it next to the store carrier (one file per task); the
 * Python gate reads it and decides which slots must be refreshed. The proof
 * attests facts, not a judgement about image quality — the gate never decodes
 * pixels.
 */
export interface FrameVerdict {
  changed: boolean;
  pixelDigest: string;
}

export type ProofScope = "full" | "partial";

export interface StoreProof {
  schema: 1;
  scope: ProofScope;
  captureCommit: string;
  baseCommit: string;
  capturedAt: string;
  frames: Record<string, FrameVerdict>;
}

const COMMIT = /^[0-9a-f]{40}$/;
const DIGEST = /^[0-9a-f]{64}$/;

/** Reads a proof file; a damaged proof is an error, never an empty verdict. */
export async function readStoreProof(path: string): Promise<StoreProof | null> {
  let text: string;
  try {
    text = await readFile(path, "utf-8");
  } catch (error) {
    if ((error as NodeJS.ErrnoException).code === "ENOENT") return null;
    throw error;
  }
  const value: unknown = JSON.parse(text);
  if (typeof value !== "object" || value === null) {
    throw new Error(`invalid proof: ${path}`);
  }
  const proof = value as Partial<StoreProof>;
  if (
    proof.schema !== 1 ||
    (proof.scope !== "full" && proof.scope !== "partial") ||
    typeof proof.captureCommit !== "string" ||
    !COMMIT.test(proof.captureCommit) ||
    typeof proof.baseCommit !== "string" ||
    !COMMIT.test(proof.baseCommit) ||
    typeof proof.capturedAt !== "string" ||
    proof.capturedAt === "" ||
    typeof proof.frames !== "object" ||
    proof.frames === null ||
    Array.isArray(proof.frames)
  ) {
    throw new Error(`invalid proof: ${path}`);
  }
  for (const [key, verdict] of Object.entries(proof.frames)) {
    if (
      !key.includes("--") ||
      typeof verdict !== "object" ||
      verdict === null ||
      typeof verdict.changed !== "boolean" ||
      typeof verdict.pixelDigest !== "string" ||
      !DIGEST.test(verdict.pixelDigest)
    ) {
      throw new Error(`invalid proof frame ${key}: ${path}`);
    }
  }
  return proof as StoreProof;
}

/** Writes a proof with a stable key order and a trailing newline. */
export async function writeStoreProof(
  path: string,
  proof: StoreProof,
): Promise<void> {
  await mkdir(dirname(path), { recursive: true });
  const frames: Record<string, FrameVerdict> = {};
  for (const key of Object.keys(proof.frames).sort()) {
    frames[key] = proof.frames[key]!;
  }
  const ordered: StoreProof = { ...proof, frames };
  await writeFile(path, `${JSON.stringify(ordered, null, 2)}\n`, "utf-8");
}

/**
 * Combines the verdicts of several capture runs of one PR.
 *
 * All runs happen in one checkout, so the two commits and the scope must
 * agree; a frame captured twice with different pixels is a loud conflict,
 * not a coin toss.
 */
export function mergeProof(
  previous: StoreProof | null,
  incoming: StoreProof,
): StoreProof {
  if (previous === null) return incoming;
  if (
    previous.captureCommit !== incoming.captureCommit ||
    previous.baseCommit !== incoming.baseCommit ||
    previous.scope !== incoming.scope
  ) {
    throw new Error(
      "proof runs disagree on captureCommit, baseCommit or scope — recapture all screens in one checkout",
    );
  }
  const frames = { ...previous.frames };
  for (const [key, verdict] of Object.entries(incoming.frames)) {
    const old = frames[key];
    if (old !== undefined) {
      if (
        old.changed !== verdict.changed ||
        old.pixelDigest !== verdict.pixelDigest
      ) {
        throw new Error(`conflicting proof verdict for ${key} — recapture`);
      }
      continue;
    }
    frames[key] = verdict;
  }
  return { ...previous, frames };
}

/**
 * Why an existing proof cannot be continued, or null when it can.
 *
 * A proof binds one capture commit, one base commit and one scope; a later
 * run continues it only when all three still match.
 */
export function staleProofReason(
  previous: StoreProof | null,
  captureCommit: string,
  baseCommit: string,
  scope: ProofScope,
): string | null {
  if (previous === null) return null;
  if (
    previous.captureCommit !== captureCommit ||
    previous.baseCommit !== baseCommit ||
    previous.scope !== scope
  ) {
    return "is from another capture, base or scope";
  }
  return null;
}

/** Key of a frame inside the proof, shared with the shots registry. */
export function proofFrameKey(entry: {
  scenario: string;
  screen: string;
  viewport: string;
  locale: string;
}): string {
  return `${entry.scenario}--${entry.screen}--${entry.viewport}--${entry.locale}`;
}
