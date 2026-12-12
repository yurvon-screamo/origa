import { readFile } from "node:fs/promises";
import { basename, join } from "node:path";

import {
  askD3,
  type QuestionSpec,
} from "./d3.ts";
import {
  checklistFingerprint,
  isContextOverflow,
  mapVerdicts,
  withRetry,
  DEFAULT_NUM_CTX,
  type ExamRecord,
} from "./examine.ts";
import { sha256Hex } from "../manifest.ts";
import {
  questionsForScreen,
  type ExamModel,
  type ScreenExamPlan,
} from "./model.ts";
import type { ExamQuestion } from "./questions.ts";
import type { RegistryShot } from "../registry.ts";
import { collectUnanswered } from "./report.ts";
import { classifyTiers, type TierOptions } from "./tiers.ts";

/**
 * The static examiner: examines the committed registry frames
 * (`docs/ui-screenshots/`) without a live page — the CI contour.
 *
 * It reuses the live examiner's contracts (`questionsForScreen`,
 * `askD3`, `mapVerdicts`) and produces the same `ExamRecord` shape,
 * so the report tooling reads both modes. The state sent to the model
 * carries route/locale/viewport from the registry entry instead of a
 * DOM snapshot: the registry PNG is the artifact under drift, and the
 * DOM of the capturing run no longer exists.
 *
 * A frame whose bytes do not match the pinned sha256 of its registry
 * entry is a loud refusal (`assertPngPin`), never a silent skip: the
 * pin is what binds the verdict to the committed bytes.
 */

/** One frame to examine statically (registry entry or canary fixture). */
export interface StaticFrame {
  readonly scenario: string;
  readonly screen: string;
  readonly viewport: string;
  readonly locale: string;
  readonly route: string;
  /** Absolute path of the PNG on disk. */
  readonly file: string;
  /** Expected sha256 of the PNG bytes (the pin). */
  readonly sha256: string;
  readonly width: number;
  readonly height: number;
  readonly fullPage: boolean;
}

/** PNG path of a registry entry inside `docs/ui-screenshots/images`. */
export function registryImagePath(
  entry: Pick<RegistryShot, "scenario" | "screen" | "viewport" | "locale">,
  imagesDir: string,
): string {
  return join(
    imagesDir,
    `${entry.scenario}--${entry.screen}--${entry.viewport}--${entry.locale}.png`,
  );
}

/** Converts a registry entry to a static frame. */
export function registryFrame(
  entry: RegistryShot,
  imagesDir: string,
): StaticFrame {
  return {
    scenario: entry.scenario,
    screen: entry.screen,
    viewport: entry.viewport,
    locale: entry.locale,
    route: entry.route,
    file: registryImagePath(entry, imagesDir),
    sha256: entry.sha256,
    width: entry.width,
    height: entry.height,
    fullPage: entry.fullPage,
  };
}

export interface ShardSpec {
  readonly index: number;
  readonly total: number;
}

/**
 * Selects frames for one run.
 *
 * `files` (PNG paths or basenames, as a CI diff produces) wins over
 * the shard filter. The shard filter groups by scenario — the sorted
 * scenario list is dealt round-robin — so a shard's frames stay
 * grouped by scenario and the partition is stable across runs.
 */
export function selectFrames(
  frames: readonly StaticFrame[],
  options: { readonly files?: readonly string[]; readonly shard?: ShardSpec } = {},
): StaticFrame[] {
  let selected = [...frames];
  if (options.files && options.files.length > 0) {
    const wanted = new Set(options.files.map((file) => basename(file)));
    selected = selected.filter((frame) => wanted.has(basename(frame.file)));
  } else if (options.shard && options.shard.total > 1) {
    const scenarios = [...new Set(selected.map((frame) => frame.scenario))].sort();
    const mine = new Set(
      scenarios.filter((_, index) => index % options.shard!.total === options.shard!.index),
    );
    selected = selected.filter((frame) => mine.has(frame.scenario));
  }
  return selected.sort(
    (left, right) =>
      left.scenario.localeCompare(right.scenario) ||
      left.screen.localeCompare(right.screen) ||
      left.viewport.localeCompare(right.viewport),
  );
}

