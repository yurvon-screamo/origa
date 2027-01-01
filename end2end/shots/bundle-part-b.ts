// Part of `bundle.ts`, extracted without behavior change (uwuwu#3493).
import { readFile } from "node:fs/promises";
import { join } from "node:path";
import {
  ASSET_PATTERN,
  CHUNK_BYTES,
  CHUNK_OVERLAP,
  chunksOf,
  scanBundle,
  endpointVariants,
} from "./bundle-part-a.ts";

export async function readDistBundleChunks(distDir: string): Promise<string[]> {
  const indexHtml = await readFile(join(distDir, "index.html"), "utf8");
  return await scanBundle(indexHtml, (asset) => readFile(join(distDir, asset)));
}

export async function readServedBundleChunks(
  baseURL: string,
  signal?: AbortSignal,
  isComplete?: (chunks: string[]) => boolean,
): Promise<string[]> {
  const response = await fetch(baseURL, { signal });
  if (!response.ok) {
    throw new Error(`бандл по ${baseURL} ответил HTTP ${response.status}`);
  }
  const indexHtml = await response.text();
  return await scanBundle(
    indexHtml,
    async (asset) => {
      const assetResponse = await fetch(new URL(asset, baseURL), { signal });
      if (!assetResponse.ok) {
        throw new Error(`ассет ${asset} ответил HTTP ${assetResponse.status}`);
      }
      return Buffer.from(await assetResponse.arrayBuffer());
    },
    isComplete,
  );
}

export function findEndpoint(
  chunks: readonly string[],
  target: string,
): string | null {
  for (const variant of endpointVariants(target)) {
    for (const [chunkIndex, chunk] of chunks.entries()) {
      let from = 0;
      for (;;) {
        const index = chunk.indexOf(variant, from);
        if (index < 0) break;
        const next = chunk[index + variant.length];
        if (next === undefined) {
          // A full non-final chunk ends at the overlap edge; the next chunk
          // repeats that region and carries the following byte. Short
          // injected chunks (unit tests, preflight facts) are whole data.
          const atChunkEdge =
            chunk.length === CHUNK_BYTES + CHUNK_OVERLAP &&
            chunkIndex < chunks.length - 1;
          if (atChunkEdge) {
            from = index + 1;
            continue;
          }
          return variant;
        }
        // A longer port (`4000` → `40000`) is a different endpoint.
        if (!/[0-9]/u.test(next)) return variant;
        from = index + 1;
      }
    }
  }
  return null;
}

export function describeChunks(chunks: readonly string[]): string[] {
  const found = new Set<string>();
  for (const chunk of chunks) {
    for (const match of chunk.matchAll(
      /https?:\/\/(?:localhost:\d{1,5}|127\.0\.0\.1:\d{1,5}|[A-Za-z0-9-]+(?:\.[A-Za-z0-9-]+)*\.[A-Za-z]{2,}(?::\d{1,5})?)/gu,
    )) {
      found.add(match[0]);
    }
  }
  return [...found].slice(0, 8);
}
