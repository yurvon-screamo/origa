import type { RegistryShot } from "./registry.ts";

/**
 * Renders the human-readable index of the registry.
 *
 * The index is a view, not a source: the JSON files in `shots/` own the
 * data, and this file is regenerated from them.
 */
export function renderIndex(entries: RegistryShot[]): string {
  // The identity of a row, not its capture time. Re-shooting one screen must
  // never reorder the rows of every other screen in a parallel PR.
  const sorted = [...entries].sort((left, right) => {
    for (const key of ["scenario", "screen", "viewport", "locale"] as const) {
      if (left[key] < right[key]) return -1;
      if (left[key] > right[key]) return 1;
    }
    return 0;
  });

  const lines: string[] = [
    "# Свежие скрины приложения",
    "",
    "<!-- Сгенерировано: npm run shots -- index. Не редактировать вручную. -->",
    "",
    "Реестр захватов интерфейса: что снято, когда, из какого коммита и по какой ссылке.",
    "Источник данных — `docs/ui-screenshots/shots/*.json`.",
    "Базовые PNG для diffs в PR: `docs/ui-screenshots/images/` (в гейт-PR их пишет `capture --base`; `shots -- store` — разовый локальный прогон).",
    "",
    "| Экран | Сценарий | Вьюпорт | Локаль | Размер | Снято | Коммит | Ссылка |",
    "| --- | --- | --- | --- | --- | --- | --- | --- |",
  ];

  for (const entry of sorted) {
    const link = entry.url ? `[png](${entry.url})` : "не загружен";
    lines.push(
      `| ${entry.screen} | ${entry.scenario} | ${entry.viewport} | ${entry.locale} | ${entry.width}×${entry.height} | ${entry.capturedAt} | ${entry.commit.slice(0, 8)} | ${link} |`,
    );
  }

  if (sorted.length === 0) {
    lines.push("| — | — | — | — | — | — | — | — |");
  }

  lines.push("");
  lines.push("## Как обновить");
  lines.push("");
  lines.push("```bash");
  lines.push(
    "cd end2end && npm run shots -- capture --scenario home --label issue-000 --upload",
  );
  lines.push("```");
  lines.push("");
  lines.push(
    "С правкой интерфейса съёмка идёт с proof: `capture --scenario ... --base origin/master --proof docs/store-screenshots/proofs/issue-<задача>.json`. " +
      "Реестр и эта таблица обновляются только для кадров, чьи пиксели изменились.",
  );
  return `${lines.join("\n")}\n`;
}
