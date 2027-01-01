// Part of `shots.ts`, extracted without behavior change (uwuwu#3493).
import { execFile, execFileSync, spawn } from "node:child_process";
import { join } from "node:path";
import { applySelectiveCapture } from "../shots/capture-selective.ts";
import {
  APP_PORT,
  SERVE_MODE,
  TRAILBASE_BASE_URL,
  defaultRunDir,
  resolveCdnSource,
} from "../shots/config.ts";
import { regenerateInventory } from "./gen-inventory.ts";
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
import {
  STAGE_DRIVER,
  STAGE_WEBSERVER,
  formatDuration,
  playwrightDriverCommand,
  resolveCaptureTimeout,
  watchDriver,
} from "../shots/driver-watch.ts";
import {
  end2endRoot,
  examReportCommand,
  fileFindings,
} from "./shots-part-c.ts";
import {
  repoRoot,
  headCommit,
  listCommand,
  proofCommits,
  readRunManifests,
} from "./shots-part-d.ts";
import type { Options, ProofCommits } from "./shots";

export async function dropPublishedCommand(options: Options): Promise<number> {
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

export async function writeCaptureEntries(
  options: Options,
  entries: ShotEntry[],
  uploads: Map<string, UploadInfo>,
  commits: ProofCommits,
): Promise<void> {
  if (options.proof && options.base) {
    const result = await applySelectiveCapture({
      repoRoot,
      baseRef: options.base,
      ...commits,
      proofPath: options.proof,
      scope: options.scope ?? "full",
      entries,
      uploadFor: (entry) => uploads.get(entry.file),
    });
    console.log(
      `\nProof: ${options.proof} — изменено кадров ${result.changed.length}, без изменений ${result.unchanged.length}`,
    );
    for (const key of result.changed) {
      console.log(
        result.restamps.includes(key)
          ? `  + ${key} (рестамп дайджеста, пиксели прежние)`
          : `  + ${key}`,
      );
    }
    // Bytes differ from the base, pixels do not (see png-pixels.ts).
    for (const line of result.noise) console.log(`  ~ ${line}`);
    // mergeFrame may have updated published links in inventory.toml;
    // the generated projection must follow in the same run, or the
    // documentation contract goes red until a manual gen-inventory.
    await regenerateInventory(false);
    return;
  }
  if (!options.registry) return;
  const docDir = documentationDir(repoRoot);
  for (const entry of entries) {
    await mergeFrame(docDir, entry, uploads.get(entry.file));
  }
  await regenerateInventory(false);
  console.log(
    `\nКадры обновлены в контуре: ${join(repoRoot, "end2end/documentation/features")}`,
  );
}

export async function runDriver(
  options: Options,
  appBaseUrl: string,
  cdnBaseUrl: string,
  ollamaUrl: string,
  captureTimeoutMs: number,
): Promise<number> {
  const driver = playwrightDriverCommand(end2endRoot);
  const child = spawn(
    driver.command,
    [
      ...driver.argsPrefix,
      "test",
      "--config=playwright.screenshots.config.ts",
      "capture.spec.ts",
    ],
    {
      cwd: end2endRoot,
      stdio: ["inherit", "pipe", "pipe"],
      detached: process.platform !== "win32",
      env: {
        ...process.env,
        SHOT_SCENARIOS: options.scenario.join(","),
        SHOT_OUT_DIR: options.out,
        SHOT_LABEL: options.label,
        SHOT_VIEWPORTS: options.viewports.join(","),
        SHOT_LOCALE: options.locale ?? "",
        SHOT_CDN_BASE_URL: cdnBaseUrl,
        SHOT_TRAILBASE_URL: TRAILBASE_BASE_URL,
        SHOT_COMMIT: headCommit(),
        E2E_APP_BASE_URL: appBaseUrl,
        ...(options.examine
          ? {
              SHOT_EXAMINE: "1",
              SHOT_EXAM_MODEL: options.examModel,
              SHOT_EXAM_OLLAMA_URL: ollamaUrl,
            }
          : {}),
      },
    },
  );
  const result = await watchDriver(child, {
    timeoutMs: captureTimeoutMs,
    // In build mode the driver always raises its own webServer on
    // APP_PORT — `--base-url` only repoints the user-facing base URL,
    // the cold build inside the driver still happens (review Low).
    initialStage: SERVE_MODE === "build" ? STAGE_WEBSERVER : STAGE_DRIVER,
  });
  return result.code;
}

export async function foreignRunDirectory(
  options: Options,
): Promise<string | null> {
  let manifests: ShotManifest[];
  try {
    manifests = await readRunManifests(options.out);
  } catch (error) {
    return (
      `каталог прогона ${options.out}: манифесты не читаются (${error instanceof Error ? error.message : String(error)}). ` +
      "Задайте новый --label/--out или удалите каталог."
    );
  }
  const head = headCommit();
  for (const manifest of manifests) {
    const reason = foreignManifestReason(manifest, options.label, head);
    if (reason) {
      return (
        `каталог прогона ${options.out} уже занят чужим прогоном: ${reason}. ` +
        "Задайте новый --label/--out или удалите каталог."
      );
    }
  }
  return null;
}
