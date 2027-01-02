/**
 * The measurement sample: build one sample from the recorded
 * requests and the run events, and render it as a markdown table.
 */
import {
  peakInFlight,
  tally,
  type RequestRecord,
  type RequestTally,
} from "./precache-request-stats";

export interface Sample {
  label: string;
  throttled: boolean;
  peakInFlight: number;
  /** Peak in-flight over svg+opus only (the pre-cache storm surface). */
  mediaPeakInFlight: number;
  protocols: string[];
  markerSeen: boolean;
  /** Milliseconds since the run start; null when the event did not happen. */
  homeAt: number | null;
  lessonAt: number | null;
  firstCardAt: number | null;
  firstAudioAfterCardMs: number | null;
  windowMs: number;
  beforeFirstCard: RequestTally;
  inWindow: RequestTally;
  requests: RequestRecord[];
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

export function render(sample: Sample): string {
  const s = (ms: number | null) =>
    ms === null ? "—" : `${(ms / 1000).toFixed(1)} s`;
  const kib = (bytes: number) => `${(bytes / 1024).toFixed(0)} KiB`;
  const rows: Array<[string, string]> = [
    ["label", sample.label],
    ["throttle", sample.throttled ? "on" : "off"],
    ["protocol", sample.protocols.join(", ") || "—"],
    ["window", s(sample.windowMs)],
    ["pre-cache marker", sample.markerSeen ? "seen" : "not seen"],
    ["first card", s(sample.firstCardAt)],
    ["first audio after the card", s(sample.firstAudioAfterCardMs)],
    [
      "before the first card",
      `svg ${sample.beforeFirstCard.svg}, opus ${sample.beforeFirstCard.opus}, other ${sample.beforeFirstCard.other}, ${kib(sample.beforeFirstCard.bytes)}`,
    ],
    [
      "in the window",
      `svg ${sample.inWindow.svg}, opus ${sample.inWindow.opus}, other ${sample.inWindow.other}, ${kib(sample.inWindow.bytes)}`,
    ],
    ["peak in-flight", String(sample.peakInFlight)],
    ["peak in-flight (svg+opus)", String(sample.mediaPeakInFlight)],
  ];
  return rows.map(([name, value]) => `| ${name} | ${value} |`).join("\n");
}
