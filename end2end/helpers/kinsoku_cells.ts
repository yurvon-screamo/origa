/**
 * Table-cell geometry: surface glyphs and ruby annotations per cell,
 * plus the pure grouping math over them (chains a text spans across
 * lines, ruby overlap). The DOM collectors live here only — evaluate
 * callbacks are serialized, so the walker cannot be shared across calls.
 */

import type { Locator } from "@playwright/test";


export interface ChainLineReport {
  chain: string;
  /** Visual lines the chain spans in its widest occurrence; 0 = not found. */
  lines: number;
}

/** One surface glyph of a table cell with its raw client rect. */
export interface CellGlyph {
  ch: string;
  top: number;
  bottom: number;
}

/** Geometry of one table cell: surface glyphs (RT/RP excluded) + rt boxes. */
export interface CellGeometry {
  glyphs: CellGlyph[];
  annotations: Array<{ top: number; bottom: number }>;
}

/**
 * Single DOM collector for the chain/overlap oracles (the walker lives
 * here only — evaluate callbacks are serialized, so it cannot be shared
 * with collectLines across calls). All grouping logic below is pure.
 */
async function collectCellGeometry(root: Locator): Promise<CellGeometry[]> {
  return root.evaluate((node) => {
    const range = document.createRange();
    const cells: CellGeometry[] = [];
    for (const cell of node.querySelectorAll("td, th")) {
      const glyphs: CellGlyph[] = [];
      const walker = document.createTreeWalker(cell, NodeFilter.SHOW_TEXT, {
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
            top: rect.top,
            bottom: rect.bottom,
          });
        }
      }
      const annotations = [...cell.querySelectorAll("rt")]
        .map((rt) => rt.getBoundingClientRect())
        .filter((box) => box.width > 0 && box.height > 0)
        .map((box) => ({ top: box.top, bottom: box.bottom }));
      cells.push({ glyphs, annotations });
    }
    return cells;
  });
}

/**
 * Lines spanned by each Japanese chain (a run without explicit separators)
 * per cell surface text. A chain split by ruby markup is still one surface
 * string because RT/RP text never reaches the collector. Pure.
 */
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

/** One "cell" geometry collected from an arbitrary root (evaluate callback). */
async function collectRootGeometry(root: Locator): Promise<CellGeometry[]> {
  return root.evaluate((node) => {
    const range = document.createRange();
    const glyphs: CellGlyph[] = [];
    const walker = document.createTreeWalker(node, NodeFilter.SHOW_TEXT, {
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
          top: rect.top,
          bottom: rect.bottom,
        });
      }
    }
    const annotations = [...node.querySelectorAll("rt")]
      .map((rt) => rt.getBoundingClientRect())
      .filter((box) => box.width > 0 && box.height > 0)
      .map((box) => ({ top: box.top, bottom: box.bottom }));
    return [{ glyphs, annotations }];
  });
}

/** Lines spanned by each chain in the table cells of `root` (see chainLines). */
export async function measureChains(
  root: Locator,
  chains: string[],
): Promise<ChainLineReport[]> {
  return chainLines(await collectCellGeometry(root), chains);
}

/**
 * Worst ruby overlap (px) in `root` (see rubyOverlapPx).
 *
 * Generalized from the uwuwu#2257 table-cell oracle: `{ byCell: true }`
 * measures per table cell, `{ byCell: false }` measures the root element
 * as one group, omitting the option auto-detects (cells when the root
 * contains any, the root itself otherwise) — the 2257 call site passes no
 * option and keeps its cell behavior. Grouping math is the shared pure
 * `rubyOverlapPx`; only DOM collection differs per mode.
 */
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

/** Ink rectangle of one `rt` annotation, in page coordinates. */
