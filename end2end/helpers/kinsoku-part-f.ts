// Part of `kinsoku.ts`, extracted without behavior change (uwuwu#3493).
import type { Locator } from "@playwright/test";
import { brokenKinsokuLines, collectCellGeometry } from "./kinsoku-part-b.ts";
import { collectRootGeometry, groupInkLines } from "./kinsoku-part-c.ts";
import type {
  ChainLineReport,
  CellGeometry,
  RubyOverlapOptions,
} from "./kinsoku";

export function chainLines(
  cells: CellGeometry[],
  chains: string[],
): ChainLineReport[] {
  const report = chains.map((chain) => ({ chain, lines: 0 }));
  for (const cell of cells) {
    const surface = cell.glyphs.map((glyph) => glyph.ch).join("");
    for (const entry of report) {
      let from = 0;
      for (;;) {
        const at = surface.indexOf(entry.chain, from);
        if (at < 0) break;
        const tops = new Set(
          cell.glyphs
            .slice(at, at + entry.chain.length)
            .map((glyph) => Math.round(glyph.top)),
        );
        entry.lines = Math.max(entry.lines, tops.size);
        from = at + entry.chain.length;
      }
    }
  }
  return report;
}

export function rubyOverlapPx(cells: CellGeometry[]): number {
  let worst = 0;
  for (const cell of cells) {
    const lines = new Map<number, { top: number; bottom: number }>();
    for (const glyph of cell.glyphs) {
      const key = Math.round(glyph.top);
      const line = lines.get(key);
      if (!line) {
        lines.set(key, { top: glyph.top, bottom: glyph.bottom });
      } else {
        line.bottom = Math.max(line.bottom, glyph.bottom);
      }
    }
    const ordered = [...lines.values()].sort((a, b) => a.top - b.top);
    for (const box of cell.annotations) {
      // The annotated line is the first line at or below the annotation.
      const own = ordered.findIndex((line) => line.top >= box.top);
      if (own <= 0) continue;
      const above = ordered[own - 1]!;
      worst = Math.max(worst, Math.ceil(above.bottom - box.top));
    }
  }
  return worst;
}

export async function measureRubyOverlap(
  root: Locator,
  options?: RubyOverlapOptions,
): Promise<number> {
  const cells = await collectCellGeometry(root);
  if (
    options?.byCell === false ||
    (options?.byCell === undefined && cells.length === 0)
  ) {
    return rubyOverlapPx(await collectRootGeometry(root));
  }
  return rubyOverlapPx(cells);
}
