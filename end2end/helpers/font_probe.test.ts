import assert from "node:assert/strict";
import { describe, it } from "node:test";

import {
  assertCustomFont,
  customFontRecord,
  type PlatformFontRecord,
} from "./font_probe.ts";

const rec = (
  familyName: string,
  isCustomFont: boolean,
  glyphCount: number,
): PlatformFontRecord => ({ familyName, isCustomFont, glyphCount });

describe("customFontRecord", () => {
  it("accepts a custom record that painted glyphs", () => {
    const records = [rec("Noto Sans", true, 42)];
    assert.equal(customFontRecord(records, "Noto Sans")?.glyphCount, 42);
  });

  it("rejects a system font with the right name (the negative control)", () => {
    // On the owner's machine system sans-serif resolves to Noto Sans too —
    // the family name alone must never count as proof.
    const records = [rec("Noto Sans", false, 42)];
    assert.equal(customFontRecord(records, "Noto Sans"), undefined);
  });

  it("rejects a custom record that painted no glyphs", () => {
    assert.equal(
      customFontRecord([rec("Noto Sans", true, 0)], "Noto Sans"),
      undefined,
    );
  });

  it("does not let Noto Sans JP stand in for Noto Sans", () => {
    assert.equal(
      customFontRecord([rec("Noto Sans JP", true, 7)], "Noto Sans"),
      undefined,
    );
  });

  it("prefixFamilies opt-in accepts a named-instance platform name", () => {
    const records = [rec("Cormorant Garamond Light Light", true, 41)];
    assert.equal(
      customFontRecord(records, "Cormorant Garamond")?.glyphCount,
      undefined,
    );
    assert.equal(
      customFontRecord(records, "Cormorant Garamond", {
        prefixFamilies: ["Cormorant Garamond"],
      })?.glyphCount,
      41,
    );
    // Exact families are unaffected: JP never stands in for Latin Noto Sans.
    assert.equal(
      customFontRecord([rec("Noto Sans JP", true, 7)], "Noto Sans", {
        prefixFamilies: ["Cormorant Garamond"],
      }),
      undefined,
    );
  });

  it("prefix match still requires a custom font that painted glyphs", () => {
    // A named instance reported for a *system* face (CDN aborted) must not
    // pass just because the family name prefixes match.
    const options = { prefixFamilies: ["Cormorant Garamond"] };
    assert.equal(
      customFontRecord(
        [rec("Cormorant Garamond Light Light", false, 41)],
        "Cormorant Garamond",
        options,
      ),
      undefined,
    );
    assert.equal(
      customFontRecord(
        [rec("Cormorant Garamond Light Light", true, 0)],
        "Cormorant Garamond",
        options,
      ),
      undefined,
    );
  });

  it("a custom record wins over a system record with the same family", () => {
    const records = [rec("Noto Sans", false, 42), rec("Noto Sans", true, 3)];
    assert.equal(customFontRecord(records, "Noto Sans")?.glyphCount, 3);
  });

  it("assertCustomFont throws with the platform list on failure", () => {
    assert.throws(
      () =>
        assertCustomFont([rec("DejaVu Sans", false, 3)], "Noto Sans", '"x"'),
      /no custom "Noto Sans" at "x"; platform fonts: \[DejaVu Sans \(custom=false, glyphs=3\)\]/,
    );
  });
});
