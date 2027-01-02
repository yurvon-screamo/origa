/**
 * Pure grouping math over collected cell geometry: which visual
 * lines a chain spans, and the worst ruby overlap in pixels. No DOM
 * access — the collectors in kinsoku_cells feed these functions.
 */

import type { CellGeometry } from "./kinsoku_cells.ts";

export interface ChainLineReport {
  chain: string;
  /** Visual lines the chain spans in its widest occurrence; 0 = not found. */
  lines: number;
}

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

/**
 * Worst overlap (px, ceil) of a ruby annotation with the glyph line above
 * its own line, per table cell; 0 when no annotation crosses the line
 * above. Pure.
 */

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

export interface RubyOverlapOptions {
  byCell?: boolean;
}
