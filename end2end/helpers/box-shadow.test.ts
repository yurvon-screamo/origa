import assert from "node:assert/strict";
import { describe, it } from "node:test";

import { parseShadowLayers } from "./box-shadow.ts";

describe("parseShadowLayers", () => {
  it("reads the single hard offset of the canonical focus indicator", () => {
    const layers = parseShadowLayers("rgb(38, 38, 34) 4px 4px 0px 0px");
    assert.equal(layers.length, 1);
    assert.deepEqual(layers[0], { x: 4, y: 4, blur: 0 });
  });

  it("keeps color-function commas inside one layer", () => {
    const layers = parseShadowLayers(
      "rgba(38, 38, 34, 0.5) 4px 4px 0px 0px, rgb(166, 93, 63) 0px 0px 0px 2px",
    );
    assert.equal(layers.length, 2);
    assert.deepEqual(layers[0], { x: 4, y: 4, blur: 0 });
    assert.deepEqual(layers[1], { x: 0, y: 0, blur: 0 });
  });

  it("reads modern color syntax with a slash alpha", () => {
    const layers = parseShadowLayers(
      "color(srgb 0.15 0.15 0.13 / 0.6) 4px 4px 0px 0px",
    );
    assert.equal(layers.length, 1);
    assert.deepEqual(layers[0], { x: 4, y: 4, blur: 0 });
  });

  it("parses none and spread-only rings", () => {
    assert.deepEqual(parseShadowLayers("none"), []);
    const ring = parseShadowLayers("rgb(166, 93, 63) 0px 0px 0px 2px");
    assert.equal(ring.length, 1);
    assert.equal(ring[0].x, 0);
    assert.equal(ring[0].y, 0);
    assert.equal(ring[0].blur, 0);
  });
});
