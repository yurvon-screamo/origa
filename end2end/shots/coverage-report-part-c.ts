// Part of `coverage-report.ts`, extracted without behavior change (uwuwu#3493).
import type { CoverageIssue, CoverageRow } from "./coverage-types.ts";

export function provedRows(
  rows: readonly CoverageRow[],
  issues: readonly CoverageIssue[],
): string[] {
  if (issues.some((issue) => issue.row === "manifest")) return [];
  const failing = new Set(issues.map((issue) => issue.row));
  return rows
    .filter((row) => row.status === "covered" && !failing.has(row.id))
    .map((row) => row.id);
}
