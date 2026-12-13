import { readFile } from "node:fs/promises";
import { basename, join } from "node:path";

import { askD3 } from "./d3.ts";
import {
  examBase,
  examPreamble,
  isContextOverflow,
  mapVerdicts,
  questionSpecs,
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
 * `files` (PNG paths or basenames, as a CI diff produces) filters
 * first; the shard filter then applies on top (a sharded PR job
 * combines both). Sharding groups by scenario and balances by frame
 * count — scenarios sorted by descending count (name tie-break) are
 * dealt greedily to the least-loaded shard — so shard sizes stay
 * close even when scenario counts vary widely. Stable across runs.
 */
export function selectFrames(
  frames: readonly StaticFrame[],
  options: {
    readonly files?: readonly string[];
    readonly shard?: ShardSpec;
  } = {},
): StaticFrame[] {
  let selected = [...frames];
  if (options.files && options.files.length > 0) {
    const wanted = new Set(options.files.map((file) => basename(file)));
    selected = selected.filter((frame) => wanted.has(basename(frame.file)));
  }
  if (options.shard && options.shard.total > 1) {
    const { index, total } = options.shard;
    const counts = new Map<string, number>();
    for (const frame of selected) {
      counts.set(frame.scenario, (counts.get(frame.scenario) ?? 0) + 1);
    }
    const loads = new Array<number>(total).fill(0);
    const assignment = new Map<string, number>();
    const ordered = [...counts.entries()].sort(
      (left, right) => right[1] - left[1] || left[0].localeCompare(right[0]),
    );
    for (const [scenario, count] of ordered) {
      let best = 0;
      for (let shard = 1; shard < total; shard++) {
        if (loads[shard] < loads[best]) best = shard;
      }
      assignment.set(scenario, best);
      loads[best] += count;
    }
    selected = selected.filter(
      (frame) => assignment.get(frame.scenario) === index,
    );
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
    examPreamble(frame.locale) +
    `Route: ${frame.route}\nLocale: ${frame.locale}\nViewport: ${frame.viewport}\n`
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
  const base = examBase(frame, options.modelTag, numCtx, plan.threshold);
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
  onRecord?: (record: ExamRecord, frame: StaticFrame) => void | Promise<void>,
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
      if (results[index]) await onRecord?.(results[index]!, frame);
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

/** One summary-table row of a record (every examined frame gets one). */
function frameSummaryRow(record: ExamRecord): string {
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
  return `| ${record.screen.scenario}/${record.screen.screen} | ${record.screen.viewport} | ${record.screen.locale} | ${record.verdicts.length} | ${flagged} | ${missing} | ${record.error ? "да" : "нет"} | ${maxP === null ? "-" : maxP.toFixed(3)} | \`${record.screen.sha256.slice(0, 8)}\` |`;
}

/** Basenames of the fixture PNGs — the records the tier exit must ignore. */
export function canaryFileNames(
  fixtures: readonly CanaryFixture[],
): ReadonlySet<string> {
  return new Set(fixtures.map((fixture) => basename(fixture.file)));
}

export interface CanaryExpectationFailure {
  readonly fixtureId: string;
  readonly file: string;
  readonly expected: string;
  readonly actual: string;
}

/** The expectation failure of one fixture, or `null` when it held. */
function canaryFailure(
  fixture: CanaryFixture,
  record: ExamRecord | undefined,
): CanaryExpectationFailure | null {
  const fail = (
    expected: string,
    actual: string,
  ): CanaryExpectationFailure => ({
    fixtureId: fixture.id,
    file: fixture.file,
    expected,
    actual,
  });
  const wanted = fixture.expectQuestion ?? "clean (no flags)";
  if (!record) return fail(wanted, "no record — skipped or not examined");
  if (record.error !== null)
    return fail(wanted, `model error: ${record.error}`);
  if (fixture.expectQuestion !== null) {
    const verdict = record.verdicts.find(
      (candidate) => candidate.questionId === fixture.expectQuestion,
    );
    if (verdict?.flagged) return null;
    return fail(
      `${fixture.expectQuestion} flagged`,
      verdict
        ? `not flagged (p=${verdict.kind === "noul" ? (verdict.pTrue ?? "?") : verdict.actual})`
        : "question not asked",
    );
  }
  const flagged = record.verdicts.filter((verdict) => verdict.flagged);
  return flagged.length > 0
    ? fail(
        "clean (no flags)",
        `flagged: ${flagged.map((verdict) => verdict.questionId).join(", ")}`,
      )
    : null;
}

/**
 * Asserts the canary manifest expectations against the records.
 *
 * The fallback's proof is «still catches defects», so its exit comes
 * from these expectations, not from the tier predicate: a mutation
 * fixture must be flagged by its expected question (at any tier —
 * broken-state is flagged but soft-only by calibration), the clean
 * control must carry no flagged verdict at all. A fixture whose
 * record is missing or errored is a failure, never a pass.
 */
export function checkCanaryExpectations(
  fixtures: readonly CanaryFixture[],
  records: readonly ExamRecord[],
): CanaryExpectationFailure[] {
  const failures: CanaryExpectationFailure[] = [];
  for (const fixture of fixtures) {
    const record = records.find(
      (candidate) => basename(candidate.screen.file) === basename(fixture.file),
    );
    const failure = canaryFailure(fixture, record);
    if (failure) failures.push(failure);
  }
  return failures;
}

/**
 * The static markdown report: counters plus a summary row for EVERY
 * examined frame (not only findings), the tiered findings, and the
 * out-of-model skips.
 */
export interface StaticReportOptions {
  readonly records: readonly ExamRecord[];
  readonly skipped: readonly StaticFrame[];
  readonly meta: { readonly label: string; readonly modelTag: string };
  readonly tierOptions?: TierOptions;
  /**
   * Records the tier counters classify (defaults to all records).
   * The CLI passes the tier records (canary fixtures excluded) so the
   * counters match the exit semantics; the summary table still lists
   * every examined frame.
   */
  readonly tierClassRecords?: readonly ExamRecord[];
}

export function renderStaticReport(options: StaticReportOptions): string {
  const { records, skipped, meta } = options;
  const tierOptions = options.tierOptions ?? {};
  const tierClassRecords = options.tierClassRecords ?? records;
  const tiers = classifyTiers(tierClassRecords, tierOptions);
  const unanswered = collectUnanswered(tierClassRecords);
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
    lines.push(frameSummaryRow(record));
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

  pushListSection(
    lines,
    "Вопросы без ответа",
    unanswered,
    (item) =>
      `\`${item.scenario}/${item.screen} [${item.viewport}]\`: ${item.questionLabel} (${item.questionId})`,
  );
  pushListSection(
    lines,
    "Ошибки модели",
    tiers.errors,
    (record) =>
      `\`${record.screen.scenario}/${record.screen.screen} [${record.screen.viewport}]\`: ${record.error}`,
  );
  pushListSection(
    lines,
    "Вне тест-модели (не экзаменованы)",
    skipped,
    (frame) =>
      `\`${frame.scenario}/${frame.screen} [${frame.viewport}/${frame.locale}]\` — ${basename(frame.file)}`,
  );
  return `${lines.join("\n")}\n`;
}

/** Appends one `## title` bullet section (skipped when empty). */
function pushListSection<T>(
  lines: string[],
  title: string,
  items: readonly T[],
  render: (item: T) => string,
): void {
  if (items.length === 0) return;
  lines.push(`## ${title}`, "");
  for (const item of items) {
    lines.push(`- ${render(item)}`);
  }
  lines.push("");
}
