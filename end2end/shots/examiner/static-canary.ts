/**
 * Static canary fixtures: synthetic-defect PNGs with their expectation
 * files, turned into frames and checked against the exam records.
 */

import { readFile } from "node:fs/promises";
import { basename, join } from "node:path";

import type { ExamRecord } from "./examine.ts";
import type { StaticFrame } from "./static-frames.ts";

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
