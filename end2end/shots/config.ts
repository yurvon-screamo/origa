import { existsSync, symlinkSync } from "node:fs";
import { homedir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

/**
 * Shared decisions of the screenshot tool.
 *
 * The Playwright config imports this module, so it must stay free of
 * side effects: only `node:*` imports, never `../config` (its dotenv
 * bootstrap would run inside the Playwright process).
 */

/** How the app bundle is served. */
export type ServeMode = "build" | "dist";

/**
 * Single predicate for the serve mode.
 *
 * The Playwright config and the preflight MUST agree on it: if the
 * preflight checked the prebuilt bundle while the config built from
 * source, the font check would be bypassed exactly where it matters
 * (a local run builds through trunk, so `cdn/fonts/` is required).
 *
 * Resolution order: `SHOT_SERVE=dist|build`, then `CI` (dist), then the
 * local default `build` (hot reload through `trunk serve`). `SHOT_SERVE`
 * exists for a local capture through a release bundle: a debug WASM
 * hangs for over an hour on the N4-import presets, and every fresh
 * worktree pays a debug build before its first frame. The bundle must be
 * built under the derived port trio of this checkout; the preflight
 * prints the command.
 */
export const SERVE_MODE: ServeMode = resolveServeMode();

function resolveServeMode(): ServeMode {
  const requested = process.env.SHOT_SERVE;
  if (requested === "dist" || requested === "build") return requested;
  return process.env.CI ? "dist" : "build";
}

/** Production CDN endpoint — read-only, safe as a content source. */
export const DEFAULT_PROD_CDN_URL = "https://s3.origa.jp";

/** Repository root — `end2end/` lives one level below it. */
export const repoRoot = join(fileURLToPath(new URL("../..", import.meta.url)));

export interface E2ePorts {
  readonly trailbase: number;
  readonly cdn: number;
  readonly app: number;
}

const PORT_SLOTS = 500;
const PORT_STRIDE = 3;
const CI_PORTS: E2ePorts = { trailbase: 4000, cdn: 8080, app: 1420 };

/**
 * The derived port trio of a checkout — the path-hash trio, independent
 * of `CI` and of any `E2E_*_PORT` override.
 *
 * Single source for the non-CI branch of `resolveE2ePorts` below: the
 * mismatch message and the debug-preset warning print this trio as the
 * ready-to-copy rebuild recipe, so they must not re-derive it (under
 * `CI=true` the effective ports are the canonical trio, which would
 * only repeat the already-visible target and fix nothing).
 */
export function derivedE2ePorts(checkoutRoot: string = repoRoot): E2ePorts {
  const slot = checkoutSlot(checkoutRoot);
  return {
    trailbase: 4000 + slot * PORT_STRIDE,
    cdn: 8080 + slot * PORT_STRIDE,
    app: 1420 + slot * PORT_STRIDE,
  };
}

/** The ready-to-copy env trio of a port set, in declaration order. */
export function formatE2ePortEnv(ports: E2ePorts): string {
  return (
    `E2E_APP_PORT=${ports.app} ` +
    `E2E_TRAILBASE_PORT=${ports.trailbase} ` +
    `E2E_CDN_PORT=${ports.cdn}`
  );
}

/**
 * Signed derived-trio suffix of the baked-ports mismatch message:
 * the ready-to-copy env trio of this checkout, or empty when the
 * caller has no trio to print.
 */
export function derivedPortTrioNote(
  derivedPorts: E2ePorts | undefined,
): string {
  return derivedPorts === undefined
    ? ""
    : ` derived-тройка этого чекаута: ${formatE2ePortEnv(derivedPorts)}`;
}

/**
 * Resolves the three service ports of one checkout.
 *
 * Two worktrees on the same machine get different ports without a manual
 * override: the slot is a hash of the checkout path, which carries the
 * factory row-id. Explicit `E2E_*_PORT` values still win. CI keeps the
 * canonical ports because its jobs bake those URLs into builds and the
 * runners are isolated.
 *
 * A slot collision between checkouts is not repaired by taking a nearby
 * port: the harness refuses to bind an occupied port (see
 * `helpers/ports.ts`). A silent shift to another port would rebuild the
 * bundle against a URL the tests do not know about.
 */
export function resolveE2ePorts(
  env: NodeJS.ProcessEnv = process.env,
  checkoutRoot: string = repoRoot,
): E2ePorts {
  const derived = env.CI ? CI_PORTS : derivedE2ePorts(checkoutRoot);
  const ports = {
    trailbase: parsePort(
      "E2E_TRAILBASE_PORT",
      env.E2E_TRAILBASE_PORT ?? derived.trailbase,
    ),
    cdn: parsePort("E2E_CDN_PORT", env.E2E_CDN_PORT ?? derived.cdn),
    app: parsePort("E2E_APP_PORT", env.E2E_APP_PORT ?? derived.app),
  };
  const unique = new Set([ports.trailbase, ports.cdn, ports.app]);
  if (unique.size !== 3) {
    throw new Error(
      "E2E_*_PORT: порты сервисов коллидируют — задайте три разных порта",
    );
  }
  return ports;
}

/** FNV-1a of the checkout path, stable between the Playwright processes. */
function checkoutPathHash(checkoutRoot: string): number {
  let hash = 2166136261;
  for (let index = 0; index < checkoutRoot.length; index++) {
    hash ^= checkoutRoot.charCodeAt(index);
    hash = Math.imul(hash, 16777619);
  }
  return hash >>> 0;
}

function checkoutSlot(checkoutRoot: string): number {
  return checkoutPathHash(checkoutRoot) % PORT_SLOTS;
}

/**
 * Per-checkout namespace of the default run directory
 * (`/tmp/opencode/shots/<slug>/<label>`, uwuwu#2728).
 *
 * The basename keeps the directory recognizable; the eight hex digits are
 * the full 32-bit path hash, not the port slot: a slot collision is caught
 * by the occupied-port refusal, a run-directory collision would silently
 * mix two sessions' captures.
 */
export function checkoutSlug(checkoutRoot: string = repoRoot): string {
  const parts = checkoutRoot.split(/[\\/]/).filter(Boolean);
  const base = (parts.at(-1) ?? "checkout").replace(/[^A-Za-z0-9._-]/g, "-");
  const name = base === "" || base === "." || base === ".." ? "checkout" : base;
  const hash = checkoutPathHash(checkoutRoot).toString(16).padStart(8, "0");
  return `${name}-${hash}`;
}

/** Default run directory of a label in this checkout (uwuwu#2728). */
export function defaultRunDir(
  label: string,
  checkoutRoot: string = repoRoot,
): string {
  return join("/tmp/opencode/shots", checkoutSlug(checkoutRoot), label);
}

const PORTS = resolveE2ePorts();

/** Port the local corpus server listens on (`E2E_CDN_PORT` overrides). */
export const LOCAL_CDN_PORT = PORTS.cdn;

/** Port the TrailBase fixture listens on (`E2E_TRAILBASE_PORT` overrides). */
export const TRAILBASE_PORT = PORTS.trailbase;

/**
 * TrailBase endpoint the harness declares to the app build.
 *
 * The webServer recipes and the baked-URL check must derive it from one
 * constant: an inline `localhost:${TRAILBASE_PORT}` in a config would let
 * the declaration drift from what the capture verifies.
 */
export const TRAILBASE_BASE_URL = `http://localhost:${TRAILBASE_PORT}`;

function parsePort(name: string, raw: string | number): number {
  const value = Number(raw);
  if (!Number.isInteger(value) || value <= 0 || value > 65535) {
    throw new Error(
      `${name} должно быть целым портом 1..65535, получено: "${raw}"`,
    );
  }
  return value;
}

/**
 * Startup budget of the app webServer, milliseconds.
 *
 * The hour is a hang guard for a start that neither answers nor dies.
 * Both playwright configs pass it explicitly: locally it covers a cold
 * wasm32 build (the previous 10-minute default killed a fresh machine,
 * commit 0fb13d75f); in CI the webServer only serves the prebuilt dist
 * and the hour comes from the config, not from Playwright — its own
 * webServer default is 60 s. The job's `timeout-minutes` stays the
 * outer bound. A server process that exits is reported immediately
 * regardless of this budget.
 *
 * Overridable (`E2E_APP_SERVER_TIMEOUT`): machines slower than the
 * default hour can set a higher ceiling.
 */
const SERVER_STARTUP_TIMEOUT_MS = 3_600_000;

export const APP_SERVER_TIMEOUT = parseTimeout(
  "E2E_APP_SERVER_TIMEOUT",
  process.env.E2E_APP_SERVER_TIMEOUT ?? SERVER_STARTUP_TIMEOUT_MS,
);

export function parseTimeout(name: string, raw: string | number): number {
  const value = Number(raw);
  if (!Number.isFinite(value) || value <= 0) {
    throw new Error(
      `${name} должно быть положительным числом миллисекунд, получено: "${raw}"`,
    );
  }
  return value;
}

/** Port the app is served on (`E2E_APP_PORT` overrides). */
export const APP_PORT = PORTS.app;

/**
 * Where the CDN corpus lives by default: `~/origa-cdn` (machine-local state
 * outside the repository, shared by every worktree — mirrors
 * `origa/src/corpus.rs`; repo-root `cdn/` is no longer read). The
 * `$ORIGA_CDN_DIR` override is honored in `resolveCdnSource`.
 */
export const defaultCdnCacheDir = join(homedir(), "origa-cdn");

export interface CdnSource {
  /** URL the app bundle must point at for CDN content. */
  baseUrl: string;
  /** Local corpus directory; `null` when the content comes from the remote CDN. */
  cacheDir: string | null;
  /** Whether a local static server for the corpus has to be started. */
  serveLocally: boolean;
}

/**
 * Resolves where the app takes its CDN content from.
 *
 * A local corpus wins (same bytes the developer sees): the first non-empty
 * of `ORIGA_CDN_CACHE_DIR`, `ORIGA_CDN_DIR`, then the home default. An empty
 * string counts as unset at every level (canon `origa/src/corpus.rs`,
 * ADR-024) — `SHOT_CDN_BASE_URL` included, so both readers of that env
 * (`resolveCdnSource` and `expectedCdnBaseUrl`) agree on an empty value.
 * Without a local corpus — a fresh factory worktree has no
 * `cdn/`, it is gitignored — the production CDN serves the content instead.
 * The URL is compiled into the bundle (`build.rs` → `rustc-env`), so it is a
 * build-time decision.
 */
export function resolveCdnSource(
  env: NodeJS.ProcessEnv = process.env,
): CdnSource {
  const cacheDir =
    env.ORIGA_CDN_CACHE_DIR || env.ORIGA_CDN_DIR || defaultCdnCacheDir;
  if (existsSync(cacheDir)) {
    return {
      baseUrl: `http://localhost:${LOCAL_CDN_PORT}`,
      cacheDir,
      serveLocally: true,
    };
  }
  return {
    baseUrl: env.SHOT_CDN_BASE_URL || DEFAULT_PROD_CDN_URL,
    cacheDir: null,
    serveLocally: false,
  };
}

/**
 * Serve the staged dist fonts through the local corpus when the corpus
 * carries none (uwuwu#3589): a fresh materialized corpus has no
 * `fonts/` directory, the bundle's @font-face points at this CDN base,
 * and every face 404s — frames silently fall back to serif. The dist
 * build stages the same woff2 set under `public/fonts/`, so a symlink
 * closes the hole at its root instead of guarding the symptom. A real
 * `fonts/` directory is never touched; returns whether a link was made.
 *
 * The link is never cleaned up: it points into one worktree's dist, so
 * after that worktree is removed it dangles — harmless, `origa_ui/build.rs`
 * then registers no fonts exactly as it did for a fontless corpus.
 * A failed link is logged with both paths: the capture would otherwise
 * die later inside the font settle without naming this cause.
 */
export function ensureCorpusFontsLink(
  cacheDir: string | null,
  distFontsDir: string,
): boolean {
  if (cacheDir === null) return false;
  const link = join(cacheDir, "fonts");
  if (existsSync(link) || !existsSync(distFontsDir)) return false;
  try {
    symlinkSync(distFontsDir, link, "dir");
    return true;
  } catch (error) {
    console.error(
      `fonts link failed: ${link} -> ${distFontsDir}: ${error instanceof Error ? error.message : String(error)}`,
    );
    return false;
  }
}

/**
 * CDN endpoint a capture expects to be baked into the bundle.
 *
 * Every Playwright entry point uses it: an explicit override wins, and an
 * unset one falls back to the same source the webServer injects. An empty
 * string is never a valid expectation for the baked-URL check.
 */
export function expectedCdnBaseUrl(
  env: NodeJS.ProcessEnv = process.env,
): string {
  return env.SHOT_CDN_BASE_URL || resolveCdnSource(env).baseUrl;
}
