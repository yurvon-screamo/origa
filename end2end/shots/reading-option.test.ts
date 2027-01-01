import assert from "node:assert/strict";
import test from "node:test";

import { wrongReadingIndex, wordReadings } from "./reading-option.ts";

const DICT = [
  "鳥|とり|0:とり",
  "鳥|ちょう|0:ちょ0う",
  "鳥肉|とりにく|0:とり1:にく",
  "言葉|ことわ|0:こと1:わ",
  "",
].join("\n");

test("wordReadings ignores the byte order mark of the file", () => {
  assert.deepEqual(
    wordReadings("\uFEFF〃|おなじ|0:おなじ\n仝|どう|0:どう", "〃"),
    ["おなじ"],
  );
});

test("wordReadings lists every reading of the word and nothing else", () => {
  assert.deepEqual(wordReadings(DICT, "鳥"), ["とり", "ちょう"]);
  assert.deepEqual(wordReadings(DICT, "鳥肉"), ["とりにく"]);
  assert.deepEqual(wordReadings(DICT, "語"), []);
});

test("wrongReadingIndex skips the readings of the word", () => {
  // The right reading dealt first: index 0 must not pass for a wrong one.
  assert.equal(
    wrongReadingIndex(
      ["とり\n1", "ちょう\n2", "とりにく\n3", "ことわ\n4"],
      ["とり"],
    ),
    1,
  );
  assert.equal(
    wrongReadingIndex(
      ["ちょう\n1", "ことわ\n2", "とり\n3", "にく\n4"],
      ["とり", "ちょう"],
    ),
    1,
  );
});

test("wrongReadingIndex is null when no tile is provably wrong", () => {
  assert.equal(wrongReadingIndex(["とり\n1", "とり\n2"], ["とり"]), null);
  assert.equal(wrongReadingIndex([], ["とり"]), null);
});
