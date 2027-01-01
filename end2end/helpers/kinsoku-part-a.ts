// Part of `kinsoku.ts`, extracted without behavior change (uwuwu#3493).
import type { Locator } from "@playwright/test";
import type { LineGeometry } from "./kinsoku";

export const SMALL_KANA =
  /^[ぁぃぅぇぉっゃゅょゎゐゑーァィゥェォッャュョヮー]$/u;

export async function collectLines(
  root: Locator,
  byCell: boolean,
): Promise<LineGeometry> {
  return root.evaluate((node, byCell) => {
    const groups: Element[] = byCell
      ? [...node.querySelectorAll("td, th")]
      : [node];
    const box = node.getBoundingClientRect();
    const range = document.createRange();
    const glyphs: Array<{
      ch: string;
      previous: string;
      top: number;
      left: number;
      right: number;
      group: number;
    }> = [];

    groups.forEach((group, groupIndex) => {
      const walker = document.createTreeWalker(group, NodeFilter.SHOW_TEXT, {
        acceptNode: (text) => {
          const tag = text.parentElement?.tagName ?? "";
          return /^(RT|RP)$/.test(tag)
            ? NodeFilter.FILTER_REJECT
            : NodeFilter.FILTER_ACCEPT;
        },
      });
      while (walker.nextNode()) {
        const textNode = walker.currentNode;
        const text = textNode.textContent ?? "";
        for (let i = 0; i < text.length; i++) {
          range.setStart(textNode, i);
          range.setEnd(textNode, i + 1);
          const rect = range.getClientRects()[0];
          if (!rect || rect.width === 0 || rect.height === 0) continue;
          glyphs.push({
            ch: text[i] ?? "",
            previous: i > 0 ? (text[i - 1] ?? "") : "",
            top: Math.round(rect.top),
            left: rect.left,
            right: rect.right,
            group: byCell ? groupIndex : 0,
          });
        }
      }
    });

    const byLine = new Map<string, (typeof glyphs)[number][]>();
    for (const glyph of glyphs) {
      const key = `${glyph.group}:${glyph.top}`;
      const line = byLine.get(key) ?? [];
      line.push(glyph);
      byLine.set(key, line);
    }
    return {
      container: { left: box.left, right: box.right },
      lines: [...byLine.entries()]
        .sort(([a], [b]) => {
          const [groupA, topA] = a.split(":").map(Number);
          const [groupB, topB] = b.split(":").map(Number);
          return groupA - groupB || topA - topB;
        })
        .map(([, line]) => {
          const sorted = line.sort((a, b) => a.left - b.left);
          const first = sorted[0]!;
          return {
            first: first.ch,
            previous: first.previous,
            top: first.top,
            left: Math.min(...sorted.map((g) => g.left)),
            right: Math.max(...sorted.map((g) => g.right)),
            group: first.group,
          };
        }),
    };
  }, byCell);
}

export async function measureWordLines(root: Locator): Promise<LineGeometry> {
  return collectLines(root, false);
}

export async function measureCellLines(root: Locator): Promise<LineGeometry> {
  return collectLines(root, true);
}

export function allowedPitchEm(
  readingKana: number,
  baseGlyphs: number,
  basePx: number,
): number {
  const floorEm = Math.max(0.45, 9 / basePx);
  return Math.max(1.25, (readingKana * floorEm) / baseGlyphs) + 0.05;
}
