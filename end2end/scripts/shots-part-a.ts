// Part of `shots.ts`, extracted without behavior change (uwuwu#3493).
import { execFile, execFileSync, spawn } from "node:child_process";
import { promisify } from "node:util";
import { join } from "node:path";
import {
  readStoreProof,
  staleProofReason,
  type ProofScope,
} from "../shots/proof.ts";
import { assertCaptureFlags } from "./shots-flags.ts";
import {
  APP_PORT,
  SERVE_MODE,
  TRAILBASE_BASE_URL,
  defaultRunDir,
  resolveCdnSource,
} from "../shots/config.ts";
import {
  DEFAULT_VIEWPORTS,
  VIEWPORTS,
  type ViewportTag,
} from "../shots/viewports.ts";
import type { Options } from "./shots";

export const run = promisify(execFile);

export function parseOptions(argv: string[]): Options {
  assertCaptureFlags(argv, process.argv[2]);
  // A flag may be repeated: `--scenario a --scenario b` means both.
  const values = new Map<string, string[]>();
  const flags = new Set<string>();
  for (let index = 0; index < argv.length; index++) {
    const argument = argv[index];
    if (!argument.startsWith("--")) continue;
    const [key, inline] = argument.slice(2).split("=");
    const value =
      inline ?? (argv[index + 1]?.startsWith("--") ? undefined : argv[++index]);
    if (value === undefined) {
      flags.add(key);
      continue;
    }
    values.set(key, [...(values.get(key) ?? []), value]);
  }

  const last = (key: string): string | undefined => values.get(key)?.at(-1);
  const all = (key: string): string[] => values.get(key) ?? [];

  const scenario = all("scenario")
    .flatMap((value) => value.split(","))
    .map((value) => value.trim())
    .filter(Boolean);
  const requestedViewports = all("viewports")
    .flatMap((value) => value.split(","))
    .map((value) => value.trim())
    .filter(Boolean) as ViewportTag[];
  for (const viewport of requestedViewports) {
    if (!(viewport in VIEWPORTS)) {
      throw new Error(
        `Unknown viewport "${viewport}". Known: ${Object.keys(VIEWPORTS).join(", ")}`,
      );
    }
  }
  const label =
    last("label") ?? `shots-${new Date().toISOString().replace(/[:.]/g, "-")}`;
  if (!/^[A-Za-z0-9._-]+$/.test(label)) {
    // The label becomes a directory name and a part of the S3 key.
    throw new Error(
      `Invalid label "${label}" — only letters, digits, dot, underscore and dash are allowed`,
    );
  }

  return {
    scenario,
    viewports:
      requestedViewports.length > 0 ? requestedViewports : DEFAULT_VIEWPORTS,
    locale: last("locale"),
    out: last("out") ?? defaultRunDir(label),
    label,
    upload: flags.has("upload"),
    baseUrl: last("base-url"),
    registry: !flags.has("no-registry"),
    examine: flags.has("examine"),
    examModel: last("exam-model") ?? process.env.OLLAMA_MODEL ?? "d3:2b",
    fileIssues: flags.has("file-issues"),
    run: last("run"),
    runProvided: flags.has("run") || values.has("run"),
    staticFiles: all("file")
      .flatMap((value) => value.split(","))
      .map((value) => value.trim())
      .filter(Boolean),
    canary: flags.has("canary"),
    canaryOnly: flags.has("canary-only"),
    shard: last("shard"),
    examHard: flags.has("hard"),
    examHardMargin: last("hard-margin")
      ? Number(last("hard-margin"))
      : undefined,
    examChoiceHard: flags.has("choice-hard"),
    concurrency: last("concurrency") ? Number(last("concurrency")) : 1,
    allowEmpty: flags.has("allow-empty"),
    base: last("base"),
    proof: last("proof"),
    scope: last("scope") as ProofScope | undefined,
    frames: all("frame")
      .flatMap((value) => value.split(","))
      .map((value) => value.trim())
      .filter(Boolean),
    captureTimeout: last("capture-timeout-ms"),
  };
}
