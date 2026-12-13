import assert from "node:assert/strict";
import { test } from "node:test";

import { descriptors } from "./inventory.generated.ts";
import { inventory } from "./inventory.generated.ts";

/**
 * The originally unreachable rows. A silent flip of one of them would
 * hide an unproved view; the coverage gate checks structure, so these
 * pins check outcome only.
 */
const COVERED_TARGETS = [
  "variation:lesson-example-audio",
  "variation:lesson-audio-recall",
  "variation:phrase-dash",
  // Reached by the product fix and the pinned hand of uwuwu#1854.
  "variation:lesson-phrase-listen",
] as const;

function row(id: string) {
  const found = inventory.find((entry) => entry.id === id);
  assert.ok(found, `inventory lost row ${id}`);
  return found;
}

test("the reached views stay covered in both viewports", () => {
  for (const id of COVERED_TARGETS) {
    const entry = row(id);
    assert.equal(entry.status, "covered", `${id} is no longer proved`);
    assert.deepEqual([...entry.viewports], ["desktop", "mobile"]);
  }

  assert.equal(
    row("variation:lesson-example-audio").screens[0],
    "example-audio-question",
  );
  assert.equal(descriptors["lesson-example-audio"].preset, "due-examples");
  assert.equal(
    row("variation:lesson-audio-recall").scenario,
    "lesson-audio-recall",
  );
  assert.equal(descriptors["lesson-audio-recall"].preset, "due-words");
  assert.deepEqual(
    [...row("variation:phrase-dash").screens],
    ["phrases-list-clean", "lesson-phrase-question-clean"],
  );
});

test("the listen view is proved by the pinned phrase-listen scenario", () => {
  const entry = row("variation:lesson-phrase-listen");
  assert.equal(entry.status, "covered");
  assert.equal(entry.exclusion, undefined);
  assert.equal(entry.scenario, "lesson-phrase-listen");
  assert.deepEqual(
    [...entry.screens],
    ["phrase-listen-question", "phrase-listen-answer"],
  );
  assert.equal(descriptors["lesson-phrase-listen"].preset, "phrase-listen");
  assert.ok(
    descriptors["lesson-phrase-listen"].lessonSeed,
    "the hand is pinned",
  );
});