/** Throws when the PNG bytes do not match the pinned sha256. */
export function assertPngPin(frame: StaticFrame, data: Buffer): void {
  const actual = sha256Hex(data);
  if (actual !== frame.sha256) {
    throw new Error(
      `sha256 mismatch for ${frame.scenario}/${frame.screen} [${frame.viewport}]: ` +
        `registry pins ${frame.sha256}, file ${frame.file} hashes to ${actual}`,
    );
  }
}

/** Verifies the pin of every frame up front — a mismatch aborts before any model call. */
export async function verifyFramePins(
  frames: readonly StaticFrame[],
): Promise<void> {
  for (const frame of frames) {
    assertPngPin(frame, await readFile(frame.file));
  }
}

/** The model state of a static frame: registry facts, no DOM. */
export function staticState(frame: StaticFrame): string {
  return (
    "You are examining a screenshot of Origa, a Japanese-language learning web app.\n" +
    "The interface language is Russian; Japanese text (kanji and kana) is content, not a defect.\n" +
    "Brand fonts: Cormorant Garamond (serif) for headings and DM Mono for interface text — " +
    "plain sans-serif body text indicates a font-loading defect.\n" +
    `Route: ${frame.route}\nLocale: ${frame.locale}\nViewport: ${frame.viewport}\n`
  );
}

function questionSpecs(
  questions: readonly ExamQuestion[],
): Map<string, QuestionSpec> {
  return new Map(
    questions.map((question) => [
      question.id,
      question.kind === "noul"
        ? {
            kind: "noul" as const,
            instructions: question.instructions,
            criteria: question.criteria,
          }
        : {
            kind: "choice" as const,
            instructions: question.instructions,
            criteria: question.options,
          },
    ]),
  );
}

export interface StaticExamOptions {
  readonly examModel: ExamModel;
  readonly modelTag: string;
  readonly ollamaUrl: string;
  readonly numCtx?: number;
  /** CPU runners answer slower than a local GPU: the static mode budgets generously. */
  readonly timeoutMs?: number;
  /** Injectable for unit tests; defaults to the real d3 client. */
  readonly askD3Impl?: typeof askD3;
  /** Overrides the model plan (calibration negative controls). */
  readonly planOverride?: ScreenExamPlan;
}

/**
 * Examines one static frame. `null` when the screen is not in the test
 * model (an explicit skip, counted by the caller). Never throws for a
 * model failure — the error lands in `record.error`, like the live path.
 */
export async function examStaticFrame(
  frame: StaticFrame,
  options: StaticExamOptions,
): Promise<ExamRecord | null> {
  const plan =
    options.planOverride ??
    questionsForScreen(options.examModel, frame.scenario, frame.screen);
  if (!plan) return null;
  const numCtx = options.numCtx ?? DEFAULT_NUM_CTX;
  const ask = options.askD3Impl ?? askD3;
  const startedAt = Date.now();
  const base = {
    capturedAt: new Date().toISOString(),
    screen: {
      scenario: frame.scenario,
      screen: frame.screen,
      viewport: frame.viewport,
      locale: frame.locale,
      route: frame.route,
      file: frame.file,
      sha256: frame.sha256,
      width: frame.width,
      height: frame.height,
      fullPage: frame.fullPage,
    },
    examiner: {
      model: options.modelTag,
      checklist: checklistFingerprint(),
      numCtx,
      threshold: plan.threshold,
    },
  };
  try {
    const data = await readFile(frame.file);
    assertPngPin(frame, data);
    const result = await withRetry(() =>
      ask({
        ollamaUrl: options.ollamaUrl,
        model: options.modelTag,
        state: staticState(frame),
        images: [data.toString("base64")],
        questions: questionSpecs(plan.questions),
        numCtx,
        timeoutMs: options.timeoutMs,
      }),
    );
    return {
      ...base,
      dom: { chars: 0, nodes: 0, truncatedNodes: 0 },
      usage: result.usage,
      latencyMs: Date.now() - startedAt,
      verdicts: mapVerdicts(plan.questions, result.answers, plan.expect),
      contextOverflow: isContextOverflow(result.usage, numCtx),
      error: null,
    };
  } catch (error) {
    return {
      ...base,
      dom: { chars: 0, nodes: 0, truncatedNodes: 0 },
      usage: null,
      latencyMs: Date.now() - startedAt,
      verdicts: [],
      contextOverflow: false,
      error: error instanceof Error ? error.message : String(error),
    };
  }
}

