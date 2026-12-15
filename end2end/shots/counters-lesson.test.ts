import assert from "node:assert/strict";
import { test } from "node:test";

import { progressTotal } from "./scenarios/counters-lesson.ts";

/**
 * The progress-label contract of the counters-lesson scenario
 * (uwuwu#2487): plain «done/total» and the split core+phrase form
 * «core_done/core + phrase_done/phrase_total» (lesson_progress.rs).
 * The split branch was born as a Low fix of the code review and must
 * stay exercised — the live preset has no phrase tail, so without
 * this unit a regression to "last integer" would pass the capture
 * green while misreading every split label.
 */

test("progressTotal reads the plain done/total form", () => {
  assert.equal(progressTotal("5/5"), 5);
  assert.equal(progressTotal("0/12"), 12);
});

test("progressTotal sums both denominators of the split form", () => {
  assert.equal(progressTotal("4/4 + 2/3"), 7);
  assert.equal(progressTotal("0/10 + 0/1"), 11);
});

test("progressTotal throws on a label with no readable total", () => {
  assert.throws(() => progressTotal(""), /no readable total/);
  assert.throws(() => progressTotal("done"), /no readable total/);
  assert.throws(() => progressTotal("5"), /no readable total/);
  assert.throws(() => progressTotal("1/2/3"), /no readable total/);
});
