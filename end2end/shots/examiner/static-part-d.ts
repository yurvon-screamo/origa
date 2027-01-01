// Part of `static.ts`, extracted without behavior change (uwuwu#3493).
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
import type {
  StaticFrame,
  StaticExamOptions,
  StaticRunResult,
  CanaryFixture,
} from "./static";

export function assertPngPin(frame: StaticFrame, data: Buffer): void {
  const actual = sha256Hex(data);
  if (actual !== frame.sha256) {
    throw new Error(
      `sha256 mismatch for ${frame.scenario}/${frame.screen} [${frame.viewport}]: ` +
        `registry pins ${frame.sha256}, file ${frame.file} hashes to ${actual}`,
    );
  }
}

export async function verifyFramePins(
  frames: readonly StaticFrame[],
): Promise<void> {
  for (const frame of frames) {
    assertPngPin(frame, await readFile(frame.file));
  }
}

export function staticState(frame: StaticFrame): string {
  return (
    examPreamble(frame.locale) +
    `Route: ${frame.route}\nLocale: ${frame.locale}\nViewport: ${frame.viewport}\n`
  );
}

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

export function canaryFileNames(
  fixtures: readonly CanaryFixture[],
): ReadonlySet<string> {
  return new Set(fixtures.map((fixture) => basename(fixture.file)));
}
