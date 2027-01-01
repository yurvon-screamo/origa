// Part of `kinsoku.ts`, extracted without behavior change (uwuwu#3493).
import type { Locator } from "@playwright/test";
import {
  SMALL_KANA,
  collectLines,
  measureWordLines,
  measureCellLines,
  allowedPitchEm,
} from "./kinsoku-part-a.ts";
import type { WordPitchReport, RubySegmentReport } from "./kinsoku";

export async function measureWordPitch(
  root: Locator,
  words: string[],
): Promise<WordPitchReport[]> {
  // Segment collection lives in measureRubySegments (one serialized DOM
  // walk); the chain matching and the norm are pure TS over its report.
  const segs = await measureRubySegments(root);
  return words.map((word) => {
    let best: {
      lines: number;
      segments: number;
      readingKana: number;
      widthPx: number;
      pitchEm: number | null;
      basePx: number;
    } | null = null;
    for (let start = 0; start < segs.length; start++) {
      let surface = "";
      let widthPx = 0;
      let readingKana = 0;
      const tops = new Set<number>();
      for (let end = start; end < segs.length; end++) {
        const seg = segs[end]!;
        surface += seg.surface;
        widthPx += seg.widthPx;
        readingKana += seg.reading.length;
        tops.add(seg.top);
        if (surface === word) {
          const basePx = segs[start]!.basePx;
          const pitchEm =
            tops.size === 1 ? widthPx / word.length / basePx : null;
          if (
            !best ||
            (pitchEm !== null &&
              (best.pitchEm === null || pitchEm > best.pitchEm))
          ) {
            best = {
              lines: tops.size,
              segments: end - start + 1,
              readingKana,
              widthPx,
              pitchEm,
              basePx,
            };
          }
          break;
        }
        if (!word.startsWith(surface)) break;
      }
    }
    if (!best) {
      return {
        word,
        found: false,
        lines: 0,
        segments: 0,
        readingKana: 0,
        baseGlyphs: word.length,
        basePx: 0,
        widthPx: 0,
        pitchEm: null,
        allowedEm: 0,
      };
    }
    return {
      word,
      found: true,
      lines: best.lines,
      segments: best.segments,
      readingKana: best.readingKana,
      baseGlyphs: word.length,
      basePx: best.basePx,
      widthPx: best.widthPx,
      pitchEm: best.pitchEm,
      allowedEm: allowedPitchEm(best.readingKana, word.length, best.basePx),
    };
  });
}

export async function measureRubySegments(
  root: Locator,
): Promise<RubySegmentReport[]> {
  return root.evaluate((node) => {
    const surfaceOf = (ruby: Element): string => {
      let out = "";
      const walker = document.createTreeWalker(ruby, NodeFilter.SHOW_TEXT, {
        acceptNode: (text) => {
          const tag = text.parentElement?.tagName ?? "";
          return /^(RT|RP)$/.test(tag)
            ? NodeFilter.FILTER_REJECT
            : NodeFilter.FILTER_ACCEPT;
        },
      });
      while (walker.nextNode()) {
        out += walker.currentNode.textContent ?? "";
      }
      return out;
    };
    const rubies: Element[] = [...node.querySelectorAll("ruby")];
    if (node.tagName === "RUBY") rubies.unshift(node);
    return rubies.map((ruby) => {
      const box = ruby.getBoundingClientRect();
      return {
        surface: surfaceOf(ruby),
        reading: [...ruby.querySelectorAll("rt")]
          .map((rt) => rt.textContent ?? "")
          .join(""),
        widthPx: box.width,
        basePx: Number.parseFloat(getComputedStyle(ruby).fontSize),
        top: Math.round(box.top),
      };
    });
  });
}
