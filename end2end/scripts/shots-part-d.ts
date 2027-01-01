// Part of `shots.ts`, extracted without behavior change (uwuwu#3493).
import { execFile, execFileSync, spawn } from "node:child_process";
import { mkdir, readdir, readFile, writeFile } from "node:fs/promises";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import {
  readStoreProof,
  staleProofReason,
  type ProofScope,
} from "../shots/proof.ts";
import { listDescriptors } from "../shots/inventory.generated.ts";
import {
  foreignManifestReason,
  type ShotEntry,
  type ShotManifest,
} from "../shots/manifest.ts";
import type { Options, ProofCommits } from "./shots";

export const repoRoot = fileURLToPath(new URL("../..", import.meta.url));

export function headCommit(): string {
  try {
    return execFileSync("git", ["rev-parse", "HEAD"], {
      cwd: repoRoot,
      encoding: "utf-8",
    }).trim();
  } catch {
    return "unknown";
  }
}

export function listCommand(): number {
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

export async function proofCommits(options: Options): Promise<ProofCommits> {
  let baseCommit = "";
  if (options.base) {
    try {
      baseCommit = execFileSync(
        "git",
        ["-C", repoRoot, "rev-parse", "--verify", options.base],
        { encoding: "utf-8" },
      ).trim();
    } catch {
      throw new Error(`--base: неизвестный ref ${options.base}`);
    }
  }
  const captureCommit = headCommit();
  if (options.base && !/^[0-9a-f]{40}$/.test(baseCommit)) {
    throw new Error(`--base: не удалось получить коммит ref ${options.base}`);
  }
  if (options.proof && !/^[0-9a-f]{40}$/.test(captureCommit)) {
    throw new Error("--proof требует чекаута с известным HEAD");
  }
  if (options.proof) {
    const previous = await readStoreProof(join(repoRoot, options.proof));
    const reason = staleProofReason(
      previous,
      captureCommit,
      baseCommit,
      options.scope ?? "full",
    );
    if (reason) {
      throw new Error(
        `Proof ${options.proof} ${reason}. ` +
          "Delete the old proof file before recapturing.",
      );
    }
  }
  return { baseCommit, captureCommit };
}

export async function readRunManifests(
  outDir: string,
): Promise<ShotManifest[]> {
  let files: string[];
  try {
    files = await readdir(outDir);
  } catch (error) {
    if ((error as NodeJS.ErrnoException).code === "ENOENT") return [];
    throw error;
  }
  const manifests: ShotManifest[] = [];
  for (const file of files.filter(
    (name) => name.startsWith("manifest.") && name.endsWith(".json"),
  )) {
    manifests.push(
      JSON.parse(await readFile(join(outDir, file), "utf-8")) as ShotManifest,
    );
  }
  return manifests;
}
