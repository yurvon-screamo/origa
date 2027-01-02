/**
 * The capture exam report: renders the d3 findings, prints the summary
 * and files one GitHub issue per finding when asked (deduped by the
 * fingerprint line).
 */
import { writeFile } from "node:fs/promises";
import { join } from "node:path";

import { readExamRecords } from "../shots/examiner/examine.ts";
import {
  collectFindings,
  collectUnanswered,
  renderIssueDraft,
  renderReport,
} from "../shots/examiner/report.ts";
import type { UploadInfo } from "../shots/frames.ts";
import type { ShotEntry } from "../shots/manifest.ts";

import { run } from "./shots-env.ts";
import type { Options } from "./shots-options.ts";

/** Renders the exam report, prints the summary and files issues when asked. */
export async function examReportCommand(
  options: Options,
  uploads: Map<string, UploadInfo>,
  entries: ShotEntry[],
): Promise<number> {
  const records = await readExamRecords(options.out);
  if (records.length === 0) {
    console.error(
      "Экзамен включён, но трейс пуст — ни один снятый экран не входит в тест-модель (shots/examiner/model.json)",
    );
    return 1;
  }
  // A typo in a model.json key silently skips a screen; showing the
  // coverage makes the skip visible without failing the run.
  const skipped = entries.length - records.length;
  if (skipped > 0) {
    console.warn(
      `  ! ${skipped} снимок(ков) вне тест-модели — не экзаменованы (см. shots/examiner/model.json)`,
    );
  }
  const markdown = renderReport(records, {
    label: options.label,
    modelTag: options.examModel,
  });
  const reportPath = join(options.out, "exam-report.md");
  await writeFile(reportPath, markdown, "utf-8");

  const findings = collectFindings(records);
  const errors = records.filter((record) => record.error !== null);
  const unanswered = collectUnanswered(records);
  const overflow = records.filter((record) => record.contextOverflow);
  console.log(
    `\nЭкзамен: экранов ${records.length}, находок ${findings.length}, ошибок ${errors.length}, вопросов без ответа ${unanswered.length}`,
  );
  for (const finding of findings) {
    console.log(
      `  ⚑ ${finding.scenario}/${finding.screen} [${finding.viewport}] ${finding.questionLabel} (p=${finding.pTrue.toFixed(3)})`,
    );
  }
  for (const item of unanswered) {
    console.error(
      `  ✗ ${item.scenario}/${item.screen} [${item.viewport}]: модель не ответила на «${item.questionLabel}»`,
    );
  }
  for (const record of errors) {
    console.error(
      `  ✗ экзамен ${record.screen.scenario}/${record.screen.screen} упал: ${record.error}`,
    );
  }
  if (overflow.length > 0) {
    console.warn(
      `  ! ${overflow.length} экран(ов) близки к лимиту контекста модели — см. отчёт`,
    );
  }
  console.log(`Отчёт: ${reportPath}`);

  if (options.fileIssues) {
    const filed = await fileFindings(findings, uploads, options.label);
    console.log(
      `Ишью: создано ${filed.created}, пропущено как дубли ${filed.skipped}`,
    );
  }

  // Model errors and unanswered questions are tool failures, not
  // defects — fail the run loudly (the captures survive).
  return errors.length > 0 || unanswered.length > 0 ? 1 : 0;
}

interface FiledCount {
  created: number;
  skipped: number;
}

/** Files one issue per finding unless its fingerprint is already open. */
async function fileFindings(
  findings: ReturnType<typeof collectFindings>,
  uploads: Map<string, UploadInfo>,
  label: string,
): Promise<FiledCount> {
  let open: Set<string>;
  try {
    const { stdout } = await run(
      "gh",
      [
        "issue",
        "list",
        "--state",
        "open",
        "--label",
        "ai-manual-test",
        "--json",
        "body",
        "--limit",
        "500",
      ],
      { timeout: 30_000 },
    );
    open = new Set(
      [...stdout.matchAll(/fingerprint: ([0-9a-f]{16})/g)].map(
        (match) => match[1],
      ),
    );
  } catch (error) {
    throw new Error(
      `gh недоступен — нельзя проверить открытые ишью: ${error instanceof Error ? error.message : String(error)}`,
      { cause: error },
    );
  }

  const result: FiledCount = { created: 0, skipped: 0 };
  for (const finding of findings) {
    if (open.has(finding.fingerprint)) {
      result.skipped += 1;
      continue;
    }
    const evidence = uploads.get(finding.imageFile);
    if (!evidence) {
      throw new Error(
        `нет загруженного евиденса для ${finding.imageFile} — ишью без скрина не создаём`,
      );
    }
    const draft = renderIssueDraft(finding, evidence.url, label);
    await run(
      "gh",
      [
        "issue",
        "create",
        "--title",
        draft.title,
        "--body",
        draft.body,
        "--label",
        "ai-manual-test",
      ],
      { timeout: 30_000 },
    );
    result.created += 1;
  }
  return result;
}
