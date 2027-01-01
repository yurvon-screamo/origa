import { resolve, sep } from "node:path";

import type { CoverageIssue, CoverageRow } from "./coverage-types.ts";
import { matchesScreen } from "./coverage-checks.ts";
import {
  readProof,
  sha256Hex,
  type ShotEntry,
  type ShotProof,
} from "./manifest.ts";
import { resolveProofFile, formatCoverageReport } from "./coverage-report-part-a.ts";
import { frameMatches, compareManifest } from "./coverage-report-part-b.ts";
import { provedRows } from "./coverage-report-part-c.ts";
export { provedRows };

export { compareManifest };

export { resolveProofFile, formatCoverageReport };


/** Everything the gate needs from the outside — no git, no browser inside. */
export interface ProofContext {
  readonly expectedCommit: string;
  readonly isAncestor: (commit: string, head: string) => boolean;
  readonly readPng: (file: string) => Promise<Buffer>;
  readonly proofRoot: string;
}

/** Resolves a manifest file inside the proof root, or rejects it. */




/** Compares a real capture with the inventory; every external fact is injected. */


/** A proof with mixed commits is invalid as a whole, not per row. */



