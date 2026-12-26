import assert from "node:assert/strict";
import { deflateSync } from "node:zlib";
import { test } from "node:test";
import { readFileSync } from "node:fs";
import { decodePngRgba } from "./png-decode.ts";
import {
  isRasterJitter,
  isRenderNoise,
  pixelDifference,
} from "./png-pixels.ts";

function crc32(buf: Buffer): number {
  let c: number;
  const table: number[] = [];
  for (let n = 0; n < 256; n++) {
    c = n;
    for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
    table[n] = c >>> 0;
  }
  let crc = 0xffffffff;
  for (const byte of buf) crc = table[(crc ^ byte) & 0xff] ^ (crc >>> 8);
  return (crc ^ 0xffffffff) >>> 0;
}

/** Minimal PNG encoder: 8-bit RGB, filter 0 on every row. */
function encodeRgb(width: number, height: number, rgb: number[]): Buffer {
  const chunk = (type: string, data: Buffer) => {
    const out = Buffer.alloc(12 + data.length);
    out.writeUInt32BE(data.length, 0);
    out.write(type, 4, "latin1");
    data.copy(out, 8);
    out.writeUInt32BE(
      crc32(Buffer.concat([Buffer.from(type, "latin1"), data])),
      8 + data.length,
    );
    return out;
  };
  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(width, 0);
  ihdr.writeUInt32BE(height, 4);
  ihdr[8] = 8;
  ihdr[9] = 2;
  const raw = Buffer.alloc(height * (width * 3 + 1));
  for (let y = 0; y < height; y++) {
    raw[y * (width * 3 + 1)] = 0;
    Buffer.from(rgb.slice(y * width * 3, (y + 1) * width * 3)).copy(
      raw,
      y * (width * 3 + 1) + 1,
    );
  }
  return Buffer.concat([
    Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]),
    chunk("IHDR", ihdr),
    chunk("IDAT", deflateSync(raw)),
    chunk("IEND", Buffer.alloc(0)),
  ]);
}

test("decodes an RGB PNG to opaque RGBA", () => {
  const png = encodeRgb(2, 1, [10, 20, 30, 200, 100, 50]);
  const image = decodePngRgba(png);
  assert.ok(image);
  assert.equal(image.width, 2);
  assert.equal(image.height, 1);
  assert.deepEqual([...image.data], [10, 20, 30, 255, 200, 100, 50, 255]);
});

test("decodes a real frame of the documentation contour", () => {
  // A Chromium-encoded frame with Paeth-filtered rows, RGBA.
  const png = readFileSync(
    new URL(
      "../documentation/features/auth/screenshots/login--login--desktop--ru-RU.png",
      import.meta.url,
    ),
  );
  const image = decodePngRgba(png);
  assert.ok(image);
  assert.equal(image.width, png.readUInt32BE(16));
  assert.equal(image.height, png.readUInt32BE(20));
  assert.equal(image.data.length, image.width * image.height * 4);
});

test("rejects a non-PNG buffer", () => {
  assert.equal(decodePngRgba(Buffer.from("not a png at all")), null);
});

/** A 200-pixel row: every pixel `fill`, pixel `index` set to `patched`. */
function rowWith(
  fill: number[],
  index: number,
  patched: number[],
): {
  base: number[];
  other: number[];
} {
  const base: number[] = [];
  const other: number[] = [];
  for (let i = 0; i < 200; i++) {
    base.push(...fill);
    other.push(...(i === index ? patched : fill));
  }
  return { base, other };
}

test("a one-step channel change is render noise", () => {
  const { base, other } = rowWith([100, 100, 100], 3, [101, 100, 99]);
  const difference = pixelDifference(
    encodeRgb(200, 1, base),
    encodeRgb(200, 1, other),
  );
  assert.deepEqual(difference, {
    maxChannelDelta: 1,
    differing: 1,
    total: 200,
  });
  assert.equal(isRenderNoise(difference), true);
});

test("a two-step channel change is a real change", () => {
  const { base, other } = rowWith([100, 100, 100], 3, [100, 102, 100]);
  const difference = pixelDifference(
    encodeRgb(200, 1, base),
    encodeRgb(200, 1, other),
  );
  assert.equal(difference?.maxChannelDelta, 2);
  assert.equal(isRenderNoise(difference), false);
});

test("noise over more than the allowed share of pixels is a real change", () => {
  // 2% of 200 pixels is 4: five noisy pixels are over the share.
  const base: number[] = [];
  const noisy: number[] = [];
  for (let i = 0; i < 200; i++) {
    base.push(50, 50, 50);
    noisy.push(i < 5 ? 51 : 50, 50, 50);
  }
  const difference = pixelDifference(
    encodeRgb(200, 1, base),
    encodeRgb(200, 1, noisy),
  );
  assert.equal(difference?.maxChannelDelta, 1);
  assert.equal(isRenderNoise(difference), false);
});

test("noise over exactly the allowed share of pixels is noise", () => {
  const base: number[] = [];
  const noisy: number[] = [];
  for (let i = 0; i < 200; i++) {
    base.push(50, 50, 50);
    noisy.push(i < 4 ? 51 : 50, 50, 50);
  }
  assert.equal(
    isRenderNoise(
      pixelDifference(encodeRgb(200, 1, base), encodeRgb(200, 1, noisy)),
    ),
    true,
  );
});

test("frames of different sizes are never noise", () => {
  const small = encodeRgb(2, 1, [1, 2, 3, 4, 5, 6]);
  const large = encodeRgb(3, 1, [1, 2, 3, 4, 5, 6, 7, 8, 9]);
  assert.equal(pixelDifference(small, large), null);
  assert.equal(isRenderNoise(null), false);
});

// Tier 2 (uwuwu#2913): the measured raster-jitter envelope of the
// lesson-header frame. Synthetic differences at the envelope edges.
test("raster jitter inside the measured envelope counts as jitter", () => {
  assert.equal(
    isRasterJitter({ maxChannelDelta: 70, differing: 316, total: 156000 }),
    true,
  );
  assert.equal(
    isRasterJitter({ maxChannelDelta: 80, differing: 400, total: 156000 }),
    true,
  );
});

test("raster jitter outside the measured envelope is a real change", () => {
  assert.equal(
    isRasterJitter({ maxChannelDelta: 81, differing: 10, total: 156000 }),
    false,
  );
  assert.equal(
    isRasterJitter({ maxChannelDelta: 10, differing: 401, total: 156000 }),
    false,
  );
  assert.equal(isRasterJitter(null), false);
});