export interface StaticRunResult {
  readonly records: readonly ExamRecord[];
  /** Frames absent from the test model — skipped, counted, never silent. */
  readonly skipped: readonly StaticFrame[];
}

/**
 * Examines frames sequentially (or with bounded concurrency for local
 * calibration; CI runs one runner per shard and stays sequential).
 * Records come back in input order regardless of completion order.
 */
export async function runStaticExam(
  frames: readonly StaticFrame[],
  options: StaticExamOptions & { readonly concurrency?: number },
  onRecord?: (record: ExamRecord, frame: StaticFrame) => void,
): Promise<StaticRunResult> {
  const concurrency = Math.max(1, options.concurrency ?? 1);
  const results: (ExamRecord | null)[] = new Array(frames.length).fill(null);
  let next = 0;
  async function worker(): Promise<void> {
    for (;;) {
      const index = next++;
      if (index >= frames.length) return;
      const frame = frames[index];
      results[index] = await examStaticFrame(frame, options);
      if (results[index]) onRecord?.(results[index]!, frame);
    }
  }
  await Promise.all(
    Array.from({ length: Math.min(concurrency, frames.length) }, worker),
  );
  const skipped = frames.filter((_, index) => results[index] === null);
  return {
    records: results.filter((record): record is ExamRecord => record !== null),
    skipped,
  };
}

/** One canary fixture of `canary-fixtures/manifest.json`. */
export interface CanaryFixture {
  readonly id: string;
  readonly file: string;
  /** sha256 of the fixture PNG bytes. */
  readonly fileSha256: string;
  /** sha256 of the pristine registry frame the mutation was drawn on. */
  readonly sourceSha256: string;
  readonly scenario: string;
  readonly screen: string;
  readonly viewport: string;
  readonly locale: string;
  readonly route: string;
  /** The question that must flag this mutation (`null` for the clean control). */
  readonly expectQuestion: string | null;
  readonly width: number;
  readonly height: number;
}

/** Loads the canary fixtures manifest and resolves its PNG paths. */
export async function loadCanaryFixtures(
  fixturesDir: string,
): Promise<readonly CanaryFixture[]> {
  const raw = JSON.parse(
    await readFile(join(fixturesDir, "manifest.json"), "utf-8"),
  ) as { version: number; fixtures: CanaryFixture[] };
  if (raw.version !== 1 || !Array.isArray(raw.fixtures)) {
    throw new Error(`canary fixtures manifest in ${fixturesDir} is malformed`);
  }
  return raw.fixtures.map((fixture) => ({
    ...fixture,
    file: join(fixturesDir, fixture.file),
  }));
}

/** Converts canary fixtures to static frames (the pin is the fixture's own sha). */
export function canaryFrames(
  fixtures: readonly CanaryFixture[],
): StaticFrame[] {
  return fixtures.map((fixture) => ({
    scenario: fixture.scenario,
    screen: fixture.screen,
    viewport: fixture.viewport,
    locale: fixture.locale,
    route: fixture.route,
    file: fixture.file,
    sha256: fixture.fileSha256,
    width: fixture.width,
    height: fixture.height,
    fullPage: false,
  }));
}

/**
 * The static markdown report: counters plus a summary row for EVERY
 * examined frame (not only findings), the tiered findings, and the
 * out-of-model skips.
 */
