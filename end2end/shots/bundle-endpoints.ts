/**
 * Baked-endpoint verification: the URLs compiled into the bundle must
 * match the harness-declared port trio, with the mismatch described
 * against the derived trio of this checkout.
 */
import { derivedPortTrioNote, type E2ePorts } from "./config.ts";

import {
  CHUNK_BYTES,
  CHUNK_OVERLAP,
  readServedBundleChunks,
} from "./bundle-scan.ts";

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
    errors.push(
      `в отданном бандле нет ${variable}=${target}: ${detail}. ` +
        "Бандл собран под другие порты — пересоберите его под порты харнеса " +
        "(E2E_TRAILBASE_PORT / E2E_CDN_PORT) или задайте эти переменные по портам бандла" +
        derivedPortTrioNote(derivedPorts),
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
