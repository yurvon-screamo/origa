// Contrast pass of the kbd-hint measurement, extracted without behavior change (uwuwu#3493).
import type { Page } from "@playwright/test";

export async function measureHintContrast(page: Page): Promise<number[]> {
  return page.evaluate(() => {
    type Rgba = [number, number, number, number];
    type Rgb = [number, number, number];
    const parse = (value: string): Rgba => {
      const m = value.match(/[\d.]+/g) ?? [];
      return [
        Number(m[0] ?? 0),
        Number(m[1] ?? 0),
        Number(m[2] ?? 0),
        m.length > 3 ? Number(m[3]) : 1,
      ];
    };
    const blendSrgb = (fg: Rgba, bg: Rgb): Rgb => [
      fg[0] * fg[3] + bg[0] * (1 - fg[3]),
      fg[1] * fg[3] + bg[1] * (1 - fg[3]),
      fg[2] * fg[3] + bg[2] * (1 - fg[3]),
    ];
    const luminance = (rgb: Rgb): number => {
      const channel = (v: number): number => {
        const s = v / 255;
        return s <= 0.03928 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4;
      };
      return (
        0.2126 * channel(rgb[0]) +
        0.7152 * channel(rgb[1]) +
        0.0722 * channel(rgb[2])
      );
    };
    const contrastOf = (a: Rgb, b: Rgb): number => {
      const light = Math.max(luminance(a), luminance(b));
      const dark = Math.min(luminance(a), luminance(b));
      return (light + 0.05) / (dark + 0.05);
    };
    // Effective background under the hint: composite ancestor backgrounds
    // from the nearest one upwards over an opaque white base; the alpha
    // the hint itself paints with includes its own opacity chain up to
    // the ancestor that first turns opaque.
    const effective = (hint: HTMLElement) => {
      const fg = parse(getComputedStyle(hint).color);
      let alpha = fg[3];
      const layers: Rgba[] = [];
      let node: HTMLElement | null = hint;
      while (node && alpha > 0) {
        const style = getComputedStyle(node);
        alpha *= Number(style.opacity);
        if (node !== hint) {
          const bg = parse(style.backgroundColor);
          if (bg[3] > 0) layers.push(bg);
          if (bg[3] >= 1) break;
        }
        node = node.parentElement;
      }
      let bg: Rgb = [255, 255, 255];
      for (let i = layers.length - 1; i >= 0; i--) {
        bg = blendSrgb(layers[i], bg);
      }
      return contrastOf(blendSrgb([fg[0], fg[1], fg[2], alpha], bg), bg);
    };
    const isVisible = (hint: HTMLElement): boolean => {
      const rect = hint.getBoundingClientRect();
      const style = getComputedStyle(hint);
      return (
        rect.width > 0 &&
        style.display !== "none" &&
        style.visibility !== "hidden"
      );
    };
    return [...document.querySelectorAll<HTMLElement>(".kbd-hint")]
      .filter(isVisible)
      .map((hint) => effective(hint));
  });
}
