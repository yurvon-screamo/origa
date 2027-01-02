import { existsSync } from "node:fs";
import { join } from "node:path";

import { verifyBakedUrls } from "./bundle-endpoints.ts";
import {
  readDistBundleChunks,
  readServedBundleChunks,
} from "./bundle-scan.ts";
import {
  APP_PORT,
  LOCAL_CDN_PORT,
  TRAILBASE_BASE_URL,
  TRAILBASE_PORT,
  derivedE2ePorts,
  type CdnSource,
  type E2ePorts,
  type ServeMode,
} from "./config.ts";
import { listOllamaModels } from "./examiner/d3.ts";
import { N4_PRESET_IDS, type PresetId } from "./presets/registry.ts";
import {
  hasAwsProfile,
  inspectFonts,
  isDistPoisoned,
  isInside,
  listListeners,
  probeColdBuild,
  probeCorpus,
  type CorpusProbe,
  type ListenerInfo,
} from "./probe.ts";

/** Facts the capture depends on. */
export interface PreflightFacts {
  serveMode: ServeMode;
  nodeModulesPresent: boolean;
  /** Branded fonts available: corpus sources (build) or baked bundle (dist). */
  fontsReady: boolean;
  /** Tokenizer dictionary present in the local corpus. */
  dictPresent: boolean;
  /** Built bundle still carries the trunk live-reload bridge. */
  distPoisoned: boolean;
  /** Bundle bytes the run will serve, chunked; null when not readable yet. */
  bakedChunks: string[] | null;
  /** No wasm32 debug artifacts — the first capture pays the full build. */
  coldBuild: boolean;
  /** Presets of the scenarios this run selected, from the inventory. */
  selectedPresets: readonly PresetId[];
  /** Derived port trio of this checkout — CI/override-independent. */
  derivedPorts: E2ePorts;
  /** TrailBase endpoint declared by the harness ports. */
  expectedTrailbaseUrl: string;
  corpusProbe: CorpusProbe | null;
  listeners: ListenerInfo[];
  appBaseUrl: string;
  cdnBaseUrl: string;
  cdnCacheDir: string | null;
  /** Root of the checkout the capture belongs to. */
  repoRoot: string;
  /** `null` when the run does not upload. */
  awsProfilePresent: boolean | null;
  /** The e2e stack has the admin password of the fixture. */
  adminPasswordConfigured: boolean;
  outDirInsideRepo: boolean;
  /** The run examines captures with d3; null facts mean Ollama is unreachable. */
  examinerEnabled: boolean;
  examModelTag: string;
  ollamaUrl: string;
  /** `null` — Ollama unreachable (an error when the run examines). */
  ollamaModels: string[] | null;
}

export interface PreflightReport {
  errors: string[];
  warnings: string[];
  info: string[];
}

export interface PreflightOptions {
  /** Presets of the scenarios the run selected (`--scenario` ids). */
  selectedPresets?: readonly PresetId[];
  serveMode: ServeMode;
  end2endRoot: string;
  repoRoot: string;
  distDir: string;
  manifestPath: string;
  appBaseUrl: string;
  cdnSource: CdnSource;
  outDir: string;
  upload: boolean;
  examine: boolean;
  examModelTag: string;
  ollamaUrl: string;
}

/**
 * Turns the collected facts into the report.
 *
 * Pure on purpose: the verdicts are the part worth unit-testing, the
 * probing around them is environment noise.
 */
export function evaluatePreflight(facts: PreflightFacts): PreflightReport {
  const errors: string[] = [];
  const warnings: string[] = [];

  errors.push(...checkToolchain(facts));
  errors.push(...checkBundle(facts));
  warnings.push(...checkColdBuild(facts));
  warnings.push(...checkDebugPresets(facts));
  warnings.push(...checkCorpus(facts));
  errors.push(...checkPorts(facts));
  errors.push(...checkUpload(facts));
  errors.push(...checkOutput(facts));
  errors.push(...checkExaminer(facts));

  return { errors, warnings, info: describe(facts) };
}

