import type { ExamRecord, ExamVerdict } from "./examine.ts";
import { collectUnanswered } from "./report.ts";

/**
 * Severity tiers of the static (registry) exam.
 *
 * The live exam has no notion of severity: a finding is informational
 * and only model errors fail the run. CI needs a gate that goes red on
 * a genuinely broken frame without flickering on decision-model noise,
 * so the static mode splits verdicts into two tiers:
 *
 * - hard (fails the run in hard mode): a noul finding at or above its
 *   question threshold plus `HARD_MARGIN`, an unanswered question, a
 *   model error, and — only when slice-0 calibration proved the choice
 *   oracle stable — a choice mismatch.
 * - soft (report only): a noul finding above the threshold but below
 *   the hard edge, and choice mismatches while the choice oracle is
 *   not calibrated for the static mode.
 *
 * `HARD_MARGIN` is set from the slice-0 calibration (clean-tail maximum
 * vs mutation minimums on the CPU subset); see the task body.
 */
export const HARD_MARGIN = 0.08;

/** Default: choice mismatches stay soft until calibration says otherwise. */
export const CHOICE_HARD_DEFAULT = false;

export interface TierOptions {
  /** Margin above each question threshold for the hard edge. */
  readonly margin?: number;
  /** Whether a choice mismatch is a hard finding. */
  readonly choiceHard?: boolean;
}

export interface TieredFinding {
  readonly tier: "hard" | "soft";
  readonly scenario: string;
  readonly screen: string;
  readonly viewport: string;
  readonly locale: string;
  readonly questionId: string;
  readonly questionLabel: string;
  /** noul: p(true). choice: probability of the winning option. */
  readonly pTrue: number | null;
  readonly threshold: number;
  readonly hardEdge: number | null;
}

export interface TierResult {
  readonly hard: readonly TieredFinding[];
  readonly soft: readonly TieredFinding[];
  /** Unanswered questions (always hard). */
  readonly unanswered: ReturnType<typeof collectUnanswered>;
  /** Records with a model error (always hard). */
  readonly errors: readonly ExamRecord[];
}

function tierOf(
  verdict: ExamVerdict,
  options: Required<TierOptions>,
): "hard" | "soft" | null {
  if (!verdict.flagged) return null;
  if (verdict.kind === "choice") {
    return options.choiceHard ? "hard" : "soft";
  }
  if (verdict.pTrue === null) return null;
  return verdict.pTrue >= verdict.threshold + options.margin
    ? "hard"
    : "soft";
}

function toTieredFinding(
  record: ExamRecord,
  verdict: ExamVerdict,
  tier: "hard" | "soft",
  margin: number,
): TieredFinding {
  return {
    tier,
    scenario: record.screen.scenario,
    screen: record.screen.screen,
    viewport: record.screen.viewport,
    locale: record.screen.locale,
    questionId: verdict.questionId,
    questionLabel:
      verdict.kind === "choice"
        ? `${verdict.label}: ждали ${verdict.expected.join(" | ")}, увидели «${verdict.actual}»`
        : verdict.label,
    pTrue: verdict.kind === "choice" ? verdict.pWinner : verdict.pTrue,
    threshold: verdict.kind === "noul" ? verdict.threshold : 0,
    hardEdge:
      verdict.kind === "noul" ? verdict.threshold + margin : null,
  };
}

/** Classifies every verdict of a run into the hard and soft tiers. */
export function classifyTiers(
  records: readonly ExamRecord[],
  options: TierOptions = {},
): TierResult {
  const resolved: Required<TierOptions> = {
    margin: options.margin ?? HARD_MARGIN,
    choiceHard: options.choiceHard ?? CHOICE_HARD_DEFAULT,
  };
  const hard: TieredFinding[] = [];
  const soft: TieredFinding[] = [];
  for (const record of records) {
    for (const verdict of record.verdicts) {
      const tier = tierOf(verdict, resolved);
      if (tier === null) continue;
      const finding = toTieredFinding(record, verdict, tier, resolved.margin);
      (tier === "hard" ? hard : soft).push(finding);
    }
  }
  return {
    hard,
    soft,
    unanswered: collectUnanswered(records),
    errors: records.filter((record) => record.error !== null),
  };
}

/** True when the run must fail in hard mode. */
export function isHardFailure(result: TierResult): boolean {
  return (
    result.hard.length > 0 ||
    result.unanswered.length > 0 ||
    result.errors.length > 0
  );
}
