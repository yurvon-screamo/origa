/**
 * The capture command: preflight, the driver run, upload, writing the
 * frames into the documentation contour (proof-selected or full, never
 * both) and the exam hook.
 */
import { mkdir } from "node:fs/promises";
import { join } from "node:path";

import { applySelectiveCapture } from "../shots/capture-selective.ts";
import { APP_PORT, SERVE_MODE, resolveCdnSource } from "../shots/config.ts";
import {
  formatDuration,
  resolveCaptureTimeout,
} from "../shots/driver-watch.ts";
import { resetExamTraces } from "../shots/examiner/examine.ts";
import {
  documentationDir,
  mergeFrame,
  type UploadInfo,
} from "../shots/frames.ts";
import { listDescriptors } from "../shots/inventory.generated.ts";
import type { ShotEntry } from "../shots/manifest.ts";
import { runPreflight } from "../shots/preflight.ts";
import { presetsOfScenarios } from "../shots/selected-presets.ts";

import { regenerateInventory } from "./gen-inventory.ts";
import { end2endRoot, repoRoot } from "./shots-env.ts";
import { examReportCommand } from "./shots-exam.ts";
import type { Options } from "./shots-options.ts";
import {
  captureRefusal,
  readManifestEntries,
  runDriver,
} from "./shots-driver.ts";
import { proofCommits, type ProofCommits } from "./shots-proof-gate.ts";
import { renderMarkdown, uploadEntry } from "./shots-upload.ts";

const DEFAULT_APP_BASE_URL = `http://localhost:${APP_PORT}`;

/** Writes either a proof-selected or a full documentation update, never both. */
async function writeCaptureEntries(
  options: Options,
  entries: ShotEntry[],
  uploads: Map<string, UploadInfo>,
  commits: ProofCommits,
): Promise<void> {
  if (options.proof && options.base) {
    const result = await applySelectiveCapture({
      repoRoot,
      baseRef: options.base,
      ...commits,
      proofPath: options.proof,
      scope: options.scope ?? "full",
      entries,
      uploadFor: (entry) => uploads.get(entry.file),
    });
    console.log(
      `\nProof: ${options.proof} — изменено кадров ${result.changed.length}, без изменений ${result.unchanged.length}`,
    );
    for (const key of result.changed) {
      console.log(
        result.restamps.includes(key)
          ? `  + ${key} (рестамп дайджеста, пиксели прежние)`
          : `  + ${key}`,
      );
    }
    // Bytes differ from the base, pixels do not (see png-pixels.ts).
    for (const line of result.noise) console.log(`  ~ ${line}`);
    // mergeFrame may have updated published links in inventory.toml;
    // the generated projection must follow in the same run, or the
    // documentation contract goes red until a manual gen-inventory.
    await regenerateInventory(false);
    return;
  }
  if (!options.registry) return;
  const docDir = documentationDir(repoRoot);
  for (const entry of entries) {
    await mergeFrame(docDir, entry, uploads.get(entry.file));
  }
  await regenerateInventory(false);
  console.log(
    `\nКадры обновлены в контуре: ${join(repoRoot, "end2end/documentation/features")}`,
  );
}

function reportCaptureEntries(
  entries: ShotEntry[],
  uploads: Map<string, UploadInfo>,
): void {
  console.log(`\nСнимки (${entries.length}):`);
  for (const entry of entries) {
    console.log(
      `  ${entry.scenario}/${entry.screen} [${entry.viewport}] ${entry.width}×${entry.height} ${entry.sha256.slice(0, 8)}`,
    );
  }
  if (uploads.size === entries.length && entries.length > 0) {
    console.log(`\n${renderMarkdown(entries, uploads)}`);
    return;
  }
  // Without an upload there is no link to paste into a pull request —
  // a markdown image with a local path would break there.
  console.log("\nЛокальные файлы (без --upload вставить в PR нельзя):");
  for (const entry of entries) console.log(`  ${entry.file}`);
}

export async function captureCommand(options: Options): Promise<number> {
  const refusal = await captureRefusal(options);
  if (refusal) {
    console.error(refusal);
    return 1;
  }
  let captureTimeoutMs: number;
  try {
    captureTimeoutMs = resolveCaptureTimeout(
      options.captureTimeout,
      process.env.SHOT_CAPTURE_TIMEOUT_MS,
    );
  } catch (error) {
    console.error(error instanceof Error ? error.message : String(error));
    return 1;
  }
  let commits: ProofCommits;
  try {
    commits = await proofCommits(options);
  } catch (error) {
    console.error(error instanceof Error ? error.message : String(error));
    return 1;
  }

  const ollamaUrl = process.env.OLLAMA_URL ?? "http://localhost:11434";
  const cdnSource = resolveCdnSource();
  const appBaseUrl =
    options.baseUrl ?? process.env.E2E_APP_BASE_URL ?? DEFAULT_APP_BASE_URL;
  const selectedPresets = presetsOfScenarios(
    listDescriptors(),
    options.scenario,
  );
  const report = await runPreflight({
    selectedPresets,
    serveMode: SERVE_MODE,
    end2endRoot,
    repoRoot,
    distDir: join(repoRoot, "origa_ui", "dist"),
    manifestPath: join(end2endRoot, "cdn-manifest.txt"),
    appBaseUrl,
    cdnSource,
    outDir: options.out,
    upload: options.upload,
    examine: options.examine,
    examModelTag: options.examModel,
    ollamaUrl,
  });

  for (const line of report.info) console.log(`  ${line}`);
  for (const line of report.warnings) console.warn(`  ! ${line}`);
  if (report.errors.length > 0) {
    for (const line of report.errors) console.error(`  ✗ ${line}`);
    return 1;
  }

  await mkdir(options.out, { recursive: true });
  if (options.examine) {
    // The trace appends while the manifest overwrites: without the
    // reset a re-run with the same label would resurrect the
    // previous run's findings in the report and in --file-issues.
    await resetExamTraces(options.out, options.scenario);
  }
  const driverStartedAt = Date.now();
  const exitCode = await runDriver(
    options,
    appBaseUrl,
    cdnSource.baseUrl,
    ollamaUrl,
    captureTimeoutMs,
  );
  if (exitCode !== 0) return exitCode;
  console.log(
    `[shots] стадия «манифест и публикация»: прошло ${formatDuration(Date.now() - driverStartedAt)}`,
  );

  const entries = await readManifestEntries(options.out);
  if (entries.length === 0) {
    console.error("Снимки не получены — манифест пуст");
    return 1;
  }
  const failed = entries.filter((entry) => entry.file === "");
  if (failed.length > 0) {
    for (const entry of failed) {
      console.error(
        `  ✗ ${entry.scenario}/${entry.screen} [${entry.viewport}]: маркер не установился — кадр не доказан`,
      );
    }
    return 1;
  }

  const uploads = new Map<string, UploadInfo>();
  if (options.upload) {
    for (const entry of entries) {
      const info = await uploadEntry(entry, options.label);
      uploads.set(entry.file, info);
    }
  }
  await writeCaptureEntries(options, entries, uploads, commits);
  reportCaptureEntries(entries, uploads);

  if (options.examine) {
    const examExit = await examReportCommand(options, uploads, entries);
    if (examExit !== 0) return examExit;
  }
  return 0;
}