/** What the run is about to photograph. */
function describe(facts: PreflightFacts): string[] {
  return [
    `Режим сборки: ${facts.serveMode === "dist" ? "готовый dist" : "сборка из исходников"}`,
    `Приложение: ${facts.appBaseUrl}`,
    `TrailBase: ${facts.expectedTrailbaseUrl}`,
    `CDN: ${facts.cdnBaseUrl}`,
    `Корпус: ${facts.cdnCacheDir ?? "локального корпуса нет — контент с прод-CDN"}`,
    ...(facts.bakedChunks
      ? ["Бандл: прочитан, проверка портов выполнена"]
      : []),
  ];
}

/** The dependencies of the run itself. */
function checkToolchain(facts: PreflightFacts): string[] {
  const errors: string[] = [];
  if (!facts.nodeModulesPresent) {
    errors.push(
      "end2end/node_modules отсутствует — выполните `npm ci` в end2end/",
    );
  }
  if (!facts.adminPasswordConfigured) {
    errors.push(
      "ORIGA_ADMIN_PASSWORD не задан — нужен файл end2end/.env (он в .gitignore: скопируй из основного чекаута) или переменная окружения",
    );
  }
  return errors;
}

/**
 * The bundle that is about to be photographed.
 *
 * Without the branded fonts the screenshots would be sans-serif, and a
 * poisoned bundle breaks the WASM load mid-capture.
 */
function checkBundle(facts: PreflightFacts): string[] {
  const errors: string[] = [];
  if (facts.bakedChunks !== null) {
    errors.push(
      ...verifyBakedUrls(
        facts.bakedChunks,
        {
          trailbaseUrl: facts.expectedTrailbaseUrl,
          cdnBaseUrl: facts.cdnBaseUrl,
        },
        facts.derivedPorts,
      ),
    );
  }
  if (facts.serveMode === "build") {
    if (!facts.fontsReady) {
      errors.push(
        "в локальном корпусе нет шрифтов — бандл соберётся без @font-face (sans-serif). " +
          "Реестр шрифтов билда build.rs читает из корпуса ($ORIGA_CDN_DIR or ~/origa-cdn, " +
          "ORIGA_CDN_CACHE_DIR параметризует раздачу контента shot-харнесом): " +
          "скопируйте шрифты в корпус (corpus/fonts/)",
      );
    }
    return errors;
  }
  if (facts.distPoisoned) {
    errors.push(
      "origa_ui/dist/index.html содержит trunk live-reload мост — статическая раздача рвёт загрузку WASM. " +
        "Пересоберите: `cd origa_ui && trunk build --release`",
    );
  }
  if (!facts.fontsReady) {
    errors.push(
      "в собранном бандле нет @font-face для Cormorant или woff2-файлов — скрины будут в sans-serif",
    );
  }
  return errors;
}

/**
 * Measured cold `trunk build` of uwuwu#2556 slice 1 (this tree). The
 * wording stays approximate on purpose: another machine differs.
 */
const COLD_BUILD_ESTIMATE = "порядка 4–5 минут (замер uwuwu#2556: 261 с)";

/**
 * The cold tree (uwuwu#2556): a warning, never an error — the capture
 * stays legal, it just spends its first minutes compiling. The warm-up
 * command carries the same env pair the webServer injects
 * (`TRAILBASE_URL`, `ORIGA_CDN_BASE_URL`) and the debug profile of
 * `trunk serve`: warming up without the pair bakes production URLs
 * (the manual-`trunk serve` incident in end2end/AGENTS.md).
 */
function checkColdBuild(facts: PreflightFacts): string[] {
  if (facts.serveMode !== "build" || !facts.coldBuild) return [];
  return [
    `холодное дерево: первая сборка захвата может занять ${COLD_BUILD_ESTIMATE}; ` +
      `прогреть отдельно: cd origa_ui && ` +
      `TRAILBASE_URL=${facts.expectedTrailbaseUrl} ` +
      `ORIGA_CDN_BASE_URL=${facts.cdnBaseUrl} trunk build; ` +
      "захват на холодном дереве остаётся легальным; " +
      "быстрее снять через release-dist: cd origa_ui && " +
      `TRAILBASE_URL=${facts.expectedTrailbaseUrl} ` +
      `ORIGA_CDN_BASE_URL=${facts.cdnBaseUrl} trunk build --release, ` +
      "затем SHOT_SERVE=dist npm run shots -- capture …",
  ];
}

