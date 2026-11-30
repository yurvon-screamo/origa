import assert from "node:assert/strict";
import { test } from "node:test";

import { descriptors } from "./catalog.ts";
import { inventory } from "./coverage-inventory.ts";

/**
 * The four originally unreachable rows. A silent flip of one of them
 * would either hide an unproved view or drop a live exclusion, so pin the
 * outcome and the reachability recipe (scenario + preset + ADR-073 pair).
 */
const TARGETS = [
  "variation:lesson-example-audio",
  "variation:lesson-audio-recall",
  "variation:phrase-dash",
  "variation:lesson-phrase-listen",
] as const;

function row(id: string) {
  const found = inventory.find((entry) => entry.id === id);
  assert.ok(found, `inventory lost row ${id}`);
  return found;
}

test("the reached views stay covered with a scenario and both viewports", () => {
  for (const id of TARGETS.slice(0, 3)) {
    const entry = row(id);
    assert.equal(entry.status, "covered", `${id} is no longer proved`);
    assert.deepEqual([...entry.viewports], ["desktop", "mobile"]);
    assert.ok(entry.screens.length > 0, `${id} has no proof screens`);
    assert.ok(
      entry.scenario !== null && descriptors[entry.scenario],
      `${id} points at a missing scenario`,
    );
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
  const entry = row("variation:lesson-phrase-listen");
  assert.equal(entry.status, "excluded");
  assert.equal(entry.exclusion?.code, "owner-question");
  assert.match(entry.exclusion?.reason ?? "", /uwuwu#1760/);
  assert.equal(entry.scenario, "lesson-phrase-listen");
  assert.notEqual(entry.status, "covered");
});
