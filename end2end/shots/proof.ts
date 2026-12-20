import { mkdir, readFile, writeFile } from "node:fs/promises";
import { dirname } from "node:path";

/**
 * The PR-level proof of which store frames a capture actually changed.
 *
 * The harness writes it next to the store carrier (one file per task); the
 * Python gate reads it and decides which slots must be refreshed. The proof
 * attests facts, not a judgement about image quality — the gate never decodes
 * pixels.
 *
 * Schema 2 (task #2834) is per-frame: every verdict names its own
 * capture/base commits, the base frame's pixel digest and its capture
 * time, so a proof keeps working when master moves between rounds (a
 * restamp moves bytes, not pixels, and kills no verdict). Schema 1 files
 * normalize on read into the same shape; their `basePixelDigest` stays
 * empty until the gate (or the selective capture) resolves it from the
 * base tree.
 */
export interface FrameVerdict {
  changed: boolean;
  pixelDigest: string;
  basePixelDigest: string;
  captureCommit: string;
  baseCommit: string;
  capturedAt: string;
}

export type ProofScope = "full" | "partial";

export interface StoreProof {
  schema: 2;
  scope: ProofScope;
  capturedAt: string;
  frames: Record<string, FrameVerdict>;
}

interface LegacyStoreProof {
  schema: 1;
  scope: ProofScope;
  captureCommit: string;
  baseCommit: string;
  capturedAt: string;
  frames: Record<string, { changed: boolean; pixelDigest: string }>;
}

const COMMIT = /^[0-9a-f]{40}$/;
const DIGEST = /^[0-9a-f]{64}$/;

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

interface FrameBasics {
  changed: boolean;
  pixelDigest: string;
}

function frameBasics(verdict: Record<string, unknown>): FrameBasics | null {
  if (typeof verdict.changed !== "boolean") return null;
  if (typeof verdict.pixelDigest !== "string") return null;
  if (!DIGEST.test(verdict.pixelDigest)) return null;
  return { changed: verdict.changed, pixelDigest: verdict.pixelDigest };
}

interface AnchorFacts {
  basePixelDigest: string;
  captureCommit: string;
  baseCommit: string;
  capturedAt: string;
}

function hasAnchorFacts(
  verdict: Record<string, unknown>,
): verdict is Record<string, unknown> & AnchorFacts {
  if (typeof verdict.basePixelDigest !== "string") return false;
  if (!DIGEST.test(verdict.basePixelDigest)) return false;
  if (typeof verdict.captureCommit !== "string") return false;
  if (!COMMIT.test(verdict.captureCommit)) return false;
  if (typeof verdict.baseCommit !== "string") return false;
  if (!COMMIT.test(verdict.baseCommit)) return false;
  return typeof verdict.capturedAt === "string" && verdict.capturedAt !== "";
}

function normalizeFrame(
  key: string,
  verdict: unknown,
  legacy: {
    captureCommit: string;
    baseCommit: string;
    capturedAt: string;
  } | null,
  path: string,
): FrameVerdict {
  if (!key.includes("--") || !isRecord(verdict)) {
    throw new Error(`invalid proof frame ${key}: ${path}`);
  }
  const basics = frameBasics(verdict);
  if (basics === null) {
    throw new Error(`invalid proof frame ${key}: ${path}`);
  }
  if (legacy !== null) {
    return {
      ...basics,
      basePixelDigest: "",
      captureCommit: legacy.captureCommit,
      baseCommit: legacy.baseCommit,
      capturedAt: legacy.capturedAt,
    };
  }
  if (!hasAnchorFacts(verdict)) {
    throw new Error(`invalid proof frame ${key}: ${path}`);
  }
  return {
    ...basics,
    basePixelDigest: verdict.basePixelDigest,
    captureCommit: verdict.captureCommit,
    baseCommit: verdict.baseCommit,
    capturedAt: verdict.capturedAt,
  };
}

function normalizeFrames(
  entries: [string, unknown][],
  legacy: {
    captureCommit: string;
    baseCommit: string;
    capturedAt: string;
  } | null,
  path: string,
): Record<string, FrameVerdict> {
  const frames: Record<string, FrameVerdict> = {};
  for (const [key, verdict] of entries) {
    frames[key] = normalizeFrame(key, verdict, legacy, path);
  }
  return frames;
}

