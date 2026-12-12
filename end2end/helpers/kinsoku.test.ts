import assert from "node:assert/strict";
import { describe, it } from "node:test";

import {
  brokenKinsokuLines,
  chainLines,
  rubyOverlapPx,
  SMALL_KANA,
  type CellGeometry,
  type CellGlyph,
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

  // Pure post-processing over collected cell geometry (uwuwu#2257 Low-fix:
  // the DOM walker is collected once, grouping stays unit-testable here).
  function cellGlyph(ch: string, top: number, bottom = top + 16): CellGlyph {
    return { ch, top, bottom };
  }

  function cell(
    glyphs: CellGlyph[],
    annotations: CellGeometry["annotations"] = [],
  ): CellGeometry {
    return { glyphs, annotations };
  }

  it("counts one line for an unbroken chain and more for a split one", () => {
    const flat = cell([
      cellGlyph("じ", 0),
      cellGlyph("ゃ", 0),
      cellGlyph("あ", 0),
    ]);
    const split = cell([
      cellGlyph("じ", 0),
      cellGlyph("ゃ", 20),
      cellGlyph("あ", 20),
    ]);
    const report = chainLines([flat, split], ["じゃあ", "ない"]);
    assert.deepEqual(report, [
      { chain: "じゃあ", lines: 2 },
      { chain: "ない", lines: 0 },
    ]);
    assert.deepEqual(chainLines([flat], ["じゃあ"]), [
      { chain: "じゃあ", lines: 1 },
    ]);
  });

  it("measures annotation overlap with the line above, sparing line one", () => {
    const twoLines = cell(
      [cellGlyph("田", 0), cellGlyph("先", 24, 40)],
      [
        { top: 18, bottom: 23 }, // annotated line 2, crosses line 1 bottom 16? no: 18 > 16
        { top: -2, bottom: 4 }, // first-line annotation, nothing above
      ],
    );
    assert.equal(rubyOverlapPx([twoLines]), 0);
    const crossing = cell(
      [cellGlyph("田", 0), cellGlyph("先", 24, 40)],
      [{ top: 10, bottom: 22 }],
    );
    assert.equal(rubyOverlapPx([crossing]), 6);
  });

  it("keeps empty geometry neutral (tester pins, uwuwu#2257)", () => {
    assert.deepEqual(chainLines([], ["じゃあ"]), [
      { chain: "じゃあ", lines: 0 },
    ]);
    assert.equal(rubyOverlapPx([]), 0);
    assert.equal(rubyOverlapPx([cell([], [])]), 0);
  });

  it("treats an annotation merely touching the line above as no overlap", () => {
    const touching = cell(
      [cellGlyph("田", 0), cellGlyph("先", 24, 40)],
      [{ top: 16, bottom: 23 }],
    );
    assert.equal(rubyOverlapPx([touching]), 0);
  });

  it("reports the worst overlap across cells, not the first", () => {
    const small = cell(
      [cellGlyph("田", 0), cellGlyph("先", 24, 40)],
      [{ top: 13, bottom: 22 }],
    );
    const big = cell(
      [cellGlyph("田", 0), cellGlyph("先", 24, 40)],
      [{ top: 10, bottom: 22 }],
    );
    assert.equal(rubyOverlapPx([small, big]), 6);
    assert.equal(rubyOverlapPx([big, small]), 6);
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
