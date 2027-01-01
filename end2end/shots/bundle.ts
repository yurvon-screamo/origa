import { readFile } from "node:fs/promises";
import { join } from "node:path";

import { derivedPortTrioNote, type E2ePorts } from "./config.ts";
import {
  ASSET_PATTERN,
  CHUNK_BYTES,
  CHUNK_OVERLAP,
  chunksOf,
  scanBundle,
  endpointVariants,
} from "./bundle-part-a.ts";
import {
  readDistBundleChunks,
  readServedBundleChunks,
  findEndpoint,
  describeChunks,
} from "./bundle-part-b.ts";
import {
  verifyBakedUrls,
  bakedEndpoints,
  detectBakedEndpoints,
} from "./bundle-part-c.ts";
export { verifyBakedUrls, bakedEndpoints, detectBakedEndpoints };

export { readDistBundleChunks, readServedBundleChunks };

export { chunksOf, scanBundle };

/** Bundle assets of the Leptos build, as referenced from index.html. */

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

/**
 * Scans the bundle through the loader: `index.html` names the assets, the
 * loader reads them either from disk or from the running server.
 *
 * Only asset bytes count: `origa_ui/index.html` itself carries the
 * production CDN font URL, which could satisfy the CDN arm without reading
 * the bundle at all. `isComplete` lets a caller stop before the large WASM
 * asset when small assets already carry both endpoints.
 */

/** Endpoints baked into a prebuilt `origa_ui/dist`, read without a server. */

/** Endpoints baked into the bundle a server currently hands out. */

/**
 * `trunk serve` gets `localhost` from the harness and `127.0.0.1` from the
 * runbook: both are the same endpoint, and the port carries the decision.
 */

/** The exact bytes of an endpoint found in the bundle, or null. */

/** Origins actually baked into the bundle, for a readable mismatch message. */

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

/**
 * Resolves the baked values; a mismatch is a hard error, never a guess.
 * The returned values are the byte strings actually read from the bundle.
 */

/**
 * Reads the served bundle again for every scenario: another trunk can
 * rewrite `origa_ui/dist` between scenarios of one run, so the first
 * verdict never proves what the later frames were photographed from.
 */
