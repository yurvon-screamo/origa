// Part of `coverage-report.ts`, extracted without behavior change (uwuwu#3493).
import { resolve, sep } from "node:path";
import type { CoverageIssue, CoverageRow } from "./coverage-types.ts";

export function resolveProofFile(root: string, file: string): string | null {
  const absolute = resolve(file);
  const base = resolve(root);
  return absolute === base || absolute.startsWith(base + sep) ? absolute : null;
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
