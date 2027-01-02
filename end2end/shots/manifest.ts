import { createHash } from "node:crypto";
import { crc32 } from "node:zlib";

import type { BakedEndpoints } from "./bundle-endpoints.ts";
import type { ViewportTag } from "./viewports.ts";

/**
 * One captured screen.
 *
 * The entry is the contract between the capture process and the registry:
 * it carries the image facts (size, hash) AND the provenance (which
 * scenario, which build, which content source) — a screenshot without
 * provenance cannot be reproduced.
 */
export interface ShotEntry {
  scenario: string;
  title: string;
  screen: string;
  route: string;
  viewport: ViewportTag;
  locale: string;
  width: number;
  height: number;
  fullPage: boolean;
  bytes: number;
  sha256: string;
  file: string;
  capturedAt: string;
  commit: string;
  baseURL: string;
  /** CDN URL read from the served bundle, not the URL the harness expected. */
  cdnBaseUrl: string;
}

export interface ShotManifest {
  version: 1;
  label: string;
  entries: ShotEntry[];
  /** Endpoints read from the served bundle before the first pixel. */
  baked?: BakedEndpoints;
}

/**
 * Why an existing run manifest does not belong to the capture about to
 * start, or `null` when it does (uwuwu#2728).
 *
 * A manifest is foreign when its label differs from the requested
 * `--label` or any entry was captured at a commit other than the
 * checkout HEAD. The same label at the same HEAD is a legitimate
 * sequential re-run and passes.
 */
export function foreignManifestReason(
  manifest: ShotManifest,
  label: string,
  headCommit: string,
): string | null {
  if (manifest.label !== label) {
    return `метка манифеста "${manifest.label}" не равна текущей "${label}"`;
  }
  if (!Array.isArray(manifest.entries)) {
    return "манифест без массива entries — обрезанный или чужой формат";
  }
  for (const entry of manifest.entries) {
    if (entry.commit !== headCommit) {
      return `коммит записей ${entry.commit} не равен HEAD чекаута ${headCommit}`;
    }
  }
  return null;
}

/**
 * Harness-attested facts bound to the pixels, not to the JSON manifest.
 * Both fields have an independent counterpart at verification time.
 *
 * `sourceDigest` (uwuwu#2501) is present only on frames scoped by a named
 * viewport outside the default pair: the carrier digest of the frame's
 * inventory row at capture time. It lives in the stamp so it survives the
 * PNG rename of the documentation migration; the store gate cuts the
 * proof chunk out of its pixel digest, so the field moves nothing there.
 */
export interface ShotProof {
  schema: 1;
  commit: string;
  screen: string;
  sourceDigest?: string;
}

const PROOF_KEYWORD = "origa-proof";

/** Writes the proof chunk immediately before IEND, before hashing the PNG. */
export function stampProof(png: Buffer, proof: ShotProof): Buffer {
  const payload = Buffer.concat([
    Buffer.from(PROOF_KEYWORD, "latin1"),
    Buffer.from([0]),
    Buffer.from(JSON.stringify(proof), "utf8"),
  ]);
  const chunk = Buffer.alloc(12 + payload.length);
  chunk.writeUInt32BE(payload.length, 0);
  chunk.write("tEXt", 4, "latin1");
  payload.copy(chunk, 8);
  chunk.writeUInt32BE(
    crc32(chunk.subarray(4, 8 + payload.length)),
    8 + payload.length,
  );

  let offset = 8;
  while (offset + 12 <= png.length) {
    const length = png.readUInt32BE(offset);
    const type = png.toString("latin1", offset + 4, offset + 8);
    if (type === "IEND") {
      return Buffer.concat([
        png.subarray(0, offset),
        chunk,
        png.subarray(offset),
      ]);
    }
    offset += 12 + length;
  }
  throw new Error("invalid PNG: IEND not found");
}

function isProof(value: unknown): value is ShotProof {
  if (typeof value !== "object" || value === null) return false;
  const proof = value as Partial<ShotProof>;
  return (
    proof.schema === 1 &&
    typeof proof.commit === "string" &&
    proof.commit !== "" &&
    typeof proof.screen === "string" &&
    proof.screen !== "" &&
    (proof.sourceDigest === undefined ||
      (typeof proof.sourceDigest === "string" &&
        /^[0-9a-f]{64}$/.test(proof.sourceDigest)))
  );
}

