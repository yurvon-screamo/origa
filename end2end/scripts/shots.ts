#!/usr/bin/env node
/**
 * The UI screenshot tool.
 *
 * One command captures the screens of a scenario, keeps the provenance and
 * (optionally) publishes the files to the CDN. Agents used to write a
 * bespoke Playwright script per pull request; this is the shared
 * replacement.
 *
 *   npm run shots -- list
 *   npm run shots -- capture --scenario home --label issue-808 [--upload]
 *
 * The CLI itself is a thin shell: it checks the environment, then hands
 * the work to the Playwright driver (`screenshots-spec/capture.spec.ts`),
 * which owns the browser session.
 */
import { join } from "node:path";

import { config as loadDotenv } from "dotenv";

import { localProofContext, runCoverage, runStore } from "./shots-commands.ts";
import { examStaticCommand } from "./shots-exam-static.ts";
import { regenerateInventory } from "./gen-inventory.ts";
import { listDescriptors } from "../shots/inventory.generated.ts";
import {
  documentationDir,
  dropPublishedLinksFromInventory,
} from "../shots/frames.ts";

import { captureCommand } from "./shots-capture.ts";
import { readManifestEntries } from "./shots-driver.ts";
import { end2endRoot, repoRoot } from "./shots-env.ts";
import { parseOptions, type Options } from "./shots-options.ts";

loadDotenv({ path: join(end2endRoot, ".env"), override: true, quiet: true });

function listCommand(): number {
  console.log(
    "Сценарии (каждый по умолчанию снимается в паре desktop+mobile; mobile-short снимается только явным --viewports mobile-short для строк инвентаря с этим тегом; --viewports сужает прогон):",
  );
  for (const descriptor of listDescriptors()) {
    console.log(
      `  ${descriptor.id.padEnd(20)} ${descriptor.title} — ${descriptor.route}`,
    );
  }
  return 0;
}

async function coverageCommand(options: Options): Promise<number> {
  if (options.runProvided && !options.run) {
    throw new Error("coverage --run needs a directory");
  }
  return await runCoverage(
    options,
    readManifestEntries,
    options.run ? localProofContext(options.run) : undefined,
  );
}

async function storeCommand(options: Options): Promise<number> {
  return await runStore(options, readManifestEntries);
}

/**
 * The proof prologue (uwuwu#2555): drops the stale published links of the
 * named frames BEFORE the proof anchor, so the proof round itself leaves
 * the inventory untouched. Commit inventory.toml with the regenerated
 * projection, then run the proof capture.
 */
async function dropPublishedCommand(options: Options): Promise<number> {
  if (options.frames.length === 0) {
    throw new Error(
      "drop-published требует --frame <ключ>[,<ключ>...]: ключи кадров, чьи published-ссылки снимаются до якоря proof",
    );
  }
  const dropped = await dropPublishedLinksFromInventory(
    documentationDir(repoRoot),
    options.frames,
  );
  await regenerateInventory(false);
  for (const key of dropped) {
    console.log(`Снята published-ссылка: ${key}`);
  }
  console.log(
    "Зафиксируйте inventory.toml вместе с inventory.generated.ts до proof-раунда.",
  );
  return 0;
}

