import assert from "node:assert/strict";
import { test } from "node:test";

import { listDescriptors } from "./inventory.generated.ts";
import { presetsOfScenarios } from "./selected-presets.ts";

test("scenario ids resolve to their inventory presets, deduplicated", () => {
  const descriptors = listDescriptors();

  assert.deepEqual(
    presetsOfScenarios(descriptors, ["feedback-form", "home"]),
    ["due-corpus", descriptors.find((d) => d.id === "home")?.preset],
  );
  assert.deepEqual(
    presetsOfScenarios(descriptors, ["feedback-form", "feedback-form"]),
    ["due-corpus"],
  );
});

test("the phrase-listen scenario resolves to the phrase-listen preset", () => {
  assert.deepEqual(
    presetsOfScenarios(listDescriptors(), ["lesson-phrase-listen"]),
    ["phrase-listen"],
  );
});

test("unknown scenario ids contribute no preset", () => {
  assert.deepEqual(presetsOfScenarios(listDescriptors(), ["no-such-id"]), []);
  assert.deepEqual(presetsOfScenarios(listDescriptors(), []), []);
});
