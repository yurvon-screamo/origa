/**
 * ci.yml parsing for the CI matrix guard: the matrix groups, the
 * `case "${{ matrix.group }}"` arms and their single `--grep` pattern
 * each, plus the structural cross-checks between the two lists.
 */

/**
 * @param {string} ciYml @param {(message: string) => void} fail
 * @returns {{groupPatterns: Map<string, string>}}
 */
export function parseMatrix(ciYml, fail) {
  const matrixBlock = ciYml.match(
    /matrix:\s*\n\s*group:\s*\n((?:\s*-\s+[\w-]+\s*\n)+)/,
  );
  const matrixGroups = matrixBlock
    ? [...matrixBlock[1].matchAll(/-\s+([\w-]+)/g)].map((m) => m[1])
    : [];
  if (matrixGroups.length === 0)
    fail(
      "could not parse `matrix.group` entries from ci.yml (unexpected format)",
    );

  const caseBlock = ciYml.match(
    /case "\$\{\{ matrix\.group \}\}" in([\s\S]*?)\n\s*esac/,
  );
  const caseLabels = caseBlock
    ? [...caseBlock[1].matchAll(/^\s*([\w-]+)\)\s*$/gm)].map((m) => m[1])
    : [];
  if (caseLabels.length === 0)
    fail(
      'could not parse `case "${{ matrix.group }}"` arms from ci.yml (unexpected format)',
    );

  // Per-arm extraction (not two parallel arrays): a grep is attributed to
  // the arm block it lives in, so two greps in one arm and none in another
  // produce an explicit "arm without grep" violation instead of silently
  // shifting the group mapping.
  const armBlocks = caseBlock
    ? caseBlock[1].split(/^\s*([\w-]+)\)\s*$/m).slice(1)
    : [];
  const groupPatterns = new Map();
  for (let i = 0; i + 1 < armBlocks.length; i += 2) {
    const label = armBlocks[i];
    const greps = [...armBlocks[i + 1].matchAll(/--grep "([^"]+)"/g)].map(
      (m) => m[1],
    );
    if (greps.length !== 1) {
      fail(
        `case arm "${label}" must carry exactly one --grep, found ${greps.length}`,
      );
      continue;
    }
    groupPatterns.set(label, greps[0]);
  }

  // Structural validation: every arm must bind to a declared group and own a grep.
  const labelSet = new Set(caseLabels);
  for (const group of matrixGroups)
    if (!labelSet.has(group))
      fail(`matrix group "${group}" has no case arm in ci.yml`);
  for (const label of caseLabels)
    if (!matrixGroups.includes(label))
      fail(`case arm "${label}" is not a declared matrix group in ci.yml`);

  for (const [label, pattern] of groupPatterns) {
    try {
      new RegExp(pattern);
    } catch (error) {
      fail(`group "${label}" has an invalid --grep regex: ${error.message}`);
    }
  }
  return { groupPatterns };
}
