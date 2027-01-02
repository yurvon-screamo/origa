/**
 * Coverage report rendering: which rows the manifest proved and the
 * human-readable inventory summary. The comparison itself lives in
 * coverage-compare.ts.
 */
import type { CoverageIssue, CoverageRow } from "./coverage-types.ts";

/** A proof with mixed commits is invalid as a whole, not per row. */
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

export function formatCoverageReport(
  rows: readonly CoverageRow[],
  issues: readonly CoverageIssue[],
  proved: readonly string[] = [],
): string {
  const covered = rows.filter((row) => row.status === "covered");
  const gaps = rows.filter((row) => row.status === "gap");
  const excluded = rows.filter((row) => row.status === "excluded");
  const lines = [
    `Инвентарь: ${rows.length} строк; декларировано покрыто ${covered.length}, дыр ${gaps.length}, исключений ${excluded.length}; доказано манифестом ${proved.length}.`,
    "",
    "Строки:",
  ];
  for (const row of covered) {
    lines.push(
      `  covered  ${row.id} — ${row.source} [${row.viewports.join(",")}]${proved.length > 0 || issues.length > 0 ? (proved.includes(row.id) ? " · кадры есть" : " · кадров нет") : " · доказательство не проверено"}`,
    );
  }
  for (const row of gaps) {
    lines.push(
      `  gap      ${row.id} — ${row.source} [${row.viewports.join(",")}]`,
    );
  }
  for (const row of excluded) {
    lines.push(
      `  excluded ${row.id} — ${row.exclusion?.code}: ${row.exclusion?.reason}`,
    );
  }
  const questions = rows.filter(
    (row) => row.exclusion?.code === "owner-question",
  );
  if (questions.length > 0) {
    lines.push("", "Вопросы владельцу:");
    for (const row of questions) {
      lines.push(`  ${row.id}: ${row.exclusion?.reason}`);
    }
  }
  if (issues.length > 0) {
    lines.push("", `Проблемы (${issues.length}):`);
    for (const issue of issues) {
      lines.push(`  ${issue.row}: ${issue.problem}`);
    }
  } else {
    lines.push("", "Структурных проблем нет.");
  }
  return `${lines.join("\n")}\n`;
}
