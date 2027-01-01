// Part of `static.ts`, extracted without behavior change (uwuwu#3493).
import { basename, join } from "node:path";
import type { StaticFrame, ShardSpec } from "./static";

export function selectFrames(
  frames: readonly StaticFrame[],
  options: {
    readonly files?: readonly string[];
    readonly shard?: ShardSpec;
  } = {},
): StaticFrame[] {
  let selected = [...frames];
  if (options.files && options.files.length > 0) {
    const wanted = new Set(options.files.map((file) => basename(file)));
    selected = selected.filter((frame) => wanted.has(basename(frame.file)));
  }
  if (options.shard && options.shard.total > 1) {
    const { index, total } = options.shard;
    const counts = new Map<string, number>();
    for (const frame of selected) {
      counts.set(frame.scenario, (counts.get(frame.scenario) ?? 0) + 1);
    }
    const loads = new Array<number>(total).fill(0);
    const assignment = new Map<string, number>();
    const ordered = [...counts.entries()].sort(
      (left, right) => right[1] - left[1] || left[0].localeCompare(right[0]),
    );
    for (const [scenario, count] of ordered) {
      let best = 0;
      for (let shard = 1; shard < total; shard++) {
        if (loads[shard] < loads[best]) best = shard;
      }
      assignment.set(scenario, best);
      loads[best] += count;
    }
    selected = selected.filter(
      (frame) => assignment.get(frame.scenario) === index,
    );
  }
  return selected.sort(
    (left, right) =>
      left.scenario.localeCompare(right.scenario) ||
      left.screen.localeCompare(right.screen) ||
      left.viewport.localeCompare(right.viewport),
  );
}

export function pushListSection<T>(
  lines: string[],
  title: string,
  items: readonly T[],
  render: (item: T) => string,
): void {
  if (items.length === 0) return;
  lines.push(`## ${title}`, "");
  for (const item of items) {
    lines.push(`- ${render(item)}`);
  }
  lines.push("");
}
