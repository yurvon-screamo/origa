// Part of `png-decode.ts`, extracted without behavior change (uwuwu#3493).
import {
  SIGNATURE,
  SAMPLES_PER_PIXEL,
  readHeader,
  readImageData,
} from "./png-decode-part-a.ts";
import { paeth, unfilterRow, toRgba } from "./png-decode-part-b.ts";
import type { RgbaImage } from "./png-decode";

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