function parseSchema2(
  value: Record<string, unknown>,
  path: string,
): StoreProof {
  if (!isRecord(value.frames)) {
    throw new Error(`invalid proof: ${path}`);
  }
  if (typeof value.capturedAt !== "string" || value.capturedAt === "") {
    throw new Error(`invalid proof: ${path}`);
  }
  return {
    schema: 2,
    scope: value.scope as ProofScope,
    capturedAt: value.capturedAt,
    frames: normalizeFrames(Object.entries(value.frames), null, path),
  };
}

function legacyTopOk(value: Record<string, unknown>): boolean {
  if (typeof value.captureCommit !== "string") return false;
  if (!COMMIT.test(value.captureCommit)) return false;
  if (typeof value.baseCommit !== "string") return false;
  if (!COMMIT.test(value.baseCommit)) return false;
  if (typeof value.capturedAt !== "string") return false;
  if (value.capturedAt === "") return false;
  return isRecord(value.frames);
}

function parseSchema1(
  value: Record<string, unknown>,
  path: string,
): StoreProof {
  if (!legacyTopOk(value)) {
    throw new Error(`invalid proof: ${path}`);
  }
  const legacy = value as unknown as LegacyStoreProof;
  return {
    schema: 2,
    scope: legacy.scope,
    capturedAt: legacy.capturedAt,
    frames: normalizeFrames(
      Object.entries(legacy.frames),
      {
        captureCommit: legacy.captureCommit,
        baseCommit: legacy.baseCommit,
        capturedAt: legacy.capturedAt,
      },
      path,
    ),
  };
}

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
  if (!isRecord(value)) {
    throw new Error(`invalid proof: ${path}`);
  }
  if (value.scope !== "full" && value.scope !== "partial") {
    throw new Error(`invalid proof: ${path}`);
  }
  if (value.schema === 2) return parseSchema2(value, path);
  if (value.schema === 1) return parseSchema1(value, path);
  throw new Error(`invalid proof: ${path}`);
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

function sameVerdict(a: FrameVerdict, b: FrameVerdict): boolean {
  return a.changed === b.changed && a.pixelDigest === b.pixelDigest;
}

/**
 * Combines the verdicts of several capture runs of one PR.
 *
 * A later round supersedes the older verdict for its frame: master may
 * have moved (new base), or a review fix may have landed between rounds
 * (new capture commit on the same base — the restamped frame and the
 * verdict must move together, or the gate reads them as strangers).
 * Only verdicts from the very same round (same base and capture commit)
 * can conflict — divergent pixels inside one round are a loud error,
 * never a coin toss.
 */
export function mergeProof(
  previous: StoreProof | null,
  incoming: StoreProof,
): StoreProof {
  if (previous === null) return incoming;
  if (previous.scope !== incoming.scope) {
    throw new Error(
      "proof runs disagree on scope — recapture all screens in one checkout",
    );
  }
  const frames = { ...previous.frames };
  for (const [key, verdict] of Object.entries(incoming.frames)) {
    const old = frames[key];
    if (old !== undefined) {
      const sameRound =
        old.baseCommit === verdict.baseCommit &&
        old.captureCommit === verdict.captureCommit;
      if (sameRound && !sameVerdict(old, verdict)) {
        throw new Error(`conflicting proof verdict for ${key} — recapture`);
      }
      // A later round (new base and/or new capture commit) supersedes:
      // the frame was restamped by this round, so its anchor moves too.
      frames[key] = verdict;
      continue;
    }
    frames[key] = verdict;
  }
  const capturedAt =
    Object.values(frames)
      .map((verdict) => verdict.capturedAt)
      .sort()
      .at(-1) ?? incoming.capturedAt;
  return { schema: 2, scope: previous.scope, capturedAt, frames };
}

/**
 * Why an existing proof cannot be continued, or null when it can.
 *
 * Per-frame verdicts (schema 2) tolerate new capture/base commits — each
 * frame replaces its own anchor in `mergeProof`. Only a scope change
 * refuses continuation.
 */
export function staleProofReason(
  previous: StoreProof | null,
  _captureCommit: string,
  _baseCommit: string,
  scope: ProofScope,
): string | null {
  if (previous === null) return null;
  if (previous.scope !== scope) {
    return "is from another scope";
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
