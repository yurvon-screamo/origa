// Part of `png-decode.ts`, extracted without behavior change (uwuwu#3493).
import { inflateSync } from "node:zlib";
import type { PngHeader } from "./png-decode";

export const SIGNATURE = Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]);

export const SAMPLES_PER_PIXEL: Record<number, number> = {
  0: 1,
  2: 3,
  4: 2,
  6: 4,
};

export function readHeader(png: Buffer): PngHeader | null {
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

export function readImageData(png: Buffer): Buffer | null {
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
