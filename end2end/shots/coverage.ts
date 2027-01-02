export type {
  CoverageIssue,
  CoverageKind,
  CoverageRow,
  CoverageStatus,
  ExclusionCode,
  StaticCheckInput,
} from "./coverage-types.ts";
export {
  checkStatic,
  matchesScreen,
  parseRoutePatterns,
} from "./coverage-checks.ts";
export type { ProofContext } from "./coverage-compare.ts";
export { compareManifest, resolveProofFile } from "./coverage-compare.ts";
export { formatCoverageReport, provedRows } from "./coverage-report.ts";
