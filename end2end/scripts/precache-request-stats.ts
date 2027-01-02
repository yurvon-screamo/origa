/**
 * Request statistics of the pre-cache storm measurement: record
 * classification (svg / opus / other), CDN filtering, window tallies
 * and the peak in-flight computation.
 */

export interface RequestRecord {
  url: string;
  cls: "svg" | "opus" | "other";
  startedAt: number;
  finishedAt: number | null;
  bytes: number;
  protocol: string;
}

export interface RequestTally {
  svg: number;
  opus: number;
  other: number;
  bytes: number;
}

const CDN_HOST = new URL(process.env.ORIGA_CDN_BASE_URL ?? "").host;

export function classify(url: string): RequestRecord["cls"] {
  if (url.includes("kanji_animations/") || url.includes("kanji_frames/"))
    return "svg";
  if (url.endsWith(".opus")) return "opus";
  return "other";
}

export function isCdnRequest(url: string): boolean {
  if (CDN_HOST === "") return false;
  try {
    return new URL(url).host === CDN_HOST;
  } catch {
    return false;
  }
}

export function tally(records: RequestRecord[]): RequestTally {
  const sum = { svg: 0, opus: 0, other: 0, bytes: 0 };
  for (const record of records) {
    sum[record.cls] += 1;
    sum.bytes += record.bytes;
  }
  return sum;
}

export function peakInFlight(records: RequestRecord[]): number {
  let peak = 0;
  for (const record of records) {
    const inFlight = records.filter(
      (other) =>
        other.startedAt <= record.startedAt &&
        (other.finishedAt ?? Infinity) > record.startedAt,
    ).length;
    peak = Math.max(peak, inFlight);
  }
  return peak;
}
