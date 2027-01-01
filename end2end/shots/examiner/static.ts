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
import { frameImagePath } from "../frames.ts";
import type { FrameEntry } from "../frames.ts";
import { collectUnanswered } from "./report.ts";
import { classifyTiers, type TierOptions } from "./tiers.ts";
import { selectFrames, pushListSection } from "./static-part-a.ts";
import {
  loadCanaryFixtures,
  canaryFailure,
  checkCanaryExpectations,
} from "./static-part-b.ts";
import { frameSummaryRow, renderStaticReport } from "./static-part-c.ts";
import {
  assertPngPin,
  verifyFramePins,
  staticState,
  examStaticFrame,
  runStaticExam,
  canaryFrames,
  canaryFileNames,
} from "./static-part-d.ts";
import { registryImagePath, registryFrame } from "./static-part-e.ts";
export { registryImagePath, registryFrame };

export {
  assertPngPin,
  verifyFramePins,
  staticState,
  examStaticFrame,
  runStaticExam,
  canaryFrames,
  canaryFileNames,
};

export { renderStaticReport };

export { loadCanaryFixtures, checkCanaryExpectations };

export { selectFrames };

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
 * pin is what binds the verdict to the committed bytes.
 */

/** One frame to examine statically (frame entry or canary fixture). */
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

/** PNG path of a frame entry inside the documentation contour. */

/** Converts a registry entry to a static frame. */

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

/** Throws when the PNG bytes do not match the pinned sha256. */

/** Verifies the pin of every frame up front — a mismatch aborts before any model call. */

/** The model state of a static frame: registry facts, no DOM. */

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

/** Converts canary fixtures to static frames (the pin is the fixture's own sha). */

/** One summary-table row of a record (every examined frame gets one). */

/** Basenames of the fixture PNGs — the records the tier exit must ignore. */

export interface CanaryExpectationFailure {
  readonly fixtureId: string;
  readonly file: string;
  readonly expected: string;
  readonly actual: string;
}

/** The expectation failure of one fixture, or `null` when it held. */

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

/** Appends one `## title` bullet section (skipped when empty). */