/**
 * A build-mode capture whose selected scenarios carry an N4-import
 * preset (origa#2808): in a debug WASM the import can hang for over an
 * hour before the driver budget notices (incident origa#2729:
 * `due-corpus`, >1 h of silence on the «сценарии» stage). A warning,
 * never an error — the capture stays legal; the message names only
 * the selected presets of the class and carries the release-dist
 * recipe with this checkout's derived trio, independent of `CI`.
 */
function checkDebugPresets(facts: PreflightFacts): string[] {
  if (facts.serveMode !== "build") return [];
  const n4 = new Set<string>(N4_PRESET_IDS);
  const hit = [...new Set(facts.selectedPresets)].filter((preset) =>
    n4.has(preset),
  );
  if (hit.length === 0) return [];
  const { derivedPorts } = facts;
  return [
    `пресеты ${hit.join(", ")} с N4-импортом в debug-WASM (build-режим) могут висеть >1 ч ` +
      "на стадии «сценарии» — захват остаётся легальным, но для preset-сценариев локально надёжнее release-dist: " +
      `cd origa_ui && TRAILBASE_URL=http://localhost:${derivedPorts.trailbase} ` +
      `ORIGA_CDN_BASE_URL=http://localhost:${derivedPorts.cdn} trunk build --release; ` +
      "затем SHOT_SERVE=dist npm run shots -- capture …",
  ];
}

/** The corpus the app reads its content from. */
function checkCorpus(facts: PreflightFacts): string[] {
  const warnings: string[] = [];
  if (facts.serveMode === "build" && !facts.dictPresent) {
    warnings.push(
      "нет cdn/dictionaries/sudachidict-20260723/ — токенизатор не будет работать (влияет на разбор слов)",
    );
  }
  if (facts.corpusProbe && !facts.corpusProbe.present) {
    warnings.push(
      `локальный корпус отстаёт: нет ${facts.corpusProbe.path} — на экране будет контент старше деплоя`,
    );
  }
  return warnings;
}

/**
 * The servers of the run.
 *
 * A listener from another checkout is a stranger that would steal our
 * derived port. The runners now refuse to reuse a foreign server and the
 * harness fails the run before start — this probe reports who holds the
 * port and gives the remedy instead of letting the failure be silent.
 *
 * The CDN port belongs to the run only with a local corpus: without one
 * the content comes from the production CDN and the port is never bound,
 * so a stranger there is harmless.
 */
function checkPorts(facts: PreflightFacts): string[] {
  const errors: string[] = [];
  const reportedPorts = new Set<string>();
  for (const listener of facts.listeners) {
    if (listener.pid === null || listener.cwd === null) continue;
    if (isInside(listener.cwd, facts.repoRoot)) continue;
    if (listener.port === LOCAL_CDN_PORT && facts.cdnCacheDir === null)
      continue;
    // A dual-stack process holds two sockets of one port, and the probe
    // reports both. Collapse that duplicate, but keep the verdicts for
    // different ports of the same process: each has its own consequence.
    const portKey = `${listener.port}:${listener.pid}`;
    if (reportedPorts.has(portKey)) continue;
    reportedPorts.add(portKey);

    let reason: string;
    if (listener.port === LOCAL_CDN_PORT) {
      reason =
        "локальный корпус будет раздаваться чужим сервисом — приложение потянет контент у него. " +
        "Задайте E2E_CDN_PORT=<свободный> или остановите свой процесс";
    } else if (listener.port === APP_PORT) {
      reason =
        "playwright упадёт до старта: чужой сервер не переиспользуется. " +
        "Задайте E2E_APP_PORT=<свободный> или остановите свой процесс";
    } else {
      reason =
        "TrailBase не сможет привязать свой порт. " +
        "Задайте E2E_TRAILBASE_PORT=<свободный> или остановите свой процесс";
    }
    errors.push(
      `порт ${listener.port} занят процессом из ${listener.cwd} — ${reason}`,
    );
  }
  return errors;
}

/** The upload needs a profile — a missing one must fail before the run. */
function checkUpload(facts: PreflightFacts): string[] {
  if (facts.awsProfilePresent !== false) return [];
  return [
    "профиль AWS origa-t3 не найден в ~/.aws/credentials — заливка в CDN невозможна",
  ];
}

