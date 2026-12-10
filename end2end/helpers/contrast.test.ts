import assert from "node:assert/strict";
import { describe, it } from "node:test";

import { contrastRatio } from "./contrast.ts";

describe("contrastRatio", () => {
  it("matches the WCAG 2.1 black-on-white reference", () => {
    assert.equal(
      Math.round(contrastRatio("rgb(0, 0, 0)", "rgb(255, 255, 255)")),
      21,
    );
  });

  it("marks the pale FSRS label on aged paper as unreadable", () => {
    const ratio = contrastRatio("rgb(154, 149, 144)", "rgb(237, 232, 221)");
    assert.ok(ratio < 4.5, `expected a failing label, got ${ratio}`);
  });

  it("accepts the muted token on the card paper", () => {
    const ratio = contrastRatio("rgb(107, 102, 90)", "rgb(253, 251, 247)");
    assert.ok(ratio >= 4.5, `expected a readable label, got ${ratio}`);
  });

  it("rejects a translucent color instead of treating it as opaque", () => {
    assert.throws(
      () => contrastRatio("rgba(0, 0, 0, 0.5)", "rgb(255, 255, 255)"),
      /translucent/,
    );
  });
});