/**
 * Reads the proof chunk; a damaged chunk is an error, never an absence.
 * Legacy frames without the chunk return null.
 */
export function readProof(png: Buffer): ShotProof | null {
  let offset = 8;
  while (offset + 12 <= png.length) {
    const length = png.readUInt32BE(offset);
    const type = png.toString("latin1", offset + 4, offset + 8);
    const data = png.subarray(offset + 8, offset + 8 + length);
    const checksum = png.readUInt32BE(offset + 8 + length);
    if (crc32(png.subarray(offset + 4, offset + 8 + length)) !== checksum) {
      throw new Error(`corrupt PNG chunk: ${type}`);
    }
    if (type === "tEXt") {
      const separator = data.indexOf(0);
      if (
        separator >= 0 &&
        data.toString("latin1", 0, separator) === PROOF_KEYWORD
      ) {
        const proof: unknown = JSON.parse(data.toString("utf8", separator + 1));
        if (!isProof(proof)) throw new Error("invalid proof payload");
        return proof;
      }
    }
    if (type === "IEND") break;
    offset += 12 + length;
  }
  return null;
}

/** SHA-256 of a buffer, hex encoded. */
export function sha256Hex(data: Buffer): string {
  return createHash("sha256").update(data).digest("hex");
}

/**
 * Removes the harness stamp from a PNG without touching any other chunk.
 *
 * The stamp is the only part of a frame that changes on every capture run;
 * the rest of the bytes are the pixels. The gate uses this to decide whether
 * a re-capture actually changed a screen instead of only its provenance.
 */
export function stripProof(png: Buffer): Buffer {
  let offset = 8;
  const chunks: Buffer[] = [Buffer.from(png.subarray(0, 8))];
  while (offset + 12 <= png.length) {
    const length = png.readUInt32BE(offset);
    const type = png.toString("latin1", offset + 4, offset + 8);
    const keyword = png.toString("latin1", offset + 8, offset + 8 + length);
    if (!(type === "tEXt" && keyword.startsWith("origa-proof\u0000"))) {
      chunks.push(Buffer.from(png.subarray(offset, offset + 12 + length)));
    }
    if (type === "IEND") break;
    offset += 12 + length;
  }
  return Buffer.concat(chunks);
}

/**
 * Identity of the pixels of a capture: SHA-256 of the PNG without its proof
 * chunk. The Python side of the gate computes the same digest; the shared
 * fixture in `shots/fixtures/pixel-digest.json` keeps both in sync.
 */
export function pixelDigest(png: Buffer): string {
  return sha256Hex(stripProof(png));
}

/**
 * Pixel dimensions of a PNG, read from the IHDR chunk.
 *
 * The capture does not trust the requested viewport: the file on disk is
 * the fact that ends up in the registry.
 */
export function readPngSize(data: Buffer): { width: number; height: number } {
  return { width: data.readUInt32BE(16), height: data.readUInt32BE(20) };
}

/**
 * File name of a capture — deterministic, one screen per file.
 *
 * The locale is part of the name: two locales of one screen in the same
 * output directory would otherwise overwrite each other while the
 * registry keeps both entries.
 */
export function shotFileName(
  scenario: string,
  screen: string,
  viewport: ViewportTag,
  locale: string,
): string {
  return `${scenario}--${screen}--${viewport}--${locale}.png`;
}

/** Stable file name of a capture kept in the repository for PR review. */
export function repoImageName(entry: {
  scenario: string;
  screen: string;
  viewport: ViewportTag;
  locale: string;
}): string {
  return shotFileName(
    entry.scenario,
    entry.screen,
    entry.viewport,
    entry.locale,
  );
}

/** Key of a capture inside the registry. */
export function shotKey(entry: {
  scenario: string;
  screen: string;
  viewport: string;
  locale: string;
}): string {
  return `${entry.scenario}--${entry.screen}--${entry.viewport}--${entry.locale}`;
}
