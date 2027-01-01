export type { PngHeader }; // used by split siblings (uwuwu#3493)
/**
 * Decoding of a frame PNG for the render-noise tolerance of a capture.
 *
 * `pixelDigest` (manifest.ts) is the SHA-256 of the PNG bytes: two frames
 * are "equal" only when their files are identical. Chromium does not render
 * a screen to the same bytes twice on every machine, so a capture also
 * compares pixels (png-pixels.ts). The decoder here covers the PNG shape
 * Chromium writes through Playwright: 8 bits per sample, no interlace. Any
 * other shape decodes to `null`, and the caller then compares by digest as
 * before.
 */
import { inflateSync } from "node:zlib";
import { SIGNATURE, SAMPLES_PER_PIXEL, readHeader, readImageData } from "./png-decode-part-a.ts";
import { paeth, unfilterRow, toRgba } from "./png-decode-part-b.ts";
import { decodePngRgba } from "./png-decode-part-c.ts";
export { decodePngRgba };




export interface RgbaImage {
  width: number;
  height: number;
  /** RGBA, 4 bytes per pixel, row-major. */
  data: Buffer;
}





interface PngHeader {
  width: number;
  height: number;
  channels: number;
}



/** IHDR of a PNG this decoder reads; `null` for any other shape. */


/** The concatenated IDAT payload; `null` when the file carries none. */


/** Reverses one scanline filter; `false` for an unknown filter type. */


/** RGBA view of a decoded scanline buffer: grey gets opaque alpha. */


/** Decodes an 8-bit non-interlaced PNG; `null` for any other shape. */

