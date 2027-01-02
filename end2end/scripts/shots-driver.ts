/**
 * The Playwright driver run and the run-directory guards around it:
 * an early refusal on a foreign manifest, driver spawning under the
 * watch budget, and manifest reading for the coverage/store commands.
 */
import { spawn } from "node:child_process";
import { readdir, readFile } from "node:fs/promises";
import { join } from "node:path";

import {
  STAGE_DRIVER,
  STAGE_WEBSERVER,
  playwrightDriverCommand,
  watchDriver,
} from "../shots/driver-watch.ts";
import {
  foreignManifestReason,
  type ShotEntry,
  type ShotManifest,
} from "../shots/manifest.ts";
import { SERVE_MODE, TRAILBASE_BASE_URL } from "../shots/config.ts";

import { end2endRoot, headCommit } from "./shots-env.ts";
import type { Options } from "./shots-options.ts";
import { validateCaptureOptions } from "./shots-proof-gate.ts";

/**
 * Runs the Playwright driver that owns the browser session.
 *
 * The watch (shots/driver-watch.ts, uwuwu#2556) owns the driver's
 * stdout/stderr (stdin stays inherit), announces stages and heartbeats,
 * and enforces the absolute capture budget on the driver's own process
 * tree only. The spawn is detached on POSIX so the tree has one group
 * to kill; Windows kills the pid tree via taskkill.
 */
export async function runDriver(
  options: Options,
  appBaseUrl: string,
  cdnBaseUrl: string,
  ollamaUrl: string,
  captureTimeoutMs: number,
): Promise<number> {
  const driver = playwrightDriverCommand(end2endRoot);
  const child = spawn(
    driver.command,
    [
      ...driver.argsPrefix,
      "test",
      "--config=playwright.screenshots.config.ts",
      "capture.spec.ts",
    ],
    {
      cwd: end2endRoot,
      stdio: ["inherit", "pipe", "pipe"],
      detached: process.platform !== "win32",
      env: {
        ...process.env,
        SHOT_SCENARIOS: options.scenario.join(","),
        SHOT_OUT_DIR: options.out,
        SHOT_LABEL: options.label,
        SHOT_VIEWPORTS: options.viewports.join(","),
        SHOT_LOCALE: options.locale ?? "",
        SHOT_CDN_BASE_URL: cdnBaseUrl,
        SHOT_TRAILBASE_URL: TRAILBASE_BASE_URL,
        SHOT_COMMIT: headCommit(),
        E2E_APP_BASE_URL: appBaseUrl,
        ...(options.examine
          ? {
              SHOT_EXAMINE: "1",
              SHOT_EXAM_MODEL: options.examModel,
              SHOT_EXAM_OLLAMA_URL: ollamaUrl,
            }
          : {}),
      },
    },
  );
  const result = await watchDriver(child, {
    timeoutMs: captureTimeoutMs,
    // In build mode the driver always raises its own webServer on
    // APP_PORT — `--base-url` only repoints the user-facing base URL,
    // the cold build inside the driver still happens (review Low).
    initialStage: SERVE_MODE === "build" ? STAGE_WEBSERVER : STAGE_DRIVER,
  });
  return result.code;
}

/**
 * Early refusal of a capture: invalid flag combination, or the run
 * directory already holds a foreign manifest (uwuwu#2728). The recipe
 * needs the exact run directory for the `--run` step, so it is printed
 * here — before preflight and the driver. `null` lets the capture run.
 */
export async function captureRefusal(options: Options): Promise<string | null> {
  const flagError = validateCaptureOptions(options);
  if (flagError) return flagError;
  console.log(`каталог прогона: ${options.out}`);
  return foreignRunDirectory(options);
}

/**
 * Refusal text when the run directory already holds a foreign manifest,
 * or `null` when the directory is empty or a legitimate re-run
 * (uwuwu#2728). Checked before preflight and the driver.
 */
async function foreignRunDirectory(options: Options): Promise<string | null> {
  let manifests: ShotManifest[];
  try {
    manifests = await readRunManifests(options.out);
  } catch (error) {
    return (
      `каталог прогона ${options.out}: манифесты не читаются (${error instanceof Error ? error.message : String(error)}). ` +
      "Задайте новый --label/--out или удалите каталог."
    );
  }
  const head = headCommit();
  for (const manifest of manifests) {
    const reason = foreignManifestReason(manifest, options.label, head);
    if (reason) {
      return (
        `каталог прогона ${options.out} уже занят чужим прогоном: ${reason}. ` +
        "Задайте новый --label/--out или удалите каталог."
      );
    }
  }
  return null;
}

/** Reads every per-scenario manifest of a run directory (empty when absent). */
async function readRunManifests(outDir: string): Promise<ShotManifest[]> {
  let files: string[];
  try {
    files = await readdir(outDir);
  } catch (error) {
    if ((error as NodeJS.ErrnoException).code === "ENOENT") return [];
    throw error;
  }
  const manifests: ShotManifest[] = [];
  for (const file of files.filter(
    (name) => name.startsWith("manifest.") && name.endsWith(".json"),
  )) {
    manifests.push(
      JSON.parse(await readFile(join(outDir, file), "utf-8")) as ShotManifest,
    );
  }
  return manifests;
}

/** Merges the per-scenario manifests the driver wrote. */
export async function readManifestEntries(
  outDir: string,
): Promise<ShotEntry[]> {
  const entries: ShotEntry[] = [];
  for (const manifest of await readRunManifests(outDir)) {
    entries.push(...manifest.entries);
  }
  return entries;
}
