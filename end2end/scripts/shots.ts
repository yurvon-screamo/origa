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
import {
  appendFile,
  mkdir,
  readdir,
  readFile,
  writeFile,
} from "node:fs/promises";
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
import { listDescriptors } from "../shots/catalog.ts";
import {
  APP_PORT,
  SERVE_MODE,
  TRAILBASE_BASE_URL,
  resolveCdnSource,
} from "../shots/config.ts";
import { readExamRecords, resetExamTraces } from "../shots/examiner/examine.ts";
import { loadExamModel } from "../shots/examiner/model.ts";
import {
  canaryFrames,
  loadCanaryFixtures,
  registryFrame,
  renderStaticReport,
  runStaticExam,
  selectFrames,
  verifyFramePins,
  type ShardSpec,
  type StaticFrame,
} from "../shots/examiner/static.ts";
import {
  classifyTiers,
  isHardFailure,
  CHOICE_HARD_DEFAULT,
  HARD_MARGIN,
} from "../shots/examiner/tiers.ts";
import {
  collectFindings,
  collectUnanswered,
  renderIssueDraft,
  renderReport,
} from "../shots/examiner/report.ts";
import { renderIndex } from "../shots/index.ts";
import type { ShotEntry, ShotManifest } from "../shots/manifest.ts";
import { runPreflight } from "../shots/preflight.ts";
import {
  mergeEntry,
  readRegistry,
  registryDir,
  type RegistryShot,
  type UploadInfo,
} from "../shots/registry.ts";
import {
  DEFAULT_VIEWPORTS,
  VIEWPORTS,
  type ViewportTag,
} from "../shots/viewports.ts";

const run = promisify(execFile);

const end2endRoot = fileURLToPath(new URL("..", import.meta.url));
const repoRoot = fileURLToPath(new URL("../..", import.meta.url));

loadDotenv({ path: join(end2endRoot, ".env"), override: true, quiet: true });

const CDN_HOST = "https://s3.origa.uwuwu.net";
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
  /** Skip the registry update (a throwaway capture). */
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
  /** Git ref whose tracked frames are the comparison base. */
  base?: string;
  /** Store proof path, relative to the repository root. */
  proof?: string;
  /** Proof scope; full is the default for a capture against a base. */
  scope?: ProofScope;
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
    out: last("out") ?? join("/tmp/opencode/shots", label),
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
    base: last("base"),
    proof: last("proof"),
    scope: last("scope") as ProofScope | undefined,
  };
}

function parseShard(raw: string | undefined): ShardSpec | undefined {
  if (!raw) return undefined;
  const match = /^(\d+)\/(\d+)$/.exec(raw);
  if (!match) {
    throw new Error(
      `--shard must look like <index>/<total>, received: "${raw}"`,
    );
  }
  const index = Number(match[1]);
  const total = Number(match[2]);
  if (total < 1 || index < 0 || index >= total) {
    throw new Error(`--shard ${raw} is out of range`);
  }
  return { index, total };
}

function parseExamMargin(options: Options): number {
  const raw = options.examHardMargin ?? HARD_MARGIN;
  if (!Number.isFinite(raw) || raw < 0 || raw > 0.5) {
    throw new Error(
      `--hard-margin must be a number between 0 and 0.5, received: ${raw}`,
    );
  }
  return raw;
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
    "Сценарии (каждый снимается в паре desktop+mobile; --viewports сужает прогон):",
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
    return "--proof несовместим с --no-registry: proof требует реестра кадров";
  }
  return null;
}

interface ProofCommits {
  baseCommit: string;
  captureCommit: string;
}

/** Resolves both commits and refuses a proof left over from another capture. */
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

