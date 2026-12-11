import assert from "node:assert/strict";
import { describe, it } from "node:test";

import {
  allowedPitchEm,
  brokenKinsokuLines,
  minRubyInkGap,
  SMALL_KANA,
  type LineGlyph,
  type RubyInkBox,
} from "./kinsoku.ts";

function ink(left: number, right: number, top = 0, bottom = 10): RubyInkBox {
  return { left, right, top, bottom };
}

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

  it("allowed pitch meets the ceiling exactly where the floor reaches it", () => {
    // 駐車場 (8 kana / 3 kanji): the floor step crosses the 1.25em ceiling
    // at base 9 / (1.25 * 3 / 8) = 19.2px. At the crossing allowed is the
    // ceiling value; one pixel below it the floor relaxes the norm.
    assert.equal(allowedPitchEm(8, 3, 19.2), 1.3);
    assert.ok(allowedPitchEm(8, 3, 19) > 1.3);
  });

  // uwuwu#2258 review round 1 (Common-1): the old gap oracle sorted all
  // ink by left — a line-2 annotation between two line-1 neighbours hid
  // their pair, so a stuck pair could read green. Pairs are per ink line.
  it("gap pairs compare neighbours within their own line, not across lines", () => {
    const line1a = ink(100, 180, 0, 10);
    const line1b = ink(300, 380, 0, 10);
    const line2 = ink(200, 260, 30, 40);
    // Old left-sort oracle returned null here (both pairs had no vertical
    // overlap); the line-1 pair gap is 120px and must be measured.
    assert.equal(minRubyInkGap([line1a, line1b, line2]), 120);
  });

  it("gap detects a touching pair on the second line", () => {
    // Line 1 pair is wide apart; line 2 pair touches (180 = 180). The
    // minimum must come from line 2, not be masked by line 1.
    assert.equal(
      minRubyInkGap([
        ink(100, 180, 0, 10),
        ink(400, 480, 0, 10),
        ink(100, 180, 30, 40),
        ink(180, 260, 30, 40),
      ]),
      0,
    );
  });

  it("gap groups different bucket heights on one line together", () => {
    // Smaller bucket sits lower: tops differ by 2px, intervals overlap.
    assert.equal(
      minRubyInkGap([ink(100, 180, 0, 10), ink(185, 260, 2, 11)]),
      5,
    );
  });

  it("gap is null without a same-line pair", () => {
    assert.equal(minRubyInkGap([]), null);
    assert.equal(minRubyInkGap([ink(100, 180)]), null);
    assert.equal(
      minRubyInkGap([ink(100, 180, 0, 10), ink(100, 180, 30, 40)]),
      null,
    );
  });

  it("gap ignores ink boxes that only touch vertically edge to edge", () => {
    // Bottom of the upper box equals top of the lower one: no overlap,
    // so the boxes are on different lines and form no pair.
    assert.equal(
      minRubyInkGap([ink(100, 180, 0, 10), ink(200, 260, 10, 20)]),
      null,
    );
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
