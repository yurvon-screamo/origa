// Per-screen validation of the examiner model, extracted without behavior change (uwuwu#3493).
import { findQuestion } from "./questions.ts";
import { ExamModelError, normalizeExpect } from "./model-part-a.ts";
import type { ScreenExam } from "./model.ts";

/** Validates one screen entry and returns its normalized form. */
export function parseScreenExam(key: string, screen: unknown): ScreenExam {
    if (!/^[A-Za-z0-9._-]+:[A-Za-z0-9._-]+\*?$/.test(key)) {
      throw new ExamModelError(
        `screen key "${key}" must look like scenario:screen (a trailing * marks a prefix match)`,
      );
    }
    if (typeof screen !== "object" || screen === null) {
      throw new ExamModelError(`screen "${key}" must be an object`);
    }
    const screenValue = screen as {
      questions?: unknown;
      threshold?: unknown;
      expect?: unknown;
    };
    if (
      !Array.isArray(screenValue.questions) ||
      screenValue.questions.length === 0
    ) {
      throw new ExamModelError(
        `screen "${key}" must list at least one question id`,
      );
    }
    for (const id of screenValue.questions) {
      if (typeof id !== "string" || !findQuestion(id)) {
        throw new ExamModelError(
          `screen "${key}" names an unknown question "${String(id)}"`,
        );
      }
    }
    // Thresholds live per-question in the checklist (calibrated by the
    // canary); a screen-level override would silently discard that
    // calibration, so the parser rejects it outright.
    if (screenValue.threshold !== undefined) {
      throw new ExamModelError(
        `screen "${key}" sets a threshold — thresholds belong to the checklist questions (shots/examiner/questions.ts)`,
      );
    }
    const expectValue = screenValue.expect as
      | Record<string, string | string[]>
      | undefined;
    if (expectValue !== undefined) {
      if (typeof expectValue !== "object" || expectValue === null) {
        throw new ExamModelError(
          `screen "${key}" has a malformed expect object`,
        );
      }
      for (const [questionId, expected] of Object.entries(expectValue)) {
        const question = findQuestion(questionId);
        if (!question || question.kind !== "choice") {
          throw new ExamModelError(
            `screen "${key}" expects "${questionId}" which is not a choice question`,
          );
        }
        const allowed = Array.isArray(expected) ? expected : [expected];
        if (allowed.length === 0) {
          throw new ExamModelError(
            `screen "${key}" expects an empty option set for "${questionId}"`,
          );
        }
        for (const option of allowed) {
          if (typeof option !== "string" || !(option in question.options)) {
            throw new ExamModelError(
              `screen "${key}" expects unknown option "${String(option)}" of "${questionId}"`,
            );
          }
        }
      }
    }
    // A choice question without an expectation is an invisible verdict:
    // asked, paid for in tokens, but neither a finding nor unanswered.
    for (const id of screenValue.questions) {
      const question = findQuestion(String(id));
      if (
        question?.kind === "choice" &&
        expectValue?.[question.id] === undefined
      ) {
        throw new ExamModelError(
          `screen "${key}" asks "${question.id}" without an expect — a choice verdict needs the healthy option set`,
        );
      }
    }
    return {
      questions: [...screenValue.questions] as string[],
      ...(expectValue !== undefined
        ? {
            expect: normalizeExpect(
              expectValue as Record<string, string | string[]>,
            ),
          }
        : {}),
    };
}

/** Refuses overlapping wildcard keys of one scenario (order-dependent wins). */
export function assertNoOverlappingWildcards(screens: Record<string, ScreenExam>): void {
  const wildcards = new Map<string, string[]>();
  for (const key of Object.keys(screens)) {
    const separator = key.indexOf(":");
    const pattern = key.slice(separator + 1);
    if (!pattern.endsWith("*")) continue;
    const scenario = key.slice(0, separator);
    const prefix = pattern.slice(0, -1);
    const prefixes = wildcards.get(scenario) ?? [];
    for (const other of prefixes) {
      if (other.startsWith(prefix) || prefix.startsWith(other)) {
        throw new ExamModelError(
          `scenario "${scenario}" has overlapping wildcard keys ("${other}*" and "${prefix}*") — the match would be order-dependent`,
        );
      }
    }
    prefixes.push(prefix);
    wildcards.set(scenario, prefixes);
  }
}
