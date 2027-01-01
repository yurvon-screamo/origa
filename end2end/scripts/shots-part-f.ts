// Part of `shots.ts`, extracted without behavior change (uwuwu#3493).
import { join } from "node:path";
import { localProofContext, runCoverage, runStore } from "./shots-commands.ts";
import {
  APP_PORT,
  SERVE_MODE,
  TRAILBASE_BASE_URL,
  defaultRunDir,
  resolveCdnSource,
} from "../shots/config.ts";
import {
  foreignManifestReason,
  type ShotEntry,
  type ShotManifest,
} from "../shots/manifest.ts";
import {
  documentationDir,
  dropPublishedLinksFromInventory,
  mergeFrame,
  type UploadInfo,
} from "../shots/frames.ts";
import { run, parseOptions } from "./shots-part-a.ts";
import { validateCaptureOptions } from "./shots-part-b.ts";
import {
  repoRoot,
  headCommit,
  listCommand,
  proofCommits,
  readRunManifests,
} from "./shots-part-d.ts";
import {
  dropPublishedCommand,
  writeCaptureEntries,
  runDriver,
  foreignRunDirectory,
} from "./shots-part-e.ts";
import type { Options } from "./shots";

export const CDN_HOST = "https://s3.origa.jp";

export const CDN_BUCKET = "origa";

export const CDN_ENDPOINT = "https://t3.storage.dev";

export const CDN_PROFILE = "origa-t3";

export const DEFAULT_APP_BASE_URL = `http://localhost:${APP_PORT}`;

export async function storeCommand(options: Options): Promise<number> {
  return await runStore(options, readManifestEntries);
}

export function reportCaptureEntries(
  entries: ShotEntry[],
  uploads: Map<string, UploadInfo>,
): void {
  console.log(`\nСнимки (${entries.length}):`);
  for (const entry of entries) {
    console.log(
      `  ${entry.scenario}/${entry.screen} [${entry.viewport}] ${entry.width}×${entry.height} ${entry.sha256.slice(0, 8)}`,
    );
  }
  if (uploads.size === entries.length && entries.length > 0) {
    console.log(`\n${renderMarkdown(entries, uploads)}`);
    return;
  }
  // Without an upload there is no link to paste into a pull request —
  // a markdown image with a local path would break there.
  console.log("\nЛокальные файлы (без --upload вставить в PR нельзя):");
  for (const entry of entries) console.log(`  ${entry.file}`);
}

export async function captureRefusal(options: Options): Promise<string | null> {
  const flagError = validateCaptureOptions(options);
  if (flagError) return flagError;
  console.log(`каталог прогона: ${options.out}`);
  return foreignRunDirectory(options);
}

export async function readManifestEntries(
  outDir: string,
): Promise<ShotEntry[]> {
  const entries: ShotEntry[] = [];
  for (const manifest of await readRunManifests(outDir)) {
    entries.push(...manifest.entries);
  }
  return entries;
}

export async function uploadEntry(
  entry: ShotEntry,
  label: string,
): Promise<UploadInfo> {
  const key = `pr-screenshots/${label}/${entry.scenario}--${entry.screen}--${entry.viewport}-${entry.sha256.slice(0, 8)}.png`;
  await run(
    "aws",
    [
      "s3",
      "cp",
      entry.file,
      `s3://${CDN_BUCKET}/${key}`,
      "--profile",
      CDN_PROFILE,
      "--endpoint-url",
      CDN_ENDPOINT,
      "--cache-control",
      "public,max-age=31536000,immutable",
      "--content-type",
      "image/png",
    ],
    { timeout: 120_000 },
  );
  return {
    url: `${CDN_HOST}/${key}`,
    sha256: entry.sha256,
    uploadedAt: new Date().toISOString(),
  };
}

export function renderMarkdown(
  entries: ShotEntry[],
  uploads: Map<string, UploadInfo>,
): string {
  return entries
    .map((entry) => {
      const label = `${entry.scenario}/${entry.screen} (${entry.viewport})`;
      const target = uploads.get(entry.file)?.url ?? entry.file;
      return `![${label}](${target})`;
    })
    .join("\n");
}

export function usage(): number {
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
