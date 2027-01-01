import { readFile } from "node:fs/promises";

import { findQuestion, type ExamQuestion } from "./questions.ts";
import {
  ExamModelError,
  screenKey,
  findScreenExam,
  questionsForScreen,
} from "./model-part-a.ts";
import {
  assertNoOverlappingWildcards,
  parseScreenExam,
} from "./model-part-b.ts";
export { ExamModelError, screenKey, findScreenExam, questionsForScreen };

/**
 * The test model: which screens get examined and with which questions.
 *
 * The model is a committed artefact of the repository — the examiner's
 * knowledge about the app is versioned next to the code it checks (the
 * deterministic replacement for a planner in this slice). A screen is
 * addressed as `scenario:screen` — the same names `sink.shot()` uses.
 */
export interface ScreenExam {
  /** Checklist question ids asked about this screen (a full replacement set). */
  readonly questions: readonly string[];
  /**
   * Choice question id → the option(s) a healthy screen must win with
   * (normalized to arrays by the parser). A mismatch is a finding.
   */
  readonly expect?: Readonly<Record<string, readonly string[]>>;
}

export interface ExamModel {
  readonly version: 1;
  readonly defaults: { readonly threshold: number };
  readonly screens: Readonly<Record<string, ScreenExam>>;
}

/** Normalizes the expect value to arrays of allowed options. */

/** The trace key of a screen: the scenario id and the `sink.shot()` name. */

/**
 * Resolves the model entry for a screen.
 *
 * A key may end with `*`: it then matches every screen of the scenario
 * whose name starts with the prefix — the lesson review body names its
 * captures dynamically (`review-body-<kind>-<card>`). Exact keys win
 * over wildcard keys.
 */

/** Parses and validates a raw model (a JSON value or an inline object in tests). */
export function parseExamModel(raw: unknown): ExamModel {
  if (typeof raw !== "object" || raw === null) {
    throw new ExamModelError("the test model must be a JSON object");
  }
  const value = raw as Record<string, unknown>;

  if (value.version !== 1) {
    throw new ExamModelError(
      `unsupported test model version: ${String(value.version)}`,
    );
  }

  const defaults = value.defaults as { threshold?: unknown } | undefined;
  if (
    typeof defaults?.threshold !== "number" ||
    defaults.threshold <= 0 ||
    defaults.threshold >= 1
  ) {
    throw new ExamModelError(
      "defaults.threshold must be a number between 0 and 1 (exclusive)",
    );
  }

  if (typeof value.screens !== "object" || value.screens === null) {
    throw new ExamModelError("the test model must have a screens object");
  }

  const screens: Record<string, ScreenExam> = {};
  for (const [key, screen] of Object.entries(
    value.screens as Record<string, unknown>,
  )) {
    screens[key] = parseScreenExam(key, screen);
  }
  assertNoOverlappingWildcards(screens);

  return { version: 1, defaults: { threshold: defaults.threshold }, screens };
}

export async function loadExamModel(path: string): Promise<ExamModel> {
  // readFile + JSON.parse instead of a JSON import: the tool runs under
  // Node type stripping, where JSON imports need import attributes.
  return parseExamModel(JSON.parse(await readFile(path, "utf-8")));
}

export interface ScreenExamPlan {
  readonly questions: readonly ExamQuestion[];
  readonly threshold: number;
  /** Choice question id → the option(s) a healthy screen must win with. */
  readonly expect: Readonly<Record<string, readonly string[]>>;
}

/**
 * Resolves the exam plan for a screen.
 *
 * `null` means the screen is not examined — the model opts screens in
 * explicitly, so an unlisted capture is a skip, not an error.
 */
