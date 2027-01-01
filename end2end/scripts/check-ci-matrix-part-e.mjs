// Per-group listing + invariants, extracted without behavior change (uwuwu#3493).
import {
  KNOWN_FIXME,
  fail,
  listScenarioKeys,
} from "./check-ci-matrix-part-a.mjs";

/** Lists scenarios per group pattern into matchedBy/groupSizes. */
export function listGroupMatches(groupPatterns, matchedBy, groupSizes) {
  for (const [group, pattern] of groupPatterns) {
    const keys = listScenarioKeys(pattern);
    groupSizes.push([group, keys.size]);
    for (const key of keys) {
      const owners = matchedBy.get(key) ?? [];
      owners.push(group);
      matchedBy.set(key, owners);
    }
  }
}

/** Asserts each scenario runs in exactly one group; KNOWN_FIXME inventory matches. */
export function checkMatrixInvariants(expected, matchedBy, actualFixme) {
  for (const [key, owners] of matchedBy) {
    if (!expected.has(key)) {
      fail(
        `group(s) ${owners.join(", ")} match an unknown scenario "${key}" — ` +
          `stale .features-gen or renamed scenario?`,
      );
    } else if (owners.length > 1) {
      fail(
        `scenario "${key}" runs in ${owners.length} groups: ${owners.join(", ")}`,
      );
    }
  }
  for (const key of expected) {
    if (!matchedBy.has(key)) fail(`DEAD scenario — no CI group runs "${key}"`);
  }

  // Known-fixme inventory: exact match with the tagged set.
  for (const key of actualFixme)
    if (!KNOWN_FIXME.has(key))
      fail(
        `new @fixme "${key}" — track it in an issue and add to KNOWN_FIXME in this script`,
      );
  for (const key of KNOWN_FIXME)
    if (!actualFixme.has(key))
      fail(
        `KNOWN_FIXME entry "${key}" is no longer tagged @fixme — remove the entry`,
      );
}
