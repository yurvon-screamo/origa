// Part of `measure-precache-storm.ts`, extracted without behavior change (uwuwu#3493).
import { APP_BASE, tally, playCards } from "./measure-precache-storm-part-a.ts";
import type { RequestRecord, Sample } from "./measure-precache-storm";

export const CDN_HOST = new URL(process.env.ORIGA_CDN_BASE_URL ?? "").host;

export const PROFILE_DIR =
  process.env.MEASURE_PROFILE_DIR ?? "/tmp/opencode/measure-precache-profile";

export const USER_FILE =
  process.env.MEASURE_USER_FILE ?? "/tmp/opencode/measure-precache-user.json";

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

export function buildSample(
  label: string,
  throttled: boolean,
  records: RequestRecord[],
  events: {
    homeAt: number;
    lessonAt: number;
    firstCardAt: number;
    markerSeen: boolean;
  },
): Sample {
  const since = (at: number) => at - events.homeAt;
  const firstAudio = records
    .filter((r) => r.cls === "opus" && r.startedAt >= events.lessonAt)
    .map((r) => r.finishedAt)
    .find((finishedAt): finishedAt is number => finishedAt !== null);
  return {
    label,
    throttled,
    peakInFlight: peakInFlight(records),
    mediaPeakInFlight: peakInFlight(records.filter((r) => r.cls !== "other")),
    protocols: [...new Set(records.map((r) => r.protocol).filter(Boolean))],
    markerSeen: events.markerSeen,
    homeAt: 0,
    lessonAt: since(events.lessonAt),
    firstCardAt: since(events.firstCardAt),
    firstAudioAfterCardMs:
      firstAudio !== undefined ? firstAudio - events.firstCardAt : null,
    windowMs: Date.now() - events.homeAt,
    beforeFirstCard: tally(
      records.filter((r) => r.startedAt < events.firstCardAt),
    ),
    inWindow: tally(records),
    requests: records.map((r) => ({ ...r })),
  };
}
