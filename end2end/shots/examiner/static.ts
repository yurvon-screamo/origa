/**
 * The static examiner: examines the committed documentation frames
 * (`end2end/documentation/`) without a live page — the CI contour.
 *
 * It reuses the live examiner's contracts (`questionsForScreen`,
 * `askD3`, `mapVerdicts`) and produces the same `ExamRecord` shape,
 * so the report tooling reads both modes. The state sent to the model
 * carries route/locale/viewport from the frame entry instead of a
 * DOM snapshot: the committed PNG is the artifact under drift, and the
 * DOM of the capturing run no longer exists.
 *
 * A frame whose bytes do not match the pinned sha256 of its frame
 * entry is a loud refusal (`assertPngPin`), never a silent skip: the
 * pin is what binds the verdict to the committed bytes. Frame
 * selection lives in static-frames.ts, canary fixtures in
 * static-canary.ts, the markdown report in static-report.ts.
 */
import { readFile } from "node:fs/promises";

import { askD3 } from "./d3.ts";
import {
  examBase,
  isContextOverflow,
  mapVerdicts,
  questionSpecs,
  withRetry,
  DEFAULT_NUM_CTX,
  type ExamRecord,
} from "./examine.ts";
import {
  questionsForScreen,
  type ExamModel,
  type ScreenExamPlan,
} from "./model.ts";

import {
  assertPngPin,
  staticState,
  type StaticFrame,
} from "./static-frames.ts";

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
 * calibration; the manual CLI runs stay sequential by default).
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
