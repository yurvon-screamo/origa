/**
 * Box-shadow parsing for the focus-indicator pins (uwuwu#1800).
 *
 * A computed shadow layer reads "<color> <x> <y> <blur> <spread?>" — the
 * color may be a function (`rgba(…)`, `color(srgb … / a)`) whose commas
 * must not split layers, so the split walks only top-level commas.
 */

export interface ShadowLayer {
  x: number;
  y: number;
  blur: number;
}

/** Splits a computed `box-shadow` value into per-layer offset/blur metrics. */
export function parseShadowLayers(shadow: string): ShadowLayer[] {
  if (shadow === "none") return [];
  const layers: string[] = [];
  let depth = 0;
  let current = "";
  for (const ch of shadow) {
    if (ch === "(") depth += 1;
    if (ch === ")") depth -= 1;
    if (ch === "," && depth === 0) {
      layers.push(current.trim());
      current = "";
    } else {
      current += ch;
    }
  }
  if (current.trim()) layers.push(current.trim());

  return layers.map((layer) => {
    const px = (layer.match(/-?[\d.]+px/g) ?? []).map(parseFloat);
    return { x: px[0] ?? NaN, y: px[1] ?? NaN, blur: px[2] ?? NaN };
  });
}
