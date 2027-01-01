// Part of `shots.ts`, extracted without behavior change (uwuwu#3493).
import { mkdir, readdir, readFile, writeFile } from "node:fs/promises";
import { join } from "node:path";
import { listDescriptors } from "../shots/inventory.generated.ts";
import { presetsOfScenarios } from "../shots/selected-presets.ts";
import {
  APP_PORT,
  SERVE_MODE,
  TRAILBASE_BASE_URL,
  defaultRunDir,
  resolveCdnSource,
} from "../shots/config.ts";
import { readExamRecords, resetExamTraces } from "../shots/examiner/examine.ts";
import { runPreflight } from "../shots/preflight.ts";
import {
  documentationDir,
  dropPublishedLinksFromInventory,
  mergeFrame,
  type UploadInfo,
} from "../shots/frames.ts";
import {
  STAGE_DRIVER,
  STAGE_WEBSERVER,
  formatDuration,
  playwrightDriverCommand,
  resolveCaptureTimeout,
  watchDriver,
} from "../shots/driver-watch.ts";
import {
  end2endRoot,
  examReportCommand,
  fileFindings,
} from "./shots-part-c.ts";
import {
  repoRoot,
  headCommit,
  listCommand,
  proofCommits,
  readRunManifests,
} from "./shots-part-d.ts";
import {
  dropPublishedCommand,
  writeCaptureEntries,
  runDriver,
  foreignRunDirectory,
} from "./shots-part-e.ts";
import {
  CDN_HOST,
  CDN_BUCKET,
  CDN_ENDPOINT,
  CDN_PROFILE,
  DEFAULT_APP_BASE_URL,
  storeCommand,
  reportCaptureEntries,
  captureRefusal,
  readManifestEntries,
  uploadEntry,
  renderMarkdown,
  usage,
} from "./shots-part-f.ts";
import type { Options, ProofCommits } from "./shots";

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
