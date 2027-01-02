/**
 * Bundle scanning: find the built JS/WASM assets from index.html and
 * read them in bounded latin1 chunks (a debug WASM can be hundreds of
 * megabytes; the overlap keeps a URL crossing a chunk boundary intact).
 */
import { readFile } from "node:fs/promises";
import { join } from "node:path";


/** Bundle assets of the Leptos build, as referenced from index.html. */
const ASSET_PATTERN = /origa_ui-[^"'\s]+\.(?:js|wasm)/g;
const CHUNK_BYTES = 64 * 1024;
const CHUNK_OVERLAP = 512;


/**
 * Bounded latin1 chunks of the bundle. A debug WASM can be hundreds of
 * megabytes, so the scan never decodes the whole asset at once; the overlap
 * keeps a URL that crosses a chunk boundary intact.
 */
export function chunksOf(bytes: Buffer): string[] {
  const chunks: string[] = [];
  for (let offset = 0; offset < bytes.length; offset += CHUNK_BYTES) {
    const end = Math.min(offset + CHUNK_BYTES + CHUNK_OVERLAP, bytes.length);
    chunks.push(bytes.toString("latin1", offset, end));
  }
  return chunks;
}

/**
 * Scans the bundle through the loader: `index.html` names the assets, the
 * loader reads them either from disk or from the running server.
 *
 * Only asset bytes count: `origa_ui/index.html` itself carries the
 * production CDN font URL, which could satisfy the CDN arm without reading
 * the bundle at all. `isComplete` lets a caller stop before the large WASM
 * asset when small assets already carry both endpoints.
 */
export async function scanBundle(
  indexHtml: string,
  loadAsset: (asset: string) => Promise<Buffer>,
  isComplete: (chunks: string[]) => boolean = () => false,
): Promise<string[]> {
  const assets = [...indexHtml.matchAll(ASSET_PATTERN)].map(
    (match) => match[0],
  );
  if (assets.length === 0) {
    throw new Error("в index.html бандла нет ассетов origa_ui-*.js/wasm");
  }
  const chunks: string[] = [];

  // JS first: it is small and carries the URLs in some build layouts.
  const ordered = [
    ...assets.filter((asset) => asset.endsWith(".js")),
    ...assets.filter((asset) => asset.endsWith(".wasm")),
  ];
  for (const asset of ordered) {
    chunks.push(...chunksOf(await loadAsset(asset)));
    if (isComplete(chunks)) break;
  }
  if (chunks.length === 0) {
    throw new Error("не удалось прочитать бандл — ассеты пусты");
  }
  return chunks;
}

/** Endpoints baked into a prebuilt `origa_ui/dist`, read without a server. */
export async function readDistBundleChunks(distDir: string): Promise<string[]> {
  const indexHtml = await readFile(join(distDir, "index.html"), "utf8");
  return await scanBundle(indexHtml, (asset) => readFile(join(distDir, asset)));
}

/** Endpoints baked into the bundle a server currently hands out. */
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

/**
 * `trunk serve` gets `localhost` from the harness and `127.0.0.1` from the
 * runbook: both are the same endpoint, and the port carries the decision.
