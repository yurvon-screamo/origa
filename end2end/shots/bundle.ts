import { readFile } from "node:fs/promises";
import { join } from "node:path";

import { formatE2ePortEnv, type E2ePorts } from "./config.ts";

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
 */
function endpointVariants(target: string): string[] {
  let url: URL;
  try {
    url = new URL(target);
  } catch {
    throw new Error(
      `некорректный ожидаемый URL: "${target}" — задайте SHOT_CDN_BASE_URL или E2E_*_PORT`,
    );
  }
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

/** Origins actually baked into the bundle, for a readable mismatch message. */
function describeChunks(chunks: readonly string[]): string[] {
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

/**
 * Errors for endpoints whose expected URL is not baked into the bundle.
 *
 * The optional third parameter carries the derived trio of this
 * checkout: when given, each mismatch appends it as a signed
 * ready-to-copy env trio, so the operator does not compute the ports
 * by hand. The signature distinguishes it from the effective target
 * ports of the current process (canonical under `CI=true`, overridden
 * under explicit `E2E_*_PORT`) printed in the same message.
 */
export function verifyBakedUrls(
  chunks: readonly string[],
  expected: ExpectedEndpoints,
  derivedPorts?: E2ePorts,
): string[] {
  const errors: string[] = [];
  for (const [variable, target] of [
    ["TRAILBASE_URL", expected.trailbaseUrl],
    ["ORIGA_CDN_BASE_URL", expected.cdnBaseUrl],
  ] as const) {
    if (findEndpoint(chunks, target) !== null) continue;
    const found = describeChunks(chunks);
    const detail =
      found.length > 0
        ? `найдены ${found.join(", ")}`
        : "ни одного адреса не найдено";
    const derived =
      derivedPorts === undefined
        ? ""
        : ` derived-тройка этого чекаута: ${formatE2ePortEnv(derivedPorts)}`;
    errors.push(
      `в отданном бандле нет ${variable}=${target}: ${detail}. ` +
        "Бандл собран под другие порты — пересоберите его под порты харнеса " +
        "(E2E_TRAILBASE_PORT / E2E_CDN_PORT) или задайте эти переменные по портам бандла" +
        derived,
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
  derivedPorts?: E2ePorts,
): BakedEndpoints {
  const errors = verifyBakedUrls(chunks, expected, derivedPorts);
  if (errors.length > 0) throw new Error(errors.join("\n"));
  return {
    trailbaseUrl:
      findEndpoint(chunks, expected.trailbaseUrl) ?? expected.trailbaseUrl,
    cdnBaseUrl:
      findEndpoint(chunks, expected.cdnBaseUrl) ?? expected.cdnBaseUrl,
  };
}

/**
 * Reads the served bundle again for every scenario: another trunk can
 * rewrite `origa_ui/dist` between scenarios of one run, so the first
 * verdict never proves what the later frames were photographed from.
 */
export async function detectBakedEndpoints(
  baseURL: string,
  expected: ExpectedEndpoints,
  derivedPorts?: E2ePorts,
): Promise<BakedEndpoints> {
  const isComplete = (chunks: string[]): boolean =>
    findEndpoint(chunks, expected.trailbaseUrl) !== null &&
    findEndpoint(chunks, expected.cdnBaseUrl) !== null;
  const found = await readServedBundleChunks(baseURL, undefined, isComplete);
  return bakedEndpoints(found, expected, derivedPorts);
}
