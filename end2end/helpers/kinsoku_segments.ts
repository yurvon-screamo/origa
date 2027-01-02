/**
 * Ruby segments of a root: every ruby annotation with its surface,
 * reading and rendered width, plus the split-word counter built on
 * segment collection. DOM collection stays inside measure calls.
 */

import type { Locator } from "@playwright/test";

export interface RubySegmentReport {
  surface: string;
  reading: string;
  widthPx: number;
  basePx: number;
  /** Rounded top of the ruby box — segments on one line share it. */
  top: number;
}

/**
 * Every ruby segment inside `root` with its surface, reading and rendered
 * width (uwuwu#2258): the raw material for per-segment pitch assertions in
 * BDD steps, where the wanted words are whatever the seeded screen shows.
 */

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

/** Counts Russian words split across more than one visual line in cells. */
export async function countSplitWords(root: Locator): Promise<number> {
  return root.evaluate((node) => {
    const range = document.createRange();
    let split = 0;
    for (const cell of node.querySelectorAll("td, th")) {
      const walker = document.createTreeWalker(cell, NodeFilter.SHOW_TEXT);
      while (walker.nextNode()) {
        const textNode = walker.currentNode;
        const text = textNode.textContent ?? "";
        for (const match of text.matchAll(/[А-Яа-яЁё]{3,}/g)) {
          const start = match.index ?? 0;
          range.setStart(textNode, start);
          range.setEnd(textNode, start + match[0].length);
          const tops = new Set(
            [...range.getClientRects()].map((rect) => Math.round(rect.top)),
          );
          if (tops.size > 1) split++;
        }
      }
    }
    return split;
  });
}
