// Part of `model.ts`, extracted without behavior change (uwuwu#3493).
import { findQuestion, type ExamQuestion } from "./questions.ts";
import type { ScreenExam, ExamModel, ScreenExamPlan } from "./model";

export class ExamModelError extends Error {
  constructor(message: string) {
    super(message);
    this.name = "ExamModelError";
  }
}

export function normalizeExpect(
  expect: Record<string, unknown>,
): Record<string, readonly string[]> {
  const result: Record<string, readonly string[]> = {};
  for (const [questionId, expected] of Object.entries(expect)) {
    result[questionId] = Array.isArray(expected) ? [...expected] : [expected];
  }
  return result;
}

export function screenKey(scenario: string, screen: string): string {
  return `${scenario}:${screen}`;
}

export function findScreenExam(
  model: ExamModel,
  scenario: string,
  screen: string,
): ScreenExam | null {
  const exact = model.screens[screenKey(scenario, screen)];
  if (exact) return exact;
  for (const [key, exam] of Object.entries(model.screens)) {
    const separator = key.indexOf(":");
    if (separator === -1) continue;
    const keyScenario = key.slice(0, separator);
    const pattern = key.slice(separator + 1);
    if (keyScenario !== scenario || !pattern.endsWith("*")) continue;
    const prefix = pattern.slice(0, -1);
    if (prefix.length > 0 && screen.startsWith(prefix)) return exam;
  }
  return null;
}

export function questionsForScreen(
  model: ExamModel,
  scenario: string,
  screen: string,
): ScreenExamPlan | null {
  const exam = findScreenExam(model, scenario, screen);
  if (!exam) return null;
  // The parser guarantees every id is known; the filter only keeps the
  // compiler honest about hand-built models in tests.
  const questions = exam.questions
    .map((id) => findQuestion(id))
    .filter((question): question is ExamQuestion => question !== undefined);
  return {
    questions,
    threshold: model.defaults.threshold,
    expect: exam.expect ?? {},
  };
}
