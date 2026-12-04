import { existsSync } from "node:fs";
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
 */
export const SERVE_MODE: ServeMode = process.env.CI ? "dist" : "build";

/** Production CDN endpoint — read-only, safe as a content source. */
export const DEFAULT_PROD_CDN_URL = "https://s3.origa.uwuwu.net";

/**
 * Port the local corpus server listens on.
 *
 * Overridable (`E2E_CDN_PORT`): a developer machine may run its own
 * service on 8080 (a local llama-server, say) — Playwright would then
 * "reuse" that stranger as its CDN server and the app would download
 * its dictionaries from it.
 */
export const LOCAL_CDN_PORT = parsePort(
  "E2E_CDN_PORT",
  process.env.E2E_CDN_PORT ?? 8080,
);

/**
 * Port the TrailBase fixture listens on.
 *
 * Overridable (`E2E_TRAILBASE_PORT`): a shared dev machine may already run
 * a TrailBase from ANOTHER checkout (a parallel worktree) — the hard-coded
 * port would either collide with it or make the global setup kill the
 * stranger's process (`pkill 'trail run'` was global before this override
 * and the port-scoped kill relies on the address being part of the
 * command line).
 */
export const TRAILBASE_PORT = parsePort(
  "E2E_TRAILBASE_PORT",
  process.env.E2E_TRAILBASE_PORT ?? 4000,
);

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
 * A warm trunk build answers the port within seconds; the budget only
 * bounds the cold case — an empty cargo cache compiles the whole
 * workspace for wasm32, which does not fit the previous 10-minute
 * default and killed the run on a fresh machine. A server process that
 * exits is reported immediately regardless of this budget, so a
 * generous default costs nothing except a longer hang for a start that
 * neither answers nor dies.
 *
 * Overridable (`E2E_APP_SERVER_TIMEOUT`): machines slower than the
 * default hour can set a higher ceiling.
 */
export const APP_SERVER_TIMEOUT = parseTimeout(
  "E2E_APP_SERVER_TIMEOUT",
  process.env.E2E_APP_SERVER_TIMEOUT ?? 3_600_000,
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

/**
 * Port the app is served on.
 *
 * Overridable (`E2E_APP_PORT`): sibling agent sessions share this machine
 * — two captures must not fight over the same app port.
 */
export const APP_PORT = parsePort(
  "E2E_APP_PORT",
  process.env.E2E_APP_PORT ?? 1420,
);

/** Repository root — `end2end/` lives one level below it. */
export const repoRoot = join(fileURLToPath(new URL("../..", import.meta.url)));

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
 * A local corpus wins (same bytes the developer sees). Without one — a
 * fresh factory worktree has no `cdn/`, it is gitignored — the production
 * CDN serves the content instead. The URL is compiled into the bundle
 * (`build.rs` → `rustc-env`), so it is a build-time decision.
 */
export function resolveCdnSource(
  env: NodeJS.ProcessEnv = process.env,
): CdnSource {
  const cacheDir =
    env.ORIGA_CDN_CACHE_DIR ?? env.ORIGA_CDN_DIR ?? defaultCdnCacheDir;
  if (existsSync(cacheDir)) {
    return {
      baseUrl: `http://localhost:${LOCAL_CDN_PORT}`,
      cacheDir,
      serveLocally: true,
    };
  }
  return {
    baseUrl: env.SHOT_CDN_BASE_URL ?? DEFAULT_PROD_CDN_URL,
    cacheDir: null,
    serveLocally: false,
  };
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
