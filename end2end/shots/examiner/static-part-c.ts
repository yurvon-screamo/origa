// Part of `static.ts`, extracted without behavior change (uwuwu#3493).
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
import { collectUnanswered } from "./report.ts";
import { classifyTiers, type TierOptions } from "./tiers.ts";
import { selectFrames, pushListSection } from "./static-part-a.ts";
import type { StaticReportOptions } from "./static";

export function frameSummaryRow(record: ExamRecord): string {
  const maxP = record.verdicts.reduce<number | null>((max, verdict) => {
    const p = verdict.kind === "noul" ? verdict.pTrue : verdict.pWinner;
    return p === null ? max : Math.max(max ?? 0, p);
  }, null);
  const flagged = record.verdicts.filter((v) => v.flagged).length;
  const missing = record.verdicts.filter(
    (v) =>
      (v.kind === "noul" && v.pTrue === null) ||
      (v.kind === "choice" && v.actual === null),
  ).length;
  return `| ${record.screen.scenario}/${record.screen.screen} | ${record.screen.viewport} | ${record.screen.locale} | ${record.verdicts.length} | ${flagged} | ${missing} | ${record.error ? "да" : "нет"} | ${maxP === null ? "-" : maxP.toFixed(3)} | \`${record.screen.sha256.slice(0, 8)}\` |`;
}

export function renderStaticReport(options: StaticReportOptions): string {
  const { records, skipped, meta } = options;
  const tierOptions = options.tierOptions ?? {};
  const tierClassRecords = options.tierClassRecords ?? records;
  const tiers = classifyTiers(tierClassRecords, tierOptions);
  const unanswered = collectUnanswered(tierClassRecords);
  const modelCalls = records.length;
  const totalLatencyMs = records.reduce((sum, r) => sum + r.latencyMs, 0);
  const inputTokens = records.reduce(
    (sum, r) => sum + (r.usage?.inputTokens ?? 0),
    0,
  );

  const lines: string[] = [
    `# Статический экзамен реестра: ${meta.label}`,
    "",
    `Модель: \`${meta.modelTag}\` · кадров экзаменовано: ${records.length} · вызовов модели: ${modelCalls} · суммарная латентность: ${totalLatencyMs} мс · входных токенов: ${inputTokens}`,
    `Жёстких находок: ${tiers.hard.length} · мягких: ${tiers.soft.length} · вопросов без ответа: ${unanswered.length} · ошибок модели: ${tiers.errors.length} · вне тест-модели (пропущено): ${skipped.length}`,
    "",
    "## Сводка по кадрам",
    "",
    "| Экран | Вьюпорт | Локаль | Вердиктов | Находок | Без ответа | Ошибка | Макс. p(true) | sha256 |",
    "| --- | --- | --- | --- | --- | --- | --- | --- | --- |",
  ];
  for (const record of records) {
    lines.push(frameSummaryRow(record));
  }
  lines.push("");

  const renderTier = (title: string, items: typeof tiers.hard): void => {
    if (items.length === 0) return;
    lines.push(`## ${title}`, "");
    for (const item of items) {
      lines.push(
        `- \`${item.scenario}/${item.screen} [${item.viewport}/${item.locale}]\`: ${item.questionLabel} (${item.questionId}) — p=${item.pTrue === null ? "?" : item.pTrue.toFixed(3)} при пороге ${item.threshold}${item.hardEdge === null ? "" : `, жёсткая кромка ${item.hardEdge.toFixed(2)}`}`,
      );
    }
    lines.push("");
  };
  renderTier("Жёсткие находки", tiers.hard);
  renderTier("Мягкие находки", tiers.soft);

  pushListSection(
    lines,
    "Вопросы без ответа",
    unanswered,
    (item) =>
      `\`${item.scenario}/${item.screen} [${item.viewport}]\`: ${item.questionLabel} (${item.questionId})`,
  );
  pushListSection(
    lines,
    "Ошибки модели",
    tiers.errors,
    (record) =>
      `\`${record.screen.scenario}/${record.screen.screen} [${record.screen.viewport}]\`: ${record.error}`,
  );
  pushListSection(
    lines,
    "Вне тест-модели (не экзаменованы)",
    skipped,
    (frame) =>
      `\`${frame.scenario}/${frame.screen} [${frame.viewport}/${frame.locale}]\` — ${basename(frame.file)}`,
  );
  return `${lines.join("\n")}\n`;
}
