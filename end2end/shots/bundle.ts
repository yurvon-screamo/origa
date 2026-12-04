import { readFile } from "node:fs/promises";
import { join } from "node:path";

/** Bundle assets of the Leptos build, as referenced from index.html. */
const ASSET_PATTERN = /origa_ui-[^"'\s]+\.(?:js|wasm)/g;
const CHUNK_BYTES = 64 * 1024;
const CHUNK_OVERLAP = 512;

/** Endpoints the harness declares through its port trio. */
export interface ExpectedEndpoints {
  trailbaseUrl: string;
  cdnBaseUrl: string;
}

/** Endpoints actually baked into the served bundle. */
export interface BakedEndpoints {
  trailbaseUrl: string;
  cdnBaseUrl: string;
}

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
 * `isComplete` lets a caller stop before the large WASM asset when small
 * assets already carry both endpoints.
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
  const chunks = chunksOf(Buffer.from(indexHtml, "utf8"));
  if (isComplete(chunks)) return chunks;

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
 */
function endpointVariants(target: string): string[] {
  const url = new URL(target);
  const hosts =
    url.hostname === "localhost" || url.hostname === "127.0.0.1"
      ? ["localhost", "127.0.0.1"]
      : [url.hostname.toLowerCase()];
  const authority = url.port ? `:${url.port}` : "";
  return hosts.flatMap((host) => {
    const origin = `${url.protocol}//${host}${authority}`;
    return [origin, `${origin}/`];
  });
}

/** The exact bytes of an endpoint found in the bundle, or null. */
function findEndpoint(
  chunks: readonly string[],
  target: string,
): string | null {
  for (const variant of endpointVariants(target)) {
    if (chunks.some((chunk) => chunk.includes(variant))) return variant;
  }
  return null;
}

/** Ports actually baked into the bundle, for a readable mismatch message. */
function describeChunks(chunks: readonly string[]): string[] {
  const ports = new Set<string>();
  for (const chunk of chunks) {
    for (const match of chunk.matchAll(
      /https?:\/\/(?:localhost|127\.0\.0\.1):(\d{1,5})/gu,
    )) {
      ports.add(match[1]);
    }
  }
  return [...ports].map((port) => `http://localhost:${port}`);
}

/** Errors for endpoints whose expected URL is not baked into the bundle. */
export function verifyBakedUrls(
  chunks: readonly string[],
  expected: ExpectedEndpoints,
): string[] {
  const errors: string[] = [];
  for (const [variable, target] of [
    ["TRAILBASE_URL", expected.trailbaseUrl],
    ["ORIGA_CDN_BASE_URL", expected.cdnBaseUrl],
  ] as const) {
    if (findEndpoint(chunks, target) !== null) continue;
    const found = describeChunks(chunks);
    errors.push(
      `в отданном бандле нет ${variable}=${target}: найдены ${found.join(", ") || "ни одного адреса"}. ` +
        "Бандл собран под другие порты — пересоберите его под порты харнеса " +
        "(E2E_TRAILBASE_PORT / E2E_CDN_PORT) или задайте эти переменные по портам бандла",
    );
  }
  return errors;
}

/**
 * Resolves the baked values; a mismatch is a hard error, never a guess.
 * The returned values are the byte strings actually read from the bundle.
 */
export function bakedEndpoints(
  chunks: readonly string[],
  expected: ExpectedEndpoints,
): BakedEndpoints {
  const errors = verifyBakedUrls(chunks, expected);
  if (errors.length > 0) throw new Error(errors.join("\n"));
  return {
    trailbaseUrl:
      findEndpoint(chunks, expected.trailbaseUrl) ?? expected.trailbaseUrl,
    cdnBaseUrl:
      findEndpoint(chunks, expected.cdnBaseUrl) ?? expected.cdnBaseUrl,
  };
}

/**
 * The served bundle is the same for every scenario of a run, so the
 * download and the verdict are cached once per endpoint pair.
 */
let cached: { key: string; value: BakedEndpoints } | null = null;

export async function detectBakedEndpoints(
  baseURL: string,
  expected: ExpectedEndpoints,
): Promise<BakedEndpoints> {
  const key = `${baseURL}|${expected.trailbaseUrl}|${expected.cdnBaseUrl}`;
  if (cached?.key === key) return cached.value;
  const isComplete = (chunks: string[]): boolean =>
    findEndpoint(chunks, expected.trailbaseUrl) !== null &&
    findEndpoint(chunks, expected.cdnBaseUrl) !== null;
  const found = await readServedBundleChunks(baseURL, undefined, isComplete);
  const value = bakedEndpoints(found, expected);
  cached = { key, value };
  return value;
}
