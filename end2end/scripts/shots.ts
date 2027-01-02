#!/usr/bin/env node
/**
 * The UI screenshot tool.
 *
 * One command captures the screens of a scenario, keeps the provenance and
 * (optionally) publishes the files to the CDN. Agents used to write a
 * bespoke Playwright script per pull request; this is the shared
 * replacement.
 *
 *   npm run shots -- list
 *   npm run shots -- capture --scenario home --label issue-808 [--upload]
 *
 * The CLI itself is a thin shell: it checks the environment, then hands
 * the work to the Playwright driver (`screenshots-spec/capture.spec.ts`),
 * which owns the browser session.
 */
import { execFile, execFileSync, spawn } from "node:child_process";
import { promisify } from "node:util";
import { mkdir, readdir, readFile, writeFile } from "node:fs/promises";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { config as loadDotenv } from "dotenv";

import { applySelectiveCapture } from "../shots/capture-selective.ts";
import {
  readStoreProof,
  staleProofReason,
  type ProofScope,
} from "../shots/proof.ts";
import { assertCaptureFlags } from "./shots-flags.ts";
import { localProofContext, runCoverage, runStore } from "./shots-commands.ts";
import { listDescriptors } from "../shots/inventory.generated.ts";
import { presetsOfScenarios } from "../shots/selected-presets.ts";
import {
  APP_PORT,
  SERVE_MODE,
  TRAILBASE_BASE_URL,
  defaultRunDir,
  ensureCorpusFontsLink,
  resolveCdnSource,
} from "../shots/config.ts";
import { readExamRecords, resetExamTraces } from "../shots/examiner/examine.ts";
import { examStaticCommand } from "./shots-exam-static.ts";
import { regenerateInventory } from "./gen-inventory.ts";
import {
  collectFindings,
  collectUnanswered,
  renderIssueDraft,
  renderReport,
} from "../shots/examiner/report.ts";
import {
  foreignManifestReason,
  type ShotEntry,
  type ShotManifest,
} from "../shots/manifest.ts";
import { runPreflight } from "../shots/preflight.ts";
import {
  documentationDir,
  dropPublishedLinksFromInventory,
  mergeFrame,
  type UploadInfo,
} from "../shots/frames.ts";
import {
  DEFAULT_VIEWPORTS,
  VIEWPORTS,
  type ViewportTag,
} from "../shots/viewports.ts";
import {
  STAGE_DRIVER,
  STAGE_WEBSERVER,
  formatDuration,
  playwrightDriverCommand,
  resolveCaptureTimeout,
  watchDriver,
} from "../shots/driver-watch.ts";

const run = promisify(execFile);

const end2endRoot = fileURLToPath(new URL("..", import.meta.url));
const repoRoot = fileURLToPath(new URL("../..", import.meta.url));

loadDotenv({ path: join(end2endRoot, ".env"), override: true, quiet: true });

const CDN_HOST = "https://s3.origa.jp";
const CDN_BUCKET = "origa";
const CDN_ENDPOINT = "https://t3.storage.dev";
const CDN_PROFILE = "origa-t3";
const DEFAULT_APP_BASE_URL = `http://localhost:${APP_PORT}`;

interface Options {
  scenario: string[];
  viewports: ViewportTag[];
  locale?: string;
  out: string;
  label: string;
  upload: boolean;
  baseUrl?: string;
  /** Skip writing frames into the documentation contour (a throwaway capture). */
  registry: boolean;
  /** Examine every captured screen with the local d3 decision model. */
  examine: boolean;
  /** d3 model tag the exam runs on. */
  examModel: string;
  /** File a GitHub issue per finding (requires --upload for evidence links). */
  fileIssues: boolean;
  /** Capture directory whose manifests are compared with the inventory. */
  run?: string;
  /** True even when --run carries no value. */
  runProvided: boolean;
  /** exam-static: registry PNG files to examine (empty = the whole registry). */
  staticFiles: string[];
  /** exam-static: also examine the static canary fixtures. */
  canary: boolean;
  /** exam-static: examine only the canary fixtures (an empty PR selection). */
  canaryOnly: boolean;
  /** exam-static: `<index>/<total>` scenario shard. */
  shard?: string;
  /** exam-static: fail the run on hard-tier findings (default: informational). */
  examHard: boolean;
  /** exam-static: hard-tier margin above the question thresholds. */
  examHardMargin?: number;
  /** exam-static: treat choice mismatches as hard findings. */
  examChoiceHard: boolean;
  /** exam-static: bounded concurrency (local calibration; CI stays sequential). */
  concurrency: number;
  /** exam-static: an empty selection is a passing no-op (matrix shards). */
  allowEmpty: boolean;
  /** Git ref whose tracked frames are the comparison base. */
  base?: string;
  /** Store proof path, relative to the repository root. */
  proof?: string;
  /** Proof scope; full is the default for a capture against a base. */
  scope?: ProofScope;
  /** drop-published: frame keys whose published links are dropped. */
  frames: string[];
  /** capture: absolute driver budget override, milliseconds (raw). */
  captureTimeout?: string;
}

