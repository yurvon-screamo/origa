import assert from "node:assert/strict";
import { describe, it } from "node:test";

import { LEFT_EDGE_TOLERANCE_PX, leftEdgeDeltaPx } from "./left-edge.ts";

describe("leftEdgeDeltaPx", () => {
  it("reports the raw delta of the flake pair as a failing static pair", () => {
    // The CI failure printed the edges rounded to one decimal
    // (518.3 / 517.0) and the raw received delta 1.25341796875; the
    // exact button edge behind that delta is 518.25341796875.
    const delta = leftEdgeDeltaPx(518.25341796875, 517.0);

    assert.equal(delta, 1.25341796875);
    assert.ok(
      delta > LEFT_EDGE_TOLERANCE_PX,
      `expected delta beyond tolerance, got ${delta}`,
    );
  });

  it("accepts a sub-pixel offset inside the tolerance", () => {
    const delta = leftEdgeDeltaPx(517.4, 517.0);

    assert.ok(
      delta <= LEFT_EDGE_TOLERANCE_PX,
      `expected delta within tolerance, got ${delta}`,
    );
  });

  it("rejects a shifted edge well beyond the tolerance", () => {
    const delta = leftEdgeDeltaPx(520.0, 517.0);

    assert.equal(delta, 3);
    assert.ok(
      delta > LEFT_EDGE_TOLERANCE_PX,
      `expected delta beyond tolerance, got ${delta}`,
    );
  });

  it("is symmetric in the two edges", () => {
    assert.equal(leftEdgeDeltaPx(517.0, 518.3), leftEdgeDeltaPx(518.3, 517.0));
  });
});
