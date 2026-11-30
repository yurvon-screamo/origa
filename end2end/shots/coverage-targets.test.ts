import assert from "node:assert/strict";
import { test } from "node:test";

import { descriptors } from "./catalog.ts";
import { inventory } from "./coverage-inventory.ts";

/**
 * The four originally unreachable rows. A silent flip of one of them
 * would either hide an unproved view or drop a live exclusion; the
 * coverage gate checks structure, so these pins check outcome only.
 */
const COVERED_TARGETS = [
  "variation:lesson-example-audio",
  "variation:lesson-audio-recall",
  "variation:phrase-dash",
] as const;
const EXCLUDED_TARGET = "variation:lesson-phrase-listen";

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

test("the unreachable listen view stays an honest exclusion with a follower", () => {
  const entry = row(EXCLUDED_TARGET);
  assert.equal(entry.status, "excluded");
  assert.equal(entry.exclusion?.code, "owner-question");
  assert.match(entry.exclusion?.reason ?? "", /uwuwu#1760/);
  assert.equal(entry.scenario, "lesson-phrase-listen");
});
