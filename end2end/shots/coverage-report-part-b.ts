// Part of `coverage-report.ts`, extracted without behavior change (uwuwu#3493).
import type { CoverageIssue, CoverageRow } from "./coverage-types.ts";
import { matchesScreen } from "./coverage-checks.ts";
import {
  readProof,
  sha256Hex,
  type ShotEntry,
  type ShotProof,
} from "./manifest.ts";
import {
  resolveProofFile,
  formatCoverageReport,
} from "./coverage-report-part-a.ts";
import type { ProofContext } from "./coverage-report";

export function frameMatches(
  entry: ShotEntry,
  row: CoverageRow,
  screen: string,
  viewport: string,
): boolean {
  return (
    entry.scenario === row.scenario &&
    entry.viewport === viewport &&
    matchesScreen(screen, entry.screen)
  );
}

export async function compareManifest(
  rows: readonly CoverageRow[],
  entries: readonly ShotEntry[],
  ctx: ProofContext,
): Promise<CoverageIssue[]> {
  const issues: CoverageIssue[] = [];
  const stamps = new Map<ShotEntry, ShotProof>();
  for (const entry of entries) {
    if (entry.file === "") continue;
    const absolute = resolveProofFile(ctx.proofRoot, entry.file);
    if (absolute === null) {
      issues.push({
        row: "manifest",
        problem: `frame outside --run: ${entry.file}`,
      });
      continue;
    }
    let png: Buffer;
    try {
      png = await ctx.readPng(absolute);
    } catch {
      issues.push({ row: "manifest", problem: `missing frame: ${entry.file}` });
      continue;
    }
    if (sha256Hex(png) !== entry.sha256) {
      issues.push({
        row: "manifest",
        problem: `sha256 mismatch: ${entry.file}`,
      });
      continue;
    }
    let proof: ShotProof | null;
    try {
      proof = readProof(png);
    } catch {
      issues.push({
        row: "manifest",
        problem: `corrupt proof chunk: ${entry.file}`,
      });
      continue;
    }
    if (proof === null) {
      issues.push({
        row: "manifest",
        problem: `frame without proof: ${entry.file}`,
      });
      continue;
    }
    if (proof.screen !== entry.screen) {
      issues.push({
        row: "manifest",
        problem: `screen stamp mismatch: ${entry.screen} ≠ ${proof.screen}`,
      });
    }
    if (!ctx.isAncestor(proof.commit, ctx.expectedCommit)) {
      issues.push({
        row: "manifest",
        problem: `proof commit ${proof.commit} is not an ancestor of HEAD ${ctx.expectedCommit}`,
      });
    }
    stamps.set(entry, proof);
  }

  const commits = new Set([...stamps.values()].map((proof) => proof.commit));
  if (commits.size > 1) {
    issues.push({
      row: "manifest",
      problem: `mixed commits in one proof: ${[...commits].sort().join(", ")}`,
    });
  }

  const proved = entries.filter((entry) => stamps.has(entry));
  const negatives = entries.filter((entry) => entry.file === "");
  for (const entry of negatives) {
    for (const row of rows) {
      if (
        row.status === "covered" &&
        row.scenario === entry.scenario &&
        row.screens.some((screen) => matchesScreen(screen, entry.screen))
      ) {
        issues.push({
          row: row.id,
          problem: `negative proof for screen "${entry.screen}": marker did not settle`,
        });
      }
    }
  }

  for (const row of rows) {
    if (row.status !== "covered" || !row.scenario) continue;
    for (const viewport of row.viewports) {
      for (const screen of row.screens) {
        if (
          !proved.some((entry) => frameMatches(entry, row, screen, viewport)) &&
          !negatives.some((entry) => frameMatches(entry, row, screen, viewport))
        ) {
          issues.push({
            row: row.id,
            problem: `no ${viewport} frame for screen "${screen}"`,
          });
        }
      }
    }
  }
  return issues;
}