function usage(): number {
  console.log(`Инструмент UI-скриншотов.

  npm run shots -- list
  npm run shots -- coverage [--run <outDir>]
  npm run shots -- capture --scenario <id>[,<id>] [options]
  npm run shots -- store --out <dir> [--run <dir>]   # deprecated: разовый локальный прогон, не для гейт-PR
  npm run shots -- exam-static [--file <png>...] [--shard <i>/<n>] [--canary-only] [--hard]
  npm run shots -- gen-inventory   # перегенерировать inventory.generated.ts из inventory.toml
  npm run shots -- drop-published --frame <key>[,<key>...]   # пролог proof: снять published-ссылки до якоря, затем коммит inventory+проекции

Опции exam-static (статический экзамен закоммиченного документационного контура, CI-контур):
  --file <png>         кадр контура (повторяемо или через запятую); без --file — весь контур
  --shard <i>/<n>      шард по сценариям для матрицы ночного прогона
  --canary             добавить статическую canary-выборку (canary-fixtures)
  --canary-only        только canary-выборка (пустая PR-выборка)
  --hard               падать на жёстких находках (по умолчанию информационный режим)
  --hard-margin <n>    запас жёсткого яруса над порогами вопросов
  --choice-hard        несовпадение choice — жёсткая находка
  --concurrency <n>    параллельных вызовов модели (калибровка; CI — 1)
  --allow-empty        пустая выборка — успешный no-op (матричные шарды)

Опция coverage --run сверяет инвентарь с манифестами прогона: печать harness в байтах PNG против HEAD по родству и между кадрами, sha256 файла, отрицательные записи. Поле commit в манифесте информационное.
Команда store (deprecated) копирует PNG прогона в end2end/documentation/features/<фича>/screenshots под стабильными именами — кадрам нужен диф в PR (разовый локальный прогон); штатный путь правки интерфейса — capture --base/--proof ниже.

Правка интерфейса идёт через capture --base origin/master --proof docs/store-screenshots/proofs/issue-<задача>.json: сравниваются пиксели с базовыми кадрами, кадры документационного контура обновляются только для изменившихся кадров, остальные файлы остаются байт-в-байт. Флаг --scope partial — только для PR без правки интерфейса.

Опции capture:
  --scenario <id>      сценарий из инвентаря (обязательно)
  --viewports <list>   desktop,mobile (по умолчанию оба); mobile-short — короткий экран 390x400 для строк инвентаря с этим тегом
  --locale <locale>   ru-RU или en-US (по умолчанию локаль сценария)
  --out <dir>          каталог файлов (по умолчанию /tmp/opencode/shots/<checkout-slug>/<label>)
  --label <label>      метка запуска, попадает в имя объекта CDN
  --base-url <url>     другой бандл (сборка before/after на другом порту)
  --base <ref>         базовый git ref для proof-съёмки (по умолчанию нет)
  --proof <path>       proof PR: docs/store-screenshots/proofs/issue-<n>.json
  --scope <full|partial>  объём proof (по умолчанию full)
  --upload             залить в CDN и напечатать ссылки
  --no-registry        не писать кадры в документационный контур (разовый прогон)
  --examine            экзамен каждого снятого экрана локальной d3 (shots/examiner)
  --exam-model <tag>   тег модели d3 (по умолчанию d3:2b)
  --file-issues        завести ишью по находкам (требует --upload; метка ai-manual-test)
  --capture-timeout-ms бюджет драйвера захвата, ms (env SHOT_CAPTURE_TIMEOUT_MS; по умолчанию APP_SERVER_TIMEOUT + 15 мин; сторож убивает только дерево драйвера)

Экзамен (pre-release manual testing): снимки существующих сценариев прогоняются
через локальную decision-модель d3 (Ollama, /v1/systemone) — статичные визуальные
дефекты: вёрстка, глифы, шрифты. Тест-модель экранов — shots/examiner/model.json.
Канарка экзаменатора: npm run exam:canary (нужен живой Ollama).

Переменные окружения сценариев: SHOT_WORD — слово для «word-examples» (あさ по умолчанию),
SHOT_BASE_URL — другая сборка (before/after на другом порту). SHOT_CAPTURE_TIMEOUT_MS —
бюджет драйвера захвата в ms (флаг --capture-timeout-ms важнее). OLLAMA_URL — Ollama
для --examine (по умолчанию http://localhost:11434).`);
  return 1;
}

async function main(): Promise<number> {
  const [command, ...rest] = process.argv.slice(2);
  try {
    switch (command) {
      case "list":
        return listCommand();
      case "coverage":
        return await coverageCommand(parseOptions(rest));
      case "store":
        return await storeCommand(parseOptions(rest));
      case "capture":
        return await captureCommand(parseOptions(rest));
      case "drop-published":
        return await dropPublishedCommand(parseOptions(rest));
      case "gen-inventory":
        await regenerateInventory(false);
        console.log("inventory.generated.ts перегенерирован из inventory.toml");
        return 0;
      case "exam-static":
        return await examStaticCommand(parseOptions(rest), {
          end2endRoot,
          repoRoot,
        });
      default:
        return usage();
    }
  } catch (error) {
    console.error(error instanceof Error ? error.message : String(error));
    return 1;
  }
}

process.exitCode = await main();