/** Parses `--key value`, `--key=value` and boolean flags. */
function parseOptions(argv: string[]): Options {
  assertCaptureFlags(argv, process.argv[2]);
  // A flag may be repeated: `--scenario a --scenario b` means both.
  const values = new Map<string, string[]>();
  const flags = new Set<string>();
  for (let index = 0; index < argv.length; index++) {
    const argument = argv[index];
    if (!argument.startsWith("--")) continue;
    const [key, inline] = argument.slice(2).split("=");
    const value =
      inline ?? (argv[index + 1]?.startsWith("--") ? undefined : argv[++index]);
    if (value === undefined) {
      flags.add(key);
      continue;
    }
    values.set(key, [...(values.get(key) ?? []), value]);
  }

  const last = (key: string): string | undefined => values.get(key)?.at(-1);
  const all = (key: string): string[] => values.get(key) ?? [];

  const scenario = all("scenario")
    .flatMap((value) => value.split(","))
    .map((value) => value.trim())
    .filter(Boolean);
  const requestedViewports = all("viewports")
    .flatMap((value) => value.split(","))
    .map((value) => value.trim())
    .filter(Boolean) as ViewportTag[];
  for (const viewport of requestedViewports) {
    if (!(viewport in VIEWPORTS)) {
      throw new Error(
        `Unknown viewport "${viewport}". Known: ${Object.keys(VIEWPORTS).join(", ")}`,
      );
    }
  }
  const label =
    last("label") ?? `shots-${new Date().toISOString().replace(/[:.]/g, "-")}`;
  if (!/^[A-Za-z0-9._-]+$/.test(label)) {
    // The label becomes a directory name and a part of the S3 key.
    throw new Error(
      `Invalid label "${label}" — only letters, digits, dot, underscore and dash are allowed`,
    );
  }

  return {
    scenario,
    viewports:
      requestedViewports.length > 0 ? requestedViewports : DEFAULT_VIEWPORTS,
    locale: last("locale"),
    out: last("out") ?? defaultRunDir(label),
    label,
    upload: flags.has("upload"),
    baseUrl: last("base-url"),
    registry: !flags.has("no-registry"),
    examine: flags.has("examine"),
    examModel: last("exam-model") ?? process.env.OLLAMA_MODEL ?? "d3:2b",
    fileIssues: flags.has("file-issues"),
    run: last("run"),
    runProvided: flags.has("run") || values.has("run"),
    staticFiles: all("file")
      .flatMap((value) => value.split(","))
      .map((value) => value.trim())
      .filter(Boolean),
    canary: flags.has("canary"),
    canaryOnly: flags.has("canary-only"),
    shard: last("shard"),
    examHard: flags.has("hard"),
    examHardMargin: last("hard-margin")
      ? Number(last("hard-margin"))
      : undefined,
    examChoiceHard: flags.has("choice-hard"),
    concurrency: last("concurrency") ? Number(last("concurrency")) : 1,
    allowEmpty: flags.has("allow-empty"),
    base: last("base"),
    proof: last("proof"),
    scope: last("scope") as ProofScope | undefined,
    frames: all("frame")
      .flatMap((value) => value.split(","))
      .map((value) => value.trim())
      .filter(Boolean),
    captureTimeout: last("capture-timeout-ms"),
  };
}

function headCommit(): string {
  try {
    return execFileSync("git", ["rev-parse", "HEAD"], {
      cwd: repoRoot,
      encoding: "utf-8",
    }).trim();
  } catch {
    return "unknown";
  }
}

