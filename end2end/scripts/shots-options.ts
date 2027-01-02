/**
 * CLI option parsing: `--key value`, `--key=value` and boolean flags,
 * with the repeated-flag accumulation the capture flags rely on.
 */
import { assertCaptureFlags } from "./shots-flags.ts";
import { defaultRunDir } from "../shots/config.ts";
import type { ProofScope } from "../shots/proof.ts";
import {
  DEFAULT_VIEWPORTS,
  VIEWPORTS,
  type ViewportTag,
} from "../shots/viewports.ts";

export interface Options {
  scenario: string[];
  viewports: ViewportTag[];
  locale?: string;
  out: string;
  label: string;
  upload: boolean;
  baseUrl?: string;
  /** Skip writing frames into the documentation contour (a throwaway capture). */
  registry: boolean;
  /** Examine every captured screen with the local d3 decision model. */
  examine: boolean;
  /** d3 model tag the exam runs on. */
  examModel: string;
  /** File a GitHub issue per finding (requires --upload for evidence links). */
  fileIssues: boolean;
  /** Capture directory whose manifests are compared with the inventory. */
  run?: string;
  /** True even when --run carries no value. */
  runProvided: boolean;
  /** exam-static: registry PNG files to examine (empty = the whole registry). */
  staticFiles: string[];
  /** exam-static: also examine the static canary fixtures. */
  canary: boolean;
  /** exam-static: examine only the canary fixtures (an empty PR selection). */
  canaryOnly: boolean;
  /** exam-static: `<index>/<total>` scenario shard. */
  shard?: string;
  /** exam-static: fail the run on hard-tier findings (default: informational). */
  examHard: boolean;
  /** exam-static: hard-tier margin above the question thresholds. */
  examHardMargin?: number;
  /** exam-static: treat choice mismatches as hard findings. */
  examChoiceHard: boolean;
  /** exam-static: bounded concurrency (local calibration; CI stays sequential). */
  concurrency: number;
  /** exam-static: an empty selection is a passing no-op (matrix shards). */
  allowEmpty: boolean;
  /** Git ref whose tracked frames are the comparison base. */
  base?: string;
  /** Store proof path, relative to the repository root. */
  proof?: string;
  /** Proof scope; full is the default for a capture against a base. */
  scope?: ProofScope;
  /** drop-published: frame keys whose published links are dropped. */
  frames: string[];
  /** capture: absolute driver budget override, milliseconds (raw). */
  captureTimeout?: string;
}

/** Parses `--key value`, `--key=value` and boolean flags. */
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
