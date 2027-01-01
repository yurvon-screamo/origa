#!/usr/bin/env node
export type { FiledCount, Options, ProofCommits }; // used by split siblings (uwuwu#3493)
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
import { execFile, execFileSync, spawn } from "node:child_process";
import { promisify } from "node:util";
import { mkdir, readdir, readFile, writeFile } from "node:fs/promises";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { config as loadDotenv } from "dotenv";

import { applySelectiveCapture } from "../shots/capture-selective.ts";
import {
  readStoreProof,
  staleProofReason,
  type ProofScope,
} from "../shots/proof.ts";
import { assertCaptureFlags } from "./shots-flags.ts";
import { localProofContext, runCoverage, runStore } from "./shots-commands.ts";
import { listDescriptors } from "../shots/inventory.generated.ts";
import { presetsOfScenarios } from "../shots/selected-presets.ts";
import {
  APP_PORT,
  SERVE_MODE,
  TRAILBASE_BASE_URL,
  defaultRunDir,
  resolveCdnSource,
} from "../shots/config.ts";
import { readExamRecords, resetExamTraces } from "../shots/examiner/examine.ts";
import { examStaticCommand } from "./shots-exam-static.ts";
import { regenerateInventory } from "./gen-inventory.ts";
import {
  collectFindings,
  collectUnanswered,
  renderIssueDraft,
  renderReport,
} from "../shots/examiner/report.ts";
import {
  foreignManifestReason,
  type ShotEntry,
  type ShotManifest,
} from "../shots/manifest.ts";
import { runPreflight } from "../shots/preflight.ts";
import {
  documentationDir,
  dropPublishedLinksFromInventory,
  mergeFrame,
  type UploadInfo,
} from "../shots/frames.ts";
import {
  DEFAULT_VIEWPORTS,
  VIEWPORTS,
  type ViewportTag,
} from "../shots/viewports.ts";
import {
  STAGE_DRIVER,
  STAGE_WEBSERVER,
  formatDuration,
  playwrightDriverCommand,
  resolveCaptureTimeout,
  watchDriver,
} from "../shots/driver-watch.ts";
import { run, parseOptions } from "./shots-part-a.ts";
import { validateCaptureOptions } from "./shots-part-b.ts";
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
import {
  dropPublishedCommand,
  writeCaptureEntries,
  runDriver,
  foreignRunDirectory,
} from "./shots-part-e.ts";
import {
  CDN_HOST,
  CDN_BUCKET,
  CDN_ENDPOINT,
  CDN_PROFILE,
  DEFAULT_APP_BASE_URL,
  storeCommand,
  reportCaptureEntries,
  captureRefusal,
  readManifestEntries,
  uploadEntry,
  renderMarkdown,
  usage,
} from "./shots-part-f.ts";
import { captureCommand } from "./shots-part-g.ts";
import { coverageCommand, main } from "./shots-part-h.ts";

loadDotenv({ path: join(end2endRoot, ".env"), override: true, quiet: true });

interface Options {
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

/**
 * The proof prologue (uwuwu#2555): drops the stale published links of the
 * named frames BEFORE the proof anchor, so the proof round itself leaves
 * the inventory untouched. Commit inventory.toml with the regenerated
 * projection, then run the proof capture.
 */

interface ProofCommits {
  baseCommit: string;
  captureCommit: string;
}

/** Resolves both commits; a leftover proof refuses only on scope (per-frame verdicts replace per base). */

/** Writes either a proof-selected or a full documentation update, never both. */

/** Renders the exam report, prints the summary and files issues when asked. */

interface FiledCount {
  created: number;
  skipped: number;
}

/** Files one issue per finding unless its fingerprint is already open. */

/**
 * Runs the Playwright driver that owns the browser session.
 *
 * The watch (shots/driver-watch.ts, uwuwu#2556) owns the driver's
 * stdout/stderr (stdin stays inherit), announces stages and heartbeats,
 * and enforces the absolute capture budget on the driver's own process
 * tree only. The spawn is detached on POSIX so the tree has one group
 * to kill; Windows kills the pid tree via taskkill.
 */

/**
 * Early refusal of a capture: invalid flag combination, or the run
 * directory already holds a foreign manifest (uwuwu#2728). The recipe
 * needs the exact run directory for the `--run` step, so it is printed
 * here — before preflight and the driver. `null` lets the capture run.
 */

/**
 * Refusal text when the run directory already holds a foreign manifest,
 * or `null` when the directory is empty or a legitimate re-run
 * (uwuwu#2728). Checked before preflight and the driver.
 */

/** Reads every per-scenario manifest of a run directory (empty when absent). */

/** Merges the per-scenario manifests the driver wrote. */

/**
 * Publishes a capture under a content-addressed key.
 *
 * The key carries the hash of the file: the same content keeps the same
 * URL, a changed capture gets a new one — an edge cache can never serve
 * a picture of an earlier build.
 */

/** The markdown block for a pull request body. */

process.exitCode = await main();
