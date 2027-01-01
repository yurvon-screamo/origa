// Part of `static.ts`, extracted without behavior change (uwuwu#3493).
import { frameImagePath } from "../frames.ts";
import type { FrameEntry } from "../frames.ts";
import type { StaticFrame } from "./static";

export function registryImagePath(
  entry: Pick<FrameEntry, "scenario" | "screen" | "viewport" | "locale">,
  docDir: string,
): string {
  return frameImagePath(entry, docDir);
}

export function registryFrame(entry: FrameEntry, docDir: string): StaticFrame {
  return {
    scenario: entry.scenario,
    screen: entry.screen,
    viewport: entry.viewport,
    locale: entry.locale,
    route: entry.route,
    file: registryImagePath(entry, docDir),
    sha256: entry.sha256,
    width: entry.width,
    height: entry.height,
    fullPage: entry.fullPage,
  };
}
