/**
 * Render-noise tolerance of a capture: are two frames with different bytes
 * the same picture?
 *
 * `pixelDigest` (manifest.ts) is the SHA-256 of the PNG bytes, so a frame
 * is "changed" whenever its file differs. Chromium does not render a screen
 * to the same bytes twice on every machine: a frame can differ from the
 * tracked one in a few dozen pixels by 1/255 per channel with no change in
 * the code (docs/store-screenshots/README.md, "Остаток"). That noise made a
 * proof round report a screen as changed and cost a second round to return
 * the frame to the bytes of its base. PNG decoding lives in png-decode.ts.
 */
import { decodePngRgba } from "./png-decode.ts";

/**
 * Largest absolute difference of one channel over the pixels that differ,
 * and how many pixels differ. `null` when the frames cannot be compared as
 * pixels: different sizes or an unsupported PNG shape.
 */
export function pixelDifference(
  a: Buffer,
  b: Buffer,
): { maxChannelDelta: number; differing: number; total: number } | null {
  const left = decodePngRgba(a);
  const right = decodePngRgba(b);
  if (left === null || right === null) return null;
  if (left.width !== right.width || left.height !== right.height) return null;
  let maxChannelDelta = 0;
  let differing = 0;
  const total = left.width * left.height;
  for (let i = 0; i < left.data.length; i += 4) {
    let differs = false;
    for (let c = 0; c < 4; c++) {
      const delta = Math.abs(left.data[i + c] - right.data[i + c]);
      if (delta > 0) {
        differs = true;
        if (delta > maxChannelDelta) maxChannelDelta = delta;
      }
    }
    if (differs) differing++;
  }
  return { maxChannelDelta, differing, total };
}

/** Widest channel difference that still counts as render noise. */
export const NOISE_MAX_CHANNEL_DELTA = 1;
/** Largest share of pixels that may carry that noise. */
export const NOISE_MAX_SHARE = 0.02;

export function isRenderNoise(
  difference: {
    maxChannelDelta: number;
    differing: number;
    total: number;
  } | null,
): boolean {
  if (difference === null || difference.total === 0) return false;
  return (
    difference.maxChannelDelta <= NOISE_MAX_CHANNEL_DELTA &&
    difference.differing <= difference.total * NOISE_MAX_SHARE
  );
}

/**
 * Measured raster-jitter envelope of one frame (uwuwu#2913): the kanji
 * stroke diagram in `lesson-header-report-disabled` flips between two
 * or three rasterizations run-to-run on the same tree with identical
 * DOM, layout, fonts and SVG markup (44 captures measured 26.12.2026:
 * up to 316 differing pixels, channel delta up to 70, confined to the
 * stroke edges around the diagram numbers). The bounds carry a small
 * margin over the measurement and apply only to that frame (see
 * capture-selective.ts); the declaration lives in
 * docs/store-screenshots/README.md, "Остаток".
 */
export const RASTER_JITTER_MAX_PIXELS = 400;
export const RASTER_JITTER_MAX_DELTA = 80;

export function isRasterJitter(
  difference: {
    maxChannelDelta: number;
    differing: number;
    total: number;
  } | null,
): boolean {
  if (difference === null || difference.total === 0) return false;
  return (
    difference.differing <= RASTER_JITTER_MAX_PIXELS &&
    difference.maxChannelDelta <= RASTER_JITTER_MAX_DELTA
  );
}
