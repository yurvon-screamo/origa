/**
 * Capture gates before any pixel is written: flag-combination
 * validation and proof-commit resolution (a stale proof refuses on
 * scope; per-frame verdicts replace per base).
 */
import { execFileSync } from "node:child_process";
import { join } from "node:path";

import { listDescriptors } from "../shots/inventory.generated.ts";
import { readStoreProof, staleProofReason } from "../shots/proof.ts";

import { headCommit, repoRoot } from "./shots-env.ts";
import type { Options } from "./shots-options.ts";

export function validateCaptureOptions(options: Options): string | null {
  const known = new Set(listDescriptors().map((descriptor) => descriptor.id));
  const unknown = options.scenario.filter((id) => !known.has(id));
  if (options.scenario.length === 0) {
    return "Укажите сценарий: --scenario <id>[,<id>]";
  }
  if (unknown.length > 0) {
    return `Неизвестные сценарии: ${unknown.join(", ")}. Известные: ${[...known].join(", ")}`;
  }
  if (options.fileIssues && !options.upload) {
    return "--file-issues требует --upload: ишью нужна публичная ссылка на скрин из CDN";
  }
  if (options.proof && !options.base) {
    return "--proof требует --base: proof сравнивает кадры с базовым ref";
  }
  if (options.base && !options.proof) {
    return "--base требует --proof: сравнение без proof не пишется в PR";
  }
  if (options.scope && !options.proof) {
    return "--scope требует --proof";
  }
  if (
    options.scope &&
    options.scope !== "full" &&
    options.scope !== "partial"
  ) {
    return "--scope принимает full или partial";
  }
  if (
    options.proof &&
    !/^docs\/store-screenshots\/proofs\/issue-\d+(?:-\d+)?\.json$/.test(
      options.proof,
    )
  ) {
    return "--proof должен быть docs/store-screenshots/proofs/issue-<номер задачи>[-<n>].json";
  }
  if (options.proof && !options.registry) {
    return "--proof несовместим с --no-registry: proof пишет кадры в документационный контур";
  }
  return null;
}

export interface ProofCommits {
  baseCommit: string;
  captureCommit: string;
}

/** Resolves both commits; a leftover proof refuses only on scope (per-frame verdicts replace per base). */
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
