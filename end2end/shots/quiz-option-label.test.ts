import assert from "node:assert/strict";
import test from "node:test";

import { quizOptionLabel } from "./quiz-option-label.ts";

test("quizOptionLabel strips the keyboard digit from an option tile", () => {
  assert.equal(quizOptionLabel("птица\n1"), "птица");
  assert.equal(
    quizOptionLabel("точка, пункт, капля, немного\n3"),
    "точка, пункт, капля, немного",
  );
  assert.equal(quizOptionLabel("  делать\n4  "), "делать");
});

test("quizOptionLabel keeps a label that merely ends with a digit", () => {
  // A digit glued to the word is part of the answer, not the key hint.
  assert.equal(quizOptionLabel("平方米\n2"), "平方米");
  assert.equal(quizOptionLabel("ヘクトリットル100"), "ヘクトリットル100");
});

test("the right answer dealt first is recognised as the right one", () => {
  // The regression of the capture walk: with the correct tile first, the
  // walk must not take index 0 for a wrong option.
  const tiles = ["птица\n1", "интенсивный\n2", "делать\n3", "точка\n4"];
  const wrong = tiles.findIndex((tile) => quizOptionLabel(tile) !== "птица");

  assert.equal(wrong, 1);
});
