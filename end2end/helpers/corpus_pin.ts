/**
 * Decision for assertions that depend on enriched CDN content.
 *
 * `assert` means the content is observed and the assertion must run;
 * `fail` means the invariant would go unchecked while the pin expects the
 * content; `pinned-skip` is reachable only when an explicit fixtures PR
 * flipped the pin for the deploy window.
 */
export type EnrichedContentGate = "assert" | "fail" | "pinned-skip";

export function enrichedContentGate(
  pinExpectsContent: boolean,
  contentObserved: boolean,
): EnrichedContentGate {
  if (contentObserved) {
    return "assert";
  }
  return pinExpectsContent ? "fail" : "pinned-skip";
}
