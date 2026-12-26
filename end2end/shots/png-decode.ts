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

export interface RgbaImage {
  width: number;
  height: number;
  /** RGBA, 4 bytes per pixel, row-major. */
  data: Buffer;
}

const SIGNATURE = Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]);

function paeth(a: number, b: number, c: number): number {
  const p = a + b - c;
  const pa = Math.abs(p - a);
  const pb = Math.abs(p - b);
  const pc = Math.abs(p - c);
  return pa <= pb && pa <= pc ? a : pb <= pc ? b : c;
}

interface PngHeader {
  width: number;
  height: number;
  channels: number;
}

const SAMPLES_PER_PIXEL: Record<number, number> = { 0: 1, 2: 3, 4: 2, 6: 4 };

/** IHDR of a PNG this decoder reads; `null` for any other shape. */
function readHeader(png: Buffer): PngHeader | null {
  if (png.length < 33 || !png.subarray(0, 8).equals(SIGNATURE)) return null;
  if (png.toString("latin1", 12, 16) !== "IHDR") return null;
  const width = png.readUInt32BE(16);
  const height = png.readUInt32BE(20);
  const [bitDepth, colorType, compression, filterMethod, interlace] =
    png.subarray(24, 29);
  if (bitDepth !== 8 || interlace !== 0) return null;
  if (compression !== 0 || filterMethod !== 0) return null;
  const channels = SAMPLES_PER_PIXEL[colorType];
  if (channels === undefined || width === 0 || height === 0) return null;
  return { width, height, channels };
}

/** The concatenated IDAT payload; `null` when the file carries none. */
function readImageData(png: Buffer): Buffer | null {
  const idat: Buffer[] = [];
  let offset = 8;
  while (offset + 12 <= png.length) {
    const length = png.readUInt32BE(offset);
    const type = png.toString("latin1", offset + 4, offset + 8);
    if (type === "IDAT")
      idat.push(png.subarray(offset + 8, offset + 8 + length));
    if (type === "IEND") break;
    offset += 12 + length;
  }
  if (idat.length === 0) return null;
  try {
    return inflateSync(Buffer.concat(idat));
  } catch {
    return null;
  }
}

/** Reverses one scanline filter; `false` for an unknown filter type. */
function unfilterRow(
  raw: Buffer,
  decoded: Buffer,
  stride: number,
  channels: number,
  y: number,
): boolean {
  const line = raw.subarray(y * (stride + 1) + 1, (y + 1) * (stride + 1));
  const row = y * stride;
  for (let x = 0; x < stride; x++) {
    const left = x >= channels ? decoded[row + x - channels] : 0;
    const up = y > 0 ? decoded[row - stride + x] : 0;
    const upLeft =
      y > 0 && x >= channels ? decoded[row - stride + x - channels] : 0;
    const value = line[x];
    let recovered: number;
    switch (raw[y * (stride + 1)]) {
      case 0:
        recovered = value;
        break;
      case 1:
        recovered = value + left;
        break;
      case 2:
        recovered = value + up;
        break;
      case 3:
        recovered = value + ((left + up) >> 1);
        break;
      case 4:
        recovered = value + paeth(left, up, upLeft);
        break;
      default:
        return false;
    }
    decoded[row + x] = recovered & 0xff;
  }
  return true;
}

/** RGBA view of a decoded scanline buffer: grey gets opaque alpha. */
function toRgba(
  decoded: Buffer,
  width: number,
  height: number,
  channels: number,
): Buffer {
  const data = Buffer.alloc(width * height * 4);
  for (let i = 0; i < width * height; i++) {
    const s = i * channels;
    const d = i * 4;
    if (channels === 1 || channels === 2) {
      data[d] = data[d + 1] = data[d + 2] = decoded[s];
      data[d + 3] = channels === 2 ? decoded[s + 1] : 255;
    } else {
      data[d] = decoded[s];
      data[d + 1] = decoded[s + 1];
      data[d + 2] = decoded[s + 2];
      data[d + 3] = channels === 4 ? decoded[s + 3] : 255;
    }
  }
  return data;
}

/** Decodes an 8-bit non-interlaced PNG; `null` for any other shape. */
export function decodePngRgba(png: Buffer): RgbaImage | null {
  const header = readHeader(png);
  if (header === null) return null;
  const raw = readImageData(png);
  if (raw === null) return null;
  const { width, height, channels } = header;
  const stride = width * channels;
  if (raw.length < (stride + 1) * height) return null;

  const decoded = Buffer.alloc(stride * height);
  for (let y = 0; y < height; y++) {
    if (!unfilterRow(raw, decoded, stride, channels, y)) return null;
  }
  return { width, height, data: toRgba(decoded, width, height, channels) };
}