export function renderStaticReport(
  records: readonly ExamRecord[],
  skipped: readonly StaticFrame[],
  meta: { readonly label: string; readonly modelTag: string },
  tierOptions: TierOptions = {},
): string {
  const tiers = classifyTiers(records, tierOptions);
  const unanswered = collectUnanswered(records);
  const modelCalls = records.length;
  const totalLatencyMs = records.reduce((sum, r) => sum + r.latencyMs, 0);
  const inputTokens = records.reduce(
    (sum, r) => sum + (r.usage?.inputTokens ?? 0),
    0,
  );

  const lines: string[] = [
    `# Статический экзамен реестра: ${meta.label}`,
    "",
    `Модель: \`${meta.modelTag}\` · кадров экзаменовано: ${records.length} · вызовов модели: ${modelCalls} · суммарная латентность: ${totalLatencyMs} мс · входных токенов: ${inputTokens}`,
    `Жёстких находок: ${tiers.hard.length} · мягких: ${tiers.soft.length} · вопросов без ответа: ${unanswered.length} · ошибок модели: ${tiers.errors.length} · вне тест-модели (пропущено): ${skipped.length}`,
    "",
    "## Сводка по кадрам",
    "",
    "| Экран | Вьюпорт | Локаль | Вердиктов | Находок | Без ответа | Ошибка | Макс. p(true) | sha256 |",
    "| --- | --- | --- | --- | --- | --- | --- | --- | --- |",
  ];
  for (const record of records) {
    const maxP = record.verdicts.reduce<number | null>((max, verdict) => {
      const p = verdict.kind === "noul" ? verdict.pTrue : verdict.pWinner;
      return p === null ? max : Math.max(max ?? 0, p);
    }, null);
    const flagged = record.verdicts.filter((v) => v.flagged).length;
    const missing = record.verdicts.filter(
      (v) =>
        (v.kind === "noul" && v.pTrue === null) ||
        (v.kind === "choice" && v.actual === null),
    ).length;
    lines.push(
      `| ${record.screen.scenario}/${record.screen.screen} | ${record.screen.viewport} | ${record.screen.locale} | ${record.verdicts.length} | ${flagged} | ${missing} | ${record.error ? "да" : "нет"} | ${maxP === null ? "-" : maxP.toFixed(3)} | \`${record.screen.sha256.slice(0, 8)}\` |`,
    );
  }
  lines.push("");

  const renderTier = (title: string, items: typeof tiers.hard): void => {
    if (items.length === 0) return;
    lines.push(`## ${title}`, "");
    for (const item of items) {
      lines.push(
        `- \`${item.scenario}/${item.screen} [${item.viewport}/${item.locale}]\`: ${item.questionLabel} (${item.questionId}) — p=${item.pTrue === null ? "?" : item.pTrue.toFixed(3)} при пороге ${item.threshold}${item.hardEdge === null ? "" : `, жёсткая кромка ${item.hardEdge.toFixed(2)}`}`,
      );
    }
    lines.push("");
  };
  renderTier("Жёсткие находки", tiers.hard);
  renderTier("Мягкие находки", tiers.soft);

  if (unanswered.length > 0) {
    lines.push("## Вопросы без ответа", "");
    for (const item of unanswered) {
      lines.push(
        `- \`${item.scenario}/${item.screen} [${item.viewport}]\`: ${item.questionLabel} (${item.questionId})`,
      );
    }
    lines.push("");
  }
  if (tiers.errors.length > 0) {
    lines.push("## Ошибки модели", "");
    for (const record of tiers.errors) {
      lines.push(
        `- \`${record.screen.scenario}/${record.screen.screen} [${record.screen.viewport}]\`: ${record.error}`,
      );
    }
    lines.push("");
  }
  if (skipped.length > 0) {
    lines.push("## Вне тест-модели (не экзаменованы)", "");
    for (const frame of skipped) {
      lines.push(
        `- \`${frame.scenario}/${frame.screen} [${frame.viewport}/${frame.locale}]\` — ${basename(frame.file)}`,
      );
    }
    lines.push("");
  }
  return `${lines.join("\n")}\n`;
}