/** Writes either a proof-selected or a full registry, never both. */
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
    for (const key of result.changed) console.log(`  + ${key}`);
    return;
  }
  if (!options.registry) return;
  const directory = registryDir(repoRoot);
  for (const entry of entries) {
    await mergeEntry(directory, entry, uploads.get(entry.file));
  }
  await writeIndex(directory, await readRegistry(directory));
  console.log(`\nРеестр обновлён: ${join(repoRoot, "docs", "ui-screenshots")}`);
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
  const flagError = validateCaptureOptions(options);
  if (flagError) {
    console.error(flagError);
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
  const report = await runPreflight({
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
  const exitCode = await runDriver(
    options,
    appBaseUrl,
    cdnSource.baseUrl,
    ollamaUrl,
  );
  if (exitCode !== 0) return exitCode;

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

/**
 * The static exam of the committed registry (the CI contour).
 *
 * Selection: `--file` list (a PR diff) or the whole registry, narrowed
 * by `--shard <i>/<n>` (nightly matrix); `--canary-only` swaps the
 * registry frames for the static canary fixtures. Defaults are
 * informational (exit 0, hard findings as `::warning::`); `--hard`
 * (or `EXAMINER_HARD=1`) fails the run on hard-tier findings,
 * unanswered questions and model errors.
 */
async function examStaticCommand(options: Options): Promise<number> {
  const margin = parseExamMargin(options);
  const choiceHard =
    options.examChoiceHard ||
    process.env.EXAMINER_CHOICE_HARD === "1" ||
    CHOICE_HARD_DEFAULT;
  const hardMode = options.examHard || process.env.EXAMINER_HARD === "1";
  const timeoutMs = Number(process.env.EXAMINER_TIMEOUT_MS ?? 600_000);
  if (!Number.isFinite(timeoutMs) || timeoutMs <= 0) {
    throw new Error(
      `EXAMINER_TIMEOUT_MS must be a positive number, received: ${process.env.EXAMINER_TIMEOUT_MS}`,
    );
  }
  if (!Number.isInteger(options.concurrency) || options.concurrency < 1) {
    throw new Error(
      `--concurrency must be a positive integer, received: ${options.concurrency}`,
    );
  }

  const examModel = await loadExamModel(
    join(end2endRoot, "shots/examiner/model.json"),
  );
  const frames = await selectExamFrames(options);
  if (frames.length === 0) {
    console.error(
      "exam-static: выборка пуста — укажите --file, --shard или --canary-only",
    );
    return 1;
  }

  try {
    await verifyFramePins(frames);
  } catch (error) {
    console.error(error instanceof Error ? error.message : String(error));
    return 1;
  }

  const ollamaUrl = process.env.OLLAMA_URL ?? "http://localhost:11434";
  await mkdir(options.out, { recursive: true });
  const tracePath = join(options.out, "exam-static.jsonl");
  await writeFile(tracePath, "", "utf-8");
  let done = 0;
  const { records, skipped } = await runStaticExam(
    frames,
    {
      examModel,
      modelTag: options.examModel,
      ollamaUrl,
      timeoutMs,
      concurrency: options.concurrency,
    },
    async (record) => {
      await appendFile(tracePath, `${JSON.stringify(record)}\n`, "utf-8");
      done += 1;
      console.log(
        `  [${done}/${frames.length}] ${record.screen.scenario}/${record.screen.screen} [${record.screen.viewport}] ${record.latencyMs} мс${record.error ? ` ошибка: ${record.error}` : ""}`,
      );
    },
  );

  const tierOptions = { margin, choiceHard };
  const report = renderStaticReport(
    records,
    skipped,
    { label: options.label, modelTag: options.examModel },
    tierOptions,
  );
  const reportPath = join(options.out, "exam-report.md");
  await writeFile(reportPath, report, "utf-8");

  const tiers = classifyTiers(records, tierOptions);
  const unanswered = collectUnanswered(records);
  const totalLatencyMs = records.reduce((sum, r) => sum + r.latencyMs, 0);
  console.log(
    `\nСтатический экзамен: кадров ${records.length}, вызовов модели ${records.length}, суммарно ${totalLatencyMs} мс, жёстких ${tiers.hard.length}, мягких ${tiers.soft.length}, без ответа ${unanswered.length}, ошибок ${tiers.errors.length}, вне модели ${skipped.length} (режим: ${hardMode ? "hard" : "informational"})`,
  );
  printTierFindings(tiers, hardMode);
  console.log(`Отчёт: ${reportPath}`);

  if (!hardMode) return 0;
  return isHardFailure(tiers) ? 1 : 0;
}

/** Prints the tiered findings; informational mode annotates hard ones as warnings. */
function printTierFindings(
  tiers: ReturnType<typeof classifyTiers>,
  hardMode: boolean,
): void {
  for (const item of tiers.hard) {
    const line = `${item.scenario}/${item.screen} [${item.viewport}] ${item.questionLabel} (${item.questionId}) p=${item.pTrue === null ? "?" : item.pTrue.toFixed(3)}`;
    if (hardMode) console.error(`  ✗ ${line}`);
    else console.log(`::warning::examiner hard: ${line}`);
  }
  for (const item of tiers.soft) {
    console.log(
      `  ⚑ (мягкая) ${item.scenario}/${item.screen} [${item.viewport}] ${item.questionLabel} (${item.questionId}) p=${item.pTrue === null ? "?" : item.pTrue.toFixed(3)}`,
    );
  }
}

/** Resolves the exam-static frame selection (registry selection + canary). */
async function selectExamFrames(options: Options): Promise<StaticFrame[]> {
  const entries = await readRegistry(registryDir(repoRoot));
  const imagesDir = join(repoRoot, "docs", "ui-screenshots", "images");
  const allFrames = entries.map((entry) => registryFrame(entry, imagesDir));

  let frames: StaticFrame[];
  if (options.canaryOnly) {
    frames = [];
  } else {
    if (options.staticFiles.length > 0) {
      const known = new Set(
        allFrames.map((frame) => frame.file.split("/").at(-1)),
      );
      const unknown = options.staticFiles.filter(
        (file) => !known.has(file.split("/").at(-1)),
      );
      if (unknown.length > 0) {
        throw new Error(`Неизвестные кадры реестра: ${unknown.join(", ")}`);
      }
    }
    frames = selectFrames(allFrames, {
      files: options.staticFiles.length > 0 ? options.staticFiles : undefined,
      shard: parseShard(options.shard),
    });
  }
  if (options.canary || options.canaryOnly) {
    const fixtures = await loadCanaryFixtures(
      join(end2endRoot, "shots/examiner/canary-fixtures"),
    );
    frames = [...frames, ...canaryFrames(fixtures)];
  }
  return frames;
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

/** Regenerates the human-readable index from the registry. */
async function indexCommand(): Promise<number> {
  const directory = registryDir(repoRoot);
  const entries = await readRegistry(directory);
  await writeIndex(directory, entries);
  console.log(`Индекс обновлён: ${entries.length} записей`);
  return 0;
}

/** Regenerates the human-readable index from the registry. */
async function writeIndex(
  directory: string,
  entries: RegistryShot[],
): Promise<void> {
  const target = join(repoRoot, "docs", "ui-screenshots");
  await mkdir(target, { recursive: true });
  await writeFile(join(target, "README.md"), renderIndex(entries), "utf-8");
}

/** Runs the Playwright driver that owns the browser session. */
async function runDriver(
  options: Options,
  appBaseUrl: string,
  cdnBaseUrl: string,
  ollamaUrl: string,
): Promise<number> {
  const binary = join(
    end2endRoot,
    "node_modules",
    ".bin",
    process.platform === "win32" ? "playwright.cmd" : "playwright",
  );
  const child = spawn(
    binary,
    ["test", "--config=playwright.screenshots.config.ts", "capture.spec.ts"],
    {
      cwd: end2endRoot,
      stdio: "inherit",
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
  return await new Promise<number>((resolve) => {
    child.on("close", (code) => resolve(code ?? 1));
  });
}

/** Merges the per-scenario manifests the driver wrote. */
async function readManifestEntries(outDir: string): Promise<ShotEntry[]> {
  const files = (await readdir(outDir)).filter(
    (name) => name.startsWith("manifest.") && name.endsWith(".json"),
  );
  const entries: ShotEntry[] = [];
  for (const file of files) {
    const manifest = JSON.parse(
      await readFile(join(outDir, file), "utf-8"),
    ) as ShotManifest;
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
  npm run shots -- store --out <dir> [--run <dir>]
  npm run shots -- index
  npm run shots -- exam-static [--file <png>...] [--shard <i>/<n>] [--canary-only] [--hard]

Опции exam-static (статический экзамен закоммиченного реестра, CI-контур):
  --file <png>         кадр реестра (повторяемо или через запятую); без --file — весь реестр
  --shard <i>/<n>      шард по сценариям для матрицы ночного прогона
  --canary             добавить статическую canary-выборку (canary-fixtures)
  --canary-only        только canary-выборка (пустая PR-выборка)
  --hard               падать на жёстких находках (по умолчанию информационный режим)
  --hard-margin <n>    запас жёсткого яруса над порогами вопросов
  --choice-hard        несовпадение choice — жёсткая находка
  --concurrency <n>    параллельных вызовов модели (калибровка; CI — 1)

Опция coverage --run сверяет инвентарь с манифестами прогона: печать harness в байтах PNG против HEAD по родству и между кадрами, sha256 файла, отрицательные записи. Поле commit в манифесте информационное.
Команда store копирует PNG прогона в docs/ui-screenshots/images под стабильными именами — кадрам нужен диф в PR (разовый локальный прогон).

Правка интерфейса идёт через capture --base origin/master --proof docs/store-screenshots/proofs/issue-<задача>.json: сравниваются пиксели с базовыми кадрами, реестр и индекс обновляются только для изменившихся кадров, остальные файлы остаются байт-в-байт. Флаг --scope partial — только для PR без правки интерфейса.

Опции capture:
  --scenario <id>      сценарий из каталога (обязательно)
  --viewports <list>   desktop,mobile (по умолчанию оба)
  --locale <locale>   ru-RU или en-US (по умолчанию локаль сценария)
  --out <dir>          каталог файлов (по умолчанию /tmp/opencode/shots/<label>)
  --label <label>      метка запуска, попадает в имя объекта CDN
  --base-url <url>     другой бандл (сборка before/after на другом порту)
  --base <ref>         базовый git ref для proof-съёмки (по умолчанию нет)
  --proof <path>       proof PR: docs/store-screenshots/proofs/issue-<n>.json
  --scope <full|partial>  объём proof (по умолчанию full)
  --upload             залить в CDN и напечатать ссылки
  --no-registry        не обновлять реестр (разовый прогон)
  --examine            экзамен каждого снятого экрана локальной d3 (shots/examiner)
  --exam-model <tag>   тег модели d3 (по умолчанию d3:2b)
  --file-issues        завести ишью по находкам (требует --upload; метка ai-manual-test)

Экзамен (pre-release manual testing): снимки существующих сценариев прогоняются
через локальную decision-модель d3 (Ollama, /v1/systemone) — статичные визуальные
дефекты: вёрстка, глифы, шрифты. Тест-модель экранов — shots/examiner/model.json.
Канарка экзаменатора: npm run exam:canary (нужен живой Ollama).

Переменные окружения сценариев: SHOT_WORD — слово для «word-examples» (あさ по умолчанию),
SHOT_BASE_URL — другая сборка (before/after на другом порту). OLLAMA_URL — Ollama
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
      case "exam-static":
        return await examStaticCommand(parseOptions(rest));
      case "index":
        return await indexCommand();
      default:
        return usage();
    }
  } catch (error) {
    console.error(error instanceof Error ? error.message : String(error));
    return 1;
  }
}

process.exitCode = await main();
