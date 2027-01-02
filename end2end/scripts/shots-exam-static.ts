import { appendFile, mkdir, writeFile } from "node:fs/promises";
import { basename, join } from "node:path";

import {
  canaryFileNames,
  canaryFrames,
  checkCanaryExpectations,
  loadCanaryFixtures,
  type CanaryFixture,
} from "../shots/examiner/static-canary.ts";
import {
  registryFrame,
  selectFrames,
  verifyFramePins,
  type ShardSpec,
  type StaticFrame,
} from "../shots/examiner/static-frames.ts";
import { renderStaticReport } from "../shots/examiner/static-report.ts";
import { runStaticExam } from "../shots/examiner/static.ts";
import { loadExamModel } from "../shots/examiner/model.ts";
import { collectUnanswered } from "../shots/examiner/report.ts";
import {
  classifyTiers,
  isHardFailure,
  CHOICE_HARD_DEFAULT,
  HARD_MARGIN,
  type TierResult,
} from "../shots/examiner/tiers.ts";
import { documentationDir, readFrames } from "../shots/frames.ts";

/**
 * The `exam-static` command: static exam of the committed documentation frames
 * (local/manual contour since 2026-12-17 — removed from CI, uwuwu#2647).
 * Split out of `scripts/shots.ts` so the CLI shell
 * stays thin (task #2097 review round 1).
 *
 * Selection: `--file` list (an explicit frame selection) or the whole registry, narrowed
 * by `--shard <i>/<n>`; `--canary-only` swaps the registry frames for
 * the static canary fixtures. Exit semantics:
 *
 * - canary expectations (when fixtures ran): any violated manifest
 *   expectation fails the run in every mode — the fallback exists to
 *   prove «still catches defects»;
 * - tier predicate (registry frames only; canary records are excluded
 *   so a working canary cannot fail a registry run): hard findings,
 *   unanswered questions and model errors fail only in hard mode
 *   (`--hard` or `EXAMINER_HARD=1`); informational mode warns.
 */

/** The exam-static slice of the CLI options (structural subset). */
export interface ExamStaticOptions {
  readonly out: string;
  readonly label: string;
  readonly examModel: string;
  readonly staticFiles: readonly string[];
  readonly canary: boolean;
  readonly canaryOnly: boolean;
  readonly shard?: string;
  readonly examHard: boolean;
  readonly examHardMargin?: number;
  readonly examChoiceHard: boolean;
  readonly concurrency: number;
  readonly allowEmpty: boolean;
}

export interface ExamStaticContext {
  readonly end2endRoot: string;
  readonly repoRoot: string;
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

function parseExamMargin(options: ExamStaticOptions): number {
  const raw = options.examHardMargin ?? HARD_MARGIN;
  if (!Number.isFinite(raw) || raw < 0 || raw > 0.5) {
    throw new Error(
      `--hard-margin must be a number between 0 and 0.5, received: ${raw}`,
    );
  }
  return raw;
}

/** Resolves the frame selection plus the loaded canary fixtures (if any). */
async function selectExamFrames(
  options: ExamStaticOptions,
  ctx: ExamStaticContext,
): Promise<{
  frames: StaticFrame[];
  fixtures: readonly CanaryFixture[];
}> {
  const docDir = documentationDir(ctx.repoRoot);
  const entries = await readFrames(docDir);
  const allFrames = entries.map((entry) => registryFrame(entry, docDir));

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
        throw new Error(
          `Неизвестные кадры документационного контура: ${unknown.join(", ")}`,
        );
      }
    }
    frames = selectFrames(allFrames, {
      files: options.staticFiles.length > 0 ? options.staticFiles : undefined,
      shard: parseShard(options.shard),
    });
  }
  let fixtures: readonly CanaryFixture[] = [];
  if (options.canary || options.canaryOnly) {
    fixtures = await loadCanaryFixtures(
      join(ctx.end2endRoot, "shots/examiner/canary-fixtures"),
    );
    const fixtureFrames = canaryFrames(fixtures);
    // A sharded canary-only run examines the fixtures of its own
    // shard only (the other shards pass via --allow-empty).
    frames = [
      ...frames,
      ...(options.canaryOnly
        ? selectFrames(fixtureFrames, { shard: parseShard(options.shard) })
        : fixtureFrames),
    ];
  }
  return { frames, fixtures };
}

/** Prints the tiered findings; informational mode annotates hard ones as warnings. */
function printTierFindings(tiers: TierResult, hardMode: boolean): void {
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

export async function examStaticCommand(
  options: ExamStaticOptions,
  ctx: ExamStaticContext,
): Promise<number> {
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
    join(ctx.end2endRoot, "shots/examiner/model.json"),
  );
  const { frames, fixtures } = await selectExamFrames(options, ctx);
  if (frames.length === 0 && !options.allowEmpty) {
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
  // Canary records prove sensitivity by expectation, not by tier: a
  // working overlap fixture must not paint the job red, and a dead
  // one must not pass silently. The report counters follow the same
  // split (canary records excluded from tier classification).
  const ranNames = new Set(frames.map((frame) => basename(frame.file)));
  const ranFixtures = fixtures.filter((fixture) =>
    ranNames.has(basename(fixture.file)),
  );
  const canaryNames = canaryFileNames(ranFixtures);
  const tierRecords = records.filter(
    (record) => !canaryNames.has(basename(record.screen.file)),
  );
  const report = renderStaticReport({
    records,
    skipped,
    meta: { label: options.label, modelTag: options.examModel },
    tierOptions,
    tierClassRecords: tierRecords,
  });
  const reportPath = join(options.out, "exam-report.md");
  await writeFile(reportPath, report, "utf-8");
  const tiers = classifyTiers(tierRecords, tierOptions);
  const canaryFailures =
    ranFixtures.length > 0 ? checkCanaryExpectations(ranFixtures, records) : [];
  const unanswered = collectUnanswered(tierRecords);
  const totalLatencyMs = records.reduce((sum, r) => sum + r.latencyMs, 0);
  console.log(
    `\nСтатический экзамен: кадров ${records.length}, вызовов модели ${records.length}, суммарно ${totalLatencyMs} мс, жёстких ${tiers.hard.length}, мягких ${tiers.soft.length}, без ответа ${unanswered.length}, ошибок ${tiers.errors.length}, вне модели ${skipped.length} (режим: ${hardMode ? "hard" : "informational"})`,
  );
  printTierFindings(tiers, hardMode);
  for (const failure of canaryFailures) {
    console.error(
      `  ✗ canary ${failure.fixtureId} (${basename(failure.file)}): ожидалось ${failure.expected}, получено: ${failure.actual}`,
    );
  }
  if (ranFixtures.length > 0 && canaryFailures.length === 0) {
    console.log(
      `  ✓ canary: ${ranFixtures.length} фикстур(ы) соответствуют ожиданиям манифеста`,
    );
  }
  console.log(`Отчёт: ${reportPath}`);

  if (canaryFailures.length > 0) return 1;
  if (!hardMode) return 0;
  return isHardFailure(tiers) ? 1 : 0;
}
