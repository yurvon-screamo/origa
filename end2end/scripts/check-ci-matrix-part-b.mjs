// Part of `check-ci-matrix.mjs`, extracted without behavior change (uwuwu#3493).
import { readdir, readFile } from "node:fs/promises";
import {
  END2END_ROOT,
  REPO_ROOT,
  CI_YML_PATH,
  FEATURES_DIR,
  PW_CLI,
  violations,
  fail,
  KNOWN_FIXME,
  bddPkg,
  bddGenEntry,
  gen,
  listScenarioKeys,
} from "./check-ci-matrix-part-a.mjs";

export const featureFiles = (await readdir(FEATURES_DIR))
  .filter((name) => name.endsWith(".feature"))
  .sort();

export const expected = new Set();

export const actualFixme = new Set();

export const ciYml = await readFile(CI_YML_PATH, "utf8");

export const matrixBlock = ciYml.match(
  /matrix:\s*\n\s*group:\s*\n((?:\s*-\s+[\w-]+\s*\n)+)/,
);

export const matrixGroups = matrixBlock
  ? [...matrixBlock[1].matchAll(/-\s+([\w-]+)/g)].map((m) => m[1])
  : [];

export const caseBlock = ciYml.match(
  /case "\$\{\{ matrix\.group \}\}" in([\s\S]*?)\n\s*esac/,
);

export const caseLabels = caseBlock
  ? [...caseBlock[1].matchAll(/^\s*([\w-]+)\)\s*$/gm)].map((m) => m[1])
  : [];

export const armBlocks = caseBlock
  ? caseBlock[1].split(/^\s*([\w-]+)\)\s*$/m).slice(1)
  : [];

export const groupPatterns = new Map();

export const matchedBy = new Map();

export const groupSizes = [];

export const width = Math.max(...groupSizes.map(([name]) => name.length), 5);
