// Part of `check-ci-matrix.mjs`, extracted without behavior change (uwuwu#3493).
import {
  featureFiles,
  expected,
  actualFixme,
  ciYml,
  matrixBlock,
  matrixGroups,
  caseBlock,
  caseLabels,
  armBlocks,
  groupPatterns,
  matchedBy,
  groupSizes,
  width,
} from "./check-ci-matrix-part-b.mjs";

export const labelSet = new Set(caseLabels);
