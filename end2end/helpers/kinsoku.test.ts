import assert from "node:assert/strict";
import { describe, it } from "node:test";

import {
  allowedPitchEm,
  brokenKinsokuLines,
  SMALL_KANA,
  type LineGlyph,
} from "./kinsoku.ts";

function glyph(
  first: string,
  previous = "",
  overrides: Partial<LineGlyph> = {},
): LineGlyph {
  return {
    first,
    previous,
    top: 0,
    left: 0,
    right: 10,
    group: 0,
    ...overrides,
  };
}

describe("kinsoku line oracle (uwuwu#1938)", () => {
  it("flags small kana that starts a line inside a Japanese chain", () => {
    const lines = [
      glyph("国"),
      glyph("ッ", "ピ"),
      glyph("パ"),
      glyph("ー", "パ"),
    ];
    assert.deepEqual(brokenKinsokuLines(lines), ["ッ", "ー"]);
  });

  it("spares a small kana that starts a new token after a space", () => {
    // The four leftover rows in the acceptance numbers are tokens after a
    // space (って, った, ったら, っけ, っぱなしにする, ってことだ), not an
    // orphaned mora. Dropping this guard would make the BDD checks red on a
    // correct page.
    const lines = [glyph("ッ", " "), glyph("ゃ", "\u00a0"), glyph("ょ", "\t")];
    assert.deepEqual(brokenKinsokuLines(lines), []);
  });

  it("spares full-size kana, CJK and Latin line starts", () => {
    const lines = [
      glyph("ピ", "国"),
      glyph("ヤ", " Pat"),
      glyph("本", "译"),
      glyph("A", "-"),
    ];
    assert.deepEqual(brokenKinsokuLines(lines), []);
  });

  it("records the first-glyph edge of a measured group", () => {
    // The first glyph collected for a cell or element has previous === "".
    // The oracle reads line breaks, not word boundaries, so it is reported;
    // corpus cells never start with small kana (documented in kinsoku.ts).
    assert.deepEqual(brokenKinsokuLines([glyph("ッ", "")]), ["ッ"]);
  });

  // uwuwu#2258 norm: ceiling 1.25em + 0.05em tolerance, relaxed only by
  // the 9px readability floor of the annotation size.
  it("allowed pitch holds the 1.25em ceiling at a 20px base", () => {
    // 駐車場: 8 kana over 3 kanji — floor step 8*0.45/3 = 1.2em < ceiling.
    assert.equal(allowedPitchEm(8, 3, 20), 1.3);
    // 建物: 4 kana over 2 kanji — 0.9em, the ceiling governs.
    assert.equal(allowedPitchEm(4, 2, 20), 1.3);
  });

  it("allowed pitch relaxes by the 9px floor on small bases", () => {
    // At 16px the floor is 9/16 = 0.5625em: 8*0.5625/3 = 1.5em + 0.05.
    assert.equal(allowedPitchEm(8, 3, 16), 1.55);
  });

  it("recognises every small kana and the prolonged sound mark", () => {
    const small = "ぁぃぅぇぉっゃゅょゎゐゑーァィゥェォッャュョヮ";
    for (const ch of small) {
      assert.match(ch, SMALL_KANA, `small kana ${ch} must be recognised`);
    }
    for (const ch of "あいうえおつやゆよわアイウエオツヤユヨワカん日") {
      assert.doesNotMatch(ch, SMALL_KANA, `${ch} must not be treated as small`);
    }
  });
});