/** The images must not land in the repository. */
function checkOutput(facts: PreflightFacts): string[] {
  if (!facts.outDirInsideRepo) return [];
  return [
    "каталог вывода внутри репозитория — PNG попадут в историю git (решение #797: скрины в git не коммитим)",
  ];
}

/**
 * The exam needs a local Ollama with the decision model pulled.
 *
 * A missing model or a dead Ollama must fail the run before a pixel is
 * written: a silent skip would look like «no defects found».
 */
function checkExaminer(facts: PreflightFacts): string[] {
  if (!facts.examinerEnabled) return [];
  if (facts.ollamaModels === null) {
    return [
      `Ollama недоступен по ${facts.ollamaUrl} — прогон --examine невозможен (ollama serve)`,
    ];
  }
  if (!facts.ollamaModels.includes(facts.examModelTag)) {
    return [
      `модель ${facts.examModelTag} не скачана — выполните ollama pull ${facts.examModelTag}`,
    ];
  }
  return [];
}

/**
 * Reads the endpoints baked into the bundle the run will serve.
 *
 * A dist run reads `origa_ui/dist` directly: the static server starts only
 * inside Playwright, after this check. A build run asks the running server;
 * when it is not up yet, the capture re-checks before the first pixel.
 */
async function probeBundleUrls(
  options: PreflightOptions,
): Promise<string[] | null> {
  try {
    if (options.serveMode === "dist") {
      return await readDistBundleChunks(options.distDir);
    }
    return await readServedBundleChunks(
      options.appBaseUrl,
      AbortSignal.timeout(3000),
    );
  } catch {
    return null;
  }
}

/** Collects the facts and evaluates them. */
export async function runPreflight(
  options: PreflightOptions,
): Promise<PreflightReport> {
  const { cdnSource } = options;
  const fonts = inspectFonts(process.env.ORIGA_CDN_DIR, options.distDir);
  const bakedChunks = await probeBundleUrls(options);
  const corpusProbe =
    cdnSource.cacheDir === null
      ? null
      : probeCorpus(options.manifestPath, cdnSource.cacheDir);

  const listeners = (
    await Promise.all(
      [APP_PORT, LOCAL_CDN_PORT, TRAILBASE_PORT].map((port) =>
        listListeners(port),
      ),
    )
  ).flat();

  // A dead Ollama is only an error when the run examines; the probe
  // still reports null so the verdicts stay pure and testable.
  const ollamaModels = options.examine
    ? await listOllamaModels(options.ollamaUrl).catch(() => null)
    : null;

  const facts: PreflightFacts = {
    serveMode: options.serveMode,
    nodeModulesPresent: existsSync(join(options.end2endRoot, "node_modules")),
    fontsReady:
      options.serveMode === "build" ? fonts.sourcePresent : fonts.bakedInBundle,
    dictPresent:
      cdnSource.cacheDir !== null &&
      existsSync(
        join(cdnSource.cacheDir, "dictionaries", "sudachidict-20260723"),
      ),
    distPoisoned:
      options.serveMode === "dist" && isDistPoisoned(options.distDir),
    coldBuild:
      options.serveMode === "build" ? probeColdBuild(options.repoRoot) : false,
    selectedPresets: options.selectedPresets ?? [],
    derivedPorts: derivedE2ePorts(options.repoRoot),
    bakedChunks,
    expectedTrailbaseUrl: TRAILBASE_BASE_URL,
    corpusProbe,
    listeners,
    appBaseUrl: options.appBaseUrl,
    cdnBaseUrl: cdnSource.baseUrl,
    cdnCacheDir: cdnSource.cacheDir,
    repoRoot: options.repoRoot,
    awsProfilePresent: options.upload ? hasAwsProfile("origa-t3") : null,
    adminPasswordConfigured: Boolean(process.env.ORIGA_ADMIN_PASSWORD),
    outDirInsideRepo: isInside(options.outDir, options.repoRoot),
    examinerEnabled: options.examine,
    examModelTag: options.examModelTag,
    ollamaUrl: options.ollamaUrl,
    ollamaModels,
  };

  return evaluatePreflight(facts);
}
