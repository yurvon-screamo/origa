import type { Browser } from "@playwright/test";
import { mkdir, writeFile } from "node:fs/promises";
import { join } from "node:path";

import {
  detectBakedEndpoints,
  type BakedEndpoints,
} from "./bundle-endpoints.ts";
import {
  APP_PORT,
  derivedE2ePorts,
  repoRoot,
  TRAILBASE_BASE_URL,
} from "./config.ts";
import { createSink } from "./capture.ts";
import { inventory } from "./inventory.generated.ts";
import { scopedDigestProvider } from "./source-digest.ts";
import type { Examiner } from "./examiner/examine.ts";
import type { ShotEntry, ShotManifest } from "./manifest.ts";
import { closeWithoutMasking } from "./closing.ts";
import { openShotSession } from "./session.ts";
import { getImplementation } from "./scenarios/index.ts";
import { DEFAULT_VIEWPORTS, type ViewportTag } from "./viewports.ts";

export interface RunOptions {
  outDir: string;
  /** Label of the run — the file name of the manifest. */
  label?: string;
  /** CDN URL the bundle is expected to point at. */
  cdnBaseUrl: string;
  /** TrailBase URL the bundle is expected to point at. */
  trailbaseUrl?: string;
  commit: string;
  viewports?: ViewportTag[];
  locale?: string;
  baseURL?: string;
  /** Examines every captured screen with the d3 decision model when set. */
  examiner?: Examiner;
}

export interface ScenarioResult {
  entries: ShotEntry[];
  baked: BakedEndpoints;
}

/**
 * Captures one scenario in every requested viewport.
 *
 * Each viewport gets its own browser context: the app caches the loaded
 * dictionaries in IndexedDB, and a reused context would show the second
 * viewport a warmed-up app instead of the one a phone user sees.
 *
 * The served bundle is checked BEFORE the first pixel: a second trunk in
 * the same worktree can rewrite `origa_ui/dist` under a running server,
 * and the capture must never photograph a bundle with foreign ports.
 */
export async function runScenario(
  browser: Browser,
  id: string,
  options: RunOptions,
): Promise<ScenarioResult> {
  const scenario = getImplementation(id);
  const viewports = options.viewports ?? DEFAULT_VIEWPORTS;
  const locale = options.locale ?? scenario.locale;
  const baseURL =
    options.baseURL ??
    scenario.baseURL ??
    process.env.E2E_APP_BASE_URL ??
    `http://localhost:${APP_PORT}`;
  const baked = await detectBakedEndpoints(
    baseURL,
    {
      trailbaseUrl: options.trailbaseUrl ?? TRAILBASE_BASE_URL,
      cdnBaseUrl: options.cdnBaseUrl,
    },
    derivedE2ePorts(repoRoot),
  );
  const cdnBaseUrl = baked.cdnBaseUrl;
  const entries: ShotEntry[] = [];

  for (const viewport of viewports) {
    const session = await openShotSession({
      browser,
      baseURL,
      locale,
      viewport,
      preset: scenario.preset,
      auth: scenario.auth,
      consent: scenario.consent,
    });
    let failed = false;
    try {
      const sink = createSink(session.page, {
        outDir: options.outDir,
        scenario: scenario.id,
        title: scenario.title,
        route: scenario.route,
        viewport,
        locale,
        baseURL,
        cdnBaseUrl,
        commit: options.commit,
        examiner: options.examiner,
        sourceDigestFor: scopedDigestProvider(
          repoRoot,
          inventory,
          scenario.id,
          viewport,
        ),
      });
      await scenario.run(
        {
          page: session.page,
          context: session.context,
          baseURL,
          locale,
          viewport,
        },
        sink,
      );
      entries.push(...sink.entries);
    } catch (error) {
      // The first error is logged before anything can replace it: a
      // scenario that died with its browser context already gone used
      // to surface the close() exception instead, and a round was spent
      // on that false diagnosis (uwuwu#2649).
      failed = true;
      console.error(
        `  ✗ ${scenario.id} [${viewport}]: failed at stage "scenario.run": ${
          error instanceof Error ? error.message : String(error)
        }`,
      );
      throw error;
    } finally {
      if (failed) {
        await closeWithoutMasking(
          () => session.close(),
          `close() after the failed scenario ${scenario.id} [${viewport}]`,
        );
      } else {
        await session.close();
      }
    }
  }

  return { entries, baked };
}

/**
 * Captures a scenario and writes its manifest.
 *
 * The manifest is the hand-off between the browser process and the CLI:
 * the files live in the output directory, the manifest tells what they
 * are.
 */
export async function runScenarioWithManifest(
  browser: Browser,
  id: string,
  options: RunOptions,
): Promise<ShotEntry[]> {
  const { entries, baked } = await runScenario(browser, id, options);
  const manifest: ShotManifest = {
    version: 1,
    label: options.label ?? id,
    entries,
    baked,
  };
  await mkdir(options.outDir, { recursive: true });
  await writeFile(
    join(options.outDir, `manifest.${id}.json`),
    `${JSON.stringify(manifest, null, 2)}\n`,
  );
  return entries;
}
