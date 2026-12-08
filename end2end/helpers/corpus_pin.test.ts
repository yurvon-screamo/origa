import assert from "node:assert/strict";
import { describe, it } from "node:test";

import { enrichedContentGate } from "./corpus_pin.ts";

describe("enrichedContentGate", () => {
  it("asserts when the pinned content is observed", () => {
    assert.equal(enrichedContentGate(true, true), "assert");
  });

  it("fails when pinned content is missing", () => {
    assert.equal(enrichedContentGate(true, false), "fail");
  });

  it("skips only when the pin explicitly marks the deploy window", () => {
    assert.equal(enrichedContentGate(false, false), "pinned-skip");
    // A flipped pin never suppresses an assertion the corpus can satisfy.
    assert.equal(enrichedContentGate(false, true), "assert");
  });
});