function listCommand(): number {
  console.log(
    "Сценарии (каждый по умолчанию снимается в паре desktop+mobile; mobile-short снимается только явным --viewports mobile-short для строк инвентаря с этим тегом; --viewports сужает прогон):",
  );
  for (const descriptor of listDescriptors()) {
    console.log(
      `  ${descriptor.id.padEnd(20)} ${descriptor.title} — ${descriptor.route}`,
    );
  }
  return 0;
}

async function coverageCommand(options: Options): Promise<number> {
  if (options.runProvided && !options.run) {
    throw new Error("coverage --run needs a directory");
  }
  return await runCoverage(
    options,
    readManifestEntries,
    options.run ? localProofContext(options.run) : undefined,
  );
}

async function storeCommand(options: Options): Promise<number> {
  return await runStore(options, readManifestEntries);
}

/**
 * The proof prologue (uwuwu#2555): drops the stale published links of the
 * named frames BEFORE the proof anchor, so the proof round itself leaves
 * the inventory untouched. Commit inventory.toml with the regenerated
 * projection, then run the proof capture.
 */
async function dropPublishedCommand(options: Options): Promise<number> {
  if (options.frames.length === 0) {
    throw new Error(
      "drop-published требует --frame <ключ>[,<ключ>...]: ключи кадров, чьи published-ссылки снимаются до якоря proof",
    );
  }
  const dropped = await dropPublishedLinksFromInventory(
    documentationDir(repoRoot),
    options.frames,
  );
  await regenerateInventory(false);
  for (const key of dropped) {
    console.log(`Снята published-ссылка: ${key}`);
  }
  console.log(
    "Зафиксируйте inventory.toml вместе с inventory.generated.ts до proof-раунда.",
  );
  return 0;
}

function validateCaptureOptions(options: Options): string | null {
  const known = new Set(listDescriptors().map((descriptor) => descriptor.id));
  const unknown = options.scenario.filter((id) => !known.has(id));
  if (options.scenario.length === 0) {
    return "Укажите сценарий: --scenario <id>[,<id>]";
  }
  if (unknown.length > 0) {
    return `Неизвестные сценарии: ${unknown.join(", ")}. Известные: ${[...known].join(", ")}`;
  }
  if (options.fileIssues && !options.upload) {
    return "--file-issues требует --upload: ишью нужна публичная ссылка на скрин из CDN";
  }
  if (options.proof && !options.base) {
    return "--proof требует --base: proof сравнивает кадры с базовым ref";
  }
  if (options.base && !options.proof) {
    return "--base требует --proof: сравнение без proof не пишется в PR";
  }
  if (options.scope && !options.proof) {
    return "--scope требует --proof";
  }
  if (
    options.scope &&
    options.scope !== "full" &&
    options.scope !== "partial"
  ) {
    return "--scope принимает full или partial";
  }
  if (
    options.proof &&
    !/^docs\/store-screenshots\/proofs\/issue-\d+(?:-\d+)?\.json$/.test(
      options.proof,
    )
  ) {
    return "--proof должен быть docs/store-screenshots/proofs/issue-<номер задачи>[-<n>].json";
  }
  if (options.proof && !options.registry) {
    return "--proof несовместим с --no-registry: proof пишет кадры в документационный контур";
  }
  return null;
}

interface ProofCommits {
  baseCommit: string;
  captureCommit: string;
}

/** Resolves both commits; a leftover proof refuses only on scope (per-frame verdicts replace per base). */
async function proofCommits(options: Options): Promise<ProofCommits> {
  let baseCommit = "";
  if (options.base) {
    try {
      baseCommit = execFileSync(
        "git",
        ["-C", repoRoot, "rev-parse", "--verify", options.base],
        { encoding: "utf-8" },
      ).trim();
    } catch {
      throw new Error(`--base: неизвестный ref ${options.base}`);
    }
  }
  const captureCommit = headCommit();
  if (options.base && !/^[0-9a-f]{40}$/.test(baseCommit)) {
    throw new Error(`--base: не удалось получить коммит ref ${options.base}`);
  }
  if (options.proof && !/^[0-9a-f]{40}$/.test(captureCommit)) {
    throw new Error("--proof требует чекаута с известным HEAD");
  }
  if (options.proof) {
    const previous = await readStoreProof(join(repoRoot, options.proof));
    const reason = staleProofReason(
      previous,
      captureCommit,
      baseCommit,
      options.scope ?? "full",
    );
    if (reason) {
      throw new Error(
        `Proof ${options.proof} ${reason}. ` +
          "Delete the old proof file before recapturing.",
      );
    }
  }
  return { baseCommit, captureCommit };
}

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

