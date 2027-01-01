// Part of `static.ts`, extracted without behavior change (uwuwu#3493).
import { readFile } from "node:fs/promises";
import { basename, join } from "node:path";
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
import type { CanaryFixture, CanaryExpectationFailure } from "./static";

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

export function canaryFailure(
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
