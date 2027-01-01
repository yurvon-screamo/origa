// Part of `bundle.ts`, extracted without behavior change (uwuwu#3493).
import { join } from "node:path";
import { derivedPortTrioNote, type E2ePorts } from "./config.ts";
import {
  readDistBundleChunks,
  readServedBundleChunks,
  findEndpoint,
  describeChunks,
} from "./bundle-part-b.ts";
import type { ExpectedEndpoints, BakedEndpoints } from "./bundle";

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
