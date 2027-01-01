// Part of `png-decode.ts`, extracted without behavior change (uwuwu#3493).

export function paeth(a: number, b: number, c: number): number {
  const p = a + b - c;
  const pa = Math.abs(p - a);
  const pb = Math.abs(p - b);
  const pc = Math.abs(p - c);
  return pa <= pb && pa <= pc ? a : pb <= pc ? b : c;
}

export function unfilterRow(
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

export function toRgba(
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