async function captureCommand(options: Options): Promise<number> {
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
  // Root font fix (uwuwu#3589): serve the dist-staged fonts through a
  // fontless capture corpus instead of 404ing every @font-face.
  if (
    ensureCorpusFontsLink(
      cdnSource.cacheDir,
      join(repoRoot, "origa_ui", "dist", "public", "fonts"),
    )
  ) {
    console.log("  шрифты в корпус захвата: симлинк на dist/public/fonts");
  }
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

/** Renders the exam report, prints the summary and files issues when asked. */
async function examReportCommand(
  options: Options,
  uploads: Map<string, UploadInfo>,
  entries: ShotEntry[],
): Promise<number> {
  const records = await readExamRecords(options.out);
  if (records.length === 0) {
    console.error(
      "Экзамен включён, но трейс пуст — ни один снятый экран не входит в тест-модель (shots/examiner/model.json)",
    );
    return 1;
  }
  // A typo in a model.json key silently skips a screen; showing the
  // coverage makes the skip visible without failing the run.
  const skipped = entries.length - records.length;
  if (skipped > 0) {
    console.warn(
      `  ! ${skipped} снимок(ков) вне тест-модели — не экзаменованы (см. shots/examiner/model.json)`,
    );
  }
  const markdown = renderReport(records, {
    label: options.label,
    modelTag: options.examModel,
  });
  const reportPath = join(options.out, "exam-report.md");
  await writeFile(reportPath, markdown, "utf-8");

  const findings = collectFindings(records);
  const errors = records.filter((record) => record.error !== null);
  const unanswered = collectUnanswered(records);
  const overflow = records.filter((record) => record.contextOverflow);
  console.log(
    `\nЭкзамен: экранов ${records.length}, находок ${findings.length}, ошибок ${errors.length}, вопросов без ответа ${unanswered.length}`,
  );
  for (const finding of findings) {
    console.log(
      `  ⚑ ${finding.scenario}/${finding.screen} [${finding.viewport}] ${finding.questionLabel} (p=${finding.pTrue.toFixed(3)})`,
    );
  }
  for (const item of unanswered) {
    console.error(
      `  ✗ ${item.scenario}/${item.screen} [${item.viewport}]: модель не ответила на «${item.questionLabel}»`,
    );
  }
  for (const record of errors) {
    console.error(
      `  ✗ экзамен ${record.screen.scenario}/${record.screen.screen} упал: ${record.error}`,
    );
  }
  if (overflow.length > 0) {
    console.warn(
      `  ! ${overflow.length} экран(ов) близки к лимиту контекста модели — см. отчёт`,
    );
  }
  console.log(`Отчёт: ${reportPath}`);

  if (options.fileIssues) {
    const filed = await fileFindings(findings, uploads, options.label);
    console.log(
      `Ишью: создано ${filed.created}, пропущено как дубли ${filed.skipped}`,
    );
  }

  // Model errors and unanswered questions are tool failures, not
  // defects — fail the run loudly (the captures survive).
  return errors.length > 0 || unanswered.length > 0 ? 1 : 0;
}

interface FiledCount {
  created: number;
  skipped: number;
}

/** Files one issue per finding unless its fingerprint is already open. */
async function fileFindings(
  findings: ReturnType<typeof collectFindings>,
  uploads: Map<string, UploadInfo>,
  label: string,
): Promise<FiledCount> {
  let open: Set<string>;
  try {
    const { stdout } = await run(
      "gh",
      [
        "issue",
        "list",
        "--state",
        "open",
        "--label",
        "ai-manual-test",
        "--json",
        "body",
        "--limit",
        "500",
      ],
      { timeout: 30_000 },
    );
    open = new Set(
      [...stdout.matchAll(/fingerprint: ([0-9a-f]{16})/g)].map(
        (match) => match[1],
      ),
    );
  } catch (error) {
    throw new Error(
      `gh недоступен — нельзя проверить открытые ишью: ${error instanceof Error ? error.message : String(error)}`,
      { cause: error },
    );
  }

  const result: FiledCount = { created: 0, skipped: 0 };
  for (const finding of findings) {
    if (open.has(finding.fingerprint)) {
      result.skipped += 1;
      continue;
    }
    const evidence = uploads.get(finding.imageFile);
    if (!evidence) {
      throw new Error(
        `нет загруженного евиденса для ${finding.imageFile} — ишью без скрина не создаём`,
      );
    }
    const draft = renderIssueDraft(finding, evidence.url, label);
    await run(
      "gh",
      [
        "issue",
        "create",
        "--title",
        draft.title,
        "--body",
        draft.body,
        "--label",
        "ai-manual-test",
      ],
      { timeout: 30_000 },
    );
    result.created += 1;
  }
  return result;
}

/**
 * Runs the Playwright driver that owns the browser session.
 *
 * The watch (shots/driver-watch.ts, uwuwu#2556) owns the driver's
 * stdout/stderr (stdin stays inherit), announces stages and heartbeats,
 * and enforces the absolute capture budget on the driver's own process
 * tree only. The spawn is detached on POSIX so the tree has one group
 * to kill; Windows kills the pid tree via taskkill.
 */
async function runDriver(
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
async function captureRefusal(options: Options): Promise<string | null> {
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
async function readManifestEntries(outDir: string): Promise<ShotEntry[]> {
  const entries: ShotEntry[] = [];
  for (const manifest of await readRunManifests(outDir)) {
    entries.push(...manifest.entries);
  }
  return entries;
}

/**
 * Publishes a capture under a content-addressed key.
 *
 * The key carries the hash of the file: the same content keeps the same
 * URL, a changed capture gets a new one — an edge cache can never serve
 * a picture of an earlier build.
 */
async function uploadEntry(
  entry: ShotEntry,
  label: string,
): Promise<UploadInfo> {
  const key = `pr-screenshots/${label}/${entry.scenario}--${entry.screen}--${entry.viewport}-${entry.sha256.slice(0, 8)}.png`;
  await run(
    "aws",
    [
      "s3",
      "cp",
      entry.file,
      `s3://${CDN_BUCKET}/${key}`,
      "--profile",
      CDN_PROFILE,
      "--endpoint-url",
      CDN_ENDPOINT,
      "--cache-control",
      "public,max-age=31536000,immutable",
      "--content-type",
      "image/png",
    ],
    { timeout: 120_000 },
  );
  return {
    url: `${CDN_HOST}/${key}`,
    sha256: entry.sha256,
    uploadedAt: new Date().toISOString(),
  };
}

/** The markdown block for a pull request body. */
function renderMarkdown(
  entries: ShotEntry[],
  uploads: Map<string, UploadInfo>,
): string {
  return entries
    .map((entry) => {
      const label = `${entry.scenario}/${entry.screen} (${entry.viewport})`;
      const target = uploads.get(entry.file)?.url ?? entry.file;
      return `![${label}](${target})`;
    })
    .join("\n");
}

function usage(): number {
  console.log(`Инструмент UI-скриншотов.

  npm run shots -- list
  npm run shots -- coverage [--run <outDir>]
  npm run shots -- capture --scenario <id>[,<id>] [options]
  npm run shots -- store --out <dir> [--run <dir>]   # deprecated: разовый локальный прогон, не для гейт-PR
  npm run shots -- exam-static [--file <png>...] [--shard <i>/<n>] [--canary-only] [--hard]
  npm run shots -- gen-inventory   # перегенерировать inventory.generated.ts из inventory.toml
  npm run shots -- drop-published --frame <key>[,<key>...]   # пролог proof: снять published-ссылки до якоря, затем коммит inventory+проекции

Опции exam-static (статический экзамен закоммиченного документационного контура, CI-контур):
  --file <png>         кадр контура (повторяемо или через запятую); без --file — весь контур
  --shard <i>/<n>      шард по сценариям для матрицы ночного прогона
  --canary             добавить статическую canary-выборку (canary-fixtures)
  --canary-only        только canary-выборка (пустая PR-выборка)
  --hard               падать на жёстких находках (по умолчанию информационный режим)
  --hard-margin <n>    запас жёсткого яруса над порогами вопросов
  --choice-hard        несовпадение choice — жёсткая находка
  --concurrency <n>    параллельных вызовов модели (калибровка; CI — 1)
  --allow-empty        пустая выборка — успешный no-op (матричные шарды)

Опция coverage --run сверяет инвентарь с манифестами прогона: печать harness в байтах PNG против HEAD по родству и между кадрами, sha256 файла, отрицательные записи. Поле commit в манифесте информационное.
Команда store (deprecated) копирует PNG прогона в end2end/documentation/features/<фича>/screenshots под стабильными именами — кадрам нужен диф в PR (разовый локальный прогон); штатный путь правки интерфейса — capture --base/--proof ниже.

Правка интерфейса идёт через capture --base origin/master --proof docs/store-screenshots/proofs/issue-<задача>.json: сравниваются пиксели с базовыми кадрами, кадры документационного контура обновляются только для изменившихся кадров, остальные файлы остаются байт-в-байт. Флаг --scope partial — только для PR без правки интерфейса.

Опции capture:
  --scenario <id>      сценарий из инвентаря (обязательно)
  --viewports <list>   desktop,mobile (по умолчанию оба); mobile-short — короткий экран 390x400 для строк инвентаря с этим тегом
  --locale <locale>   ru-RU или en-US (по умолчанию локаль сценария)
  --out <dir>          каталог файлов (по умолчанию /tmp/opencode/shots/<checkout-slug>/<label>)
  --label <label>      метка запуска, попадает в имя объекта CDN
  --base-url <url>     другой бандл (сборка before/after на другом порту)
  --base <ref>         базовый git ref для proof-съёмки (по умолчанию нет)
  --proof <path>       proof PR: docs/store-screenshots/proofs/issue-<n>.json
  --scope <full|partial>  объём proof (по умолчанию full)
  --upload             залить в CDN и напечатать ссылки
  --no-registry        не писать кадры в документационный контур (разовый прогон)
  --examine            экзамен каждого снятого экрана локальной d3 (shots/examiner)
  --exam-model <tag>   тег модели d3 (по умолчанию d3:2b)
  --file-issues        завести ишью по находкам (требует --upload; метка ai-manual-test)
  --capture-timeout-ms бюджет драйвера захвата, ms (env SHOT_CAPTURE_TIMEOUT_MS; по умолчанию APP_SERVER_TIMEOUT + 15 мин; сторож убивает только дерево драйвера)

Экзамен (pre-release manual testing): снимки существующих сценариев прогоняются
через локальную decision-модель d3 (Ollama, /v1/systemone) — статичные визуальные
дефекты: вёрстка, глифы, шрифты. Тест-модель экранов — shots/examiner/model.json.
Канарка экзаменатора: npm run exam:canary (нужен живой Ollama).

Переменные окружения сценариев: SHOT_WORD — слово для «word-examples» (あさ по умолчанию),
SHOT_BASE_URL — другая сборка (before/after на другом порту). SHOT_CAPTURE_TIMEOUT_MS —
бюджет драйвера захвата в ms (флаг --capture-timeout-ms важнее). OLLAMA_URL — Ollama
для --examine (по умолчанию http://localhost:11434).`);
  return 1;
}

async function main(): Promise<number> {
  const [command, ...rest] = process.argv.slice(2);
  try {
    switch (command) {
      case "list":
        return listCommand();
      case "coverage":
        return await coverageCommand(parseOptions(rest));
      case "store":
        return await storeCommand(parseOptions(rest));
      case "capture":
        return await captureCommand(parseOptions(rest));
      case "drop-published":
        return await dropPublishedCommand(parseOptions(rest));
      case "gen-inventory":
        await regenerateInventory(false);
        console.log("inventory.generated.ts перегенерирован из inventory.toml");
        return 0;
      case "exam-static":
        return await examStaticCommand(parseOptions(rest), {
          end2endRoot,
          repoRoot,
        });
      default:
        return usage();
    }
  } catch (error) {
    console.error(error instanceof Error ? error.message : String(error));
    return 1;
  }
}

process.exitCode = await main();
