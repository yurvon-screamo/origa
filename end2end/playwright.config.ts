import { defineConfig, devices } from "@playwright/test";
import { defineBddConfig } from "playwright-bdd";

import {
  APP_PORT,
  APP_SERVER_TIMEOUT,
  LOCAL_CDN_PORT,
  TRAILBASE_BASE_URL,
  resolveCdnSource,
} from "./shots/config.ts";
import { stripColorFlags } from "./helpers/color-env.ts";

const isCI = !!process.env.CI;

// Where the app takes its CDN content from — the same module the
// screenshots config uses, so the two runners cannot disagree. The URL is
// compiled into the bundle (`build.rs` → `rustc-env`), so switching the
// source means rebuilding.
const { baseUrl: cdnBaseUrl, cacheDir: cdnCacheDir } = resolveCdnSource();

/** The app origin the suite runs against; also the inbox seam opt-in scope. */
export const APP_BASE_URL = `http://localhost:${APP_PORT}`;

const bddTestDir = defineBddConfig({
  features: "./bdd/features",
  steps: "./bdd/**/*.ts",
});

// The webServer inherits process.env: an agent session's NO_COLOR=1
// kills trunk 0.21.14 before the first build line.
stripColorFlags();

export default defineConfig({
  // No root testDir: native *.spec.ts tests were decommissioned — all
  // scenarios live in Gherkin now; the bdd project owns its testDir via
  // defineBddConfig.
  timeout: 60000,
  expect: {
    timeout: 10000,
  },
  fullyParallel: true,
  forbidOnly: isCI,
  // No retries: the suite waits for states, not for clocks, so a failure
  // is a real failure. The CI matrix uses this config unchanged — one
  // attempt per scenario, no CLI override.
  retries: 0,
  workers: isCI ? 2 : 2,
  reporter: isCI
    ? [["blob", { outputDir: "blob-report" }]]
    : [["html", { open: "on-failure", host: "0.0.0.0" }]],
  use: {
    baseURL: APP_BASE_URL,
    // Tests assert Russian UI copy (BDD features + page objects), and a
    // brand-new profile now inherits the browser locale (see
    // create_new_user_from_session) instead of a hardcoded default. Pin
    // the context locale so the suite is deterministic regardless of the
    // runner's default navigator.languages (en-US on CI runners).
    locale: "ru-RU",
    // Trace the only attempt: with no retries, "on-first-retry" never fires.
    trace: "retain-on-first-failure",
    screenshot: "only-on-failure",
    video: "retain-on-failure",
    // Constrain the renderer memory budget so that desktop CI fails like
    // an iOS WKWebView instead of silently surviving memory-hungry pages
    // (jetsam kills the iOS app at ~1.5 GB; the black-screen set-import
    // crash was invisible on desktop for exactly this reason).
    // 1 GB c-group-style V8 heap cap: JS heap + WASM linear memory grow
    // inside this budget, so a page that would OOM a phone OOMs the test.
    launchOptions: {
      args: ["--js-flags=--max-old-space-size=1024", "--memory-pressure-off"],
    },
  },
  projects: [
    {
      name: "bdd",
      testDir: bddTestDir,
      // BDD scenarios span multiple pages and frequently reload WASM
      // (onboarding, lesson lifecycle) or do a full login twice (the
      // sync roundtrip: fixture login → logout → re-login). Each UI
      // login is a cold WASM load + TrailBase auth round-trip, so the
      // default 60s test timeout is too tight and aborts mid-flow.
      // 180s matches the `page` fixture timeout in bdd/fixtures.ts.
      timeout: 180000,
      use: {
        ...devices["Desktop Chrome"],
      },
    },
  ],
  webServer: [
    // The corpus server only exists when there IS a local corpus:
    // without one the app reads the content from the production CDN
    // instead of dying on a server started against a missing relative
    // path. Same recipe as the screenshots config; the served
    // directory is the serve-only chain (`ORIGA_CDN_CACHE_DIR` →
    // `ORIGA_CDN_DIR` → `~/origa-cdn`, shots/config.ts) — the build
    // and the preflight follow the corpus canon only (`cdn_dir()`,
    // ADR-083).
    ...(cdnCacheDir !== null
      ? [
          {
            command: `npx serve "${cdnCacheDir}" -p ${LOCAL_CDN_PORT} --no-clipboard --cors`,
            port: LOCAL_CDN_PORT,
            // A listener on our derived port is never "our" server: a
            // silent reuse would test a foreign bundle. The harness fails
            // the run instead (the port trio is deterministic per checkout).
            reuseExistingServer: false,
            // Startup budget only (not a scenario budget): under a
            // 2-core pin `npx serve` cold-start measured ~25 s to bind
            // (uwuwu#2594 S1 probe), which races the old 30 s ceiling
            // and fails the run before any scenario executes.
            timeout: 120000,
          },
        ]
      : []),
    {
      command: isCI
        ? `npx serve ../origa_ui/dist -s -p ${APP_PORT} --no-clipboard`
        : `cd ../origa_ui && trunk serve --port ${APP_PORT}`,
      port: APP_PORT,
      reuseExistingServer: false,
      // Shared startup ceiling (shots/config.ts): local trunk serve may
      // compile wasm32 from scratch; in CI the same constant bounds the
      // prebuilt dist server.
      timeout: APP_SERVER_TIMEOUT,
      stdout: "pipe",
      stderr: "pipe",
      env: {
        ORIGA_CDN_BASE_URL: cdnBaseUrl,
        TRAILBASE_URL: TRAILBASE_BASE_URL,
      },
    },
  ],
  globalSetup: "./global-setup.ts",
  globalTeardown: "./global-teardown.ts",
});
