import { matchesScreen } from "./coverage-checks.ts";
import type { CoverageRow } from "./coverage-types.ts";
import { DEFAULT_VIEWPORTS, type ViewportTag } from "./viewports.ts";

/** A frame is in scope iff its viewport is outside the default pair and its row carries that tag. */
export function frameInScope(row: CoverageRow, viewport: string): boolean {
  return (
    !(DEFAULT_VIEWPORTS as string[]).includes(viewport) &&
    (row.viewports as readonly string[]).includes(viewport)
  );
}

/** Named tags of a row that sit outside the ADR-073 pair. */
export function extraViewports(row: CoverageRow): ViewportTag[] {
  return row.viewports.filter(
    (viewport) => !(DEFAULT_VIEWPORTS as ViewportTag[]).includes(viewport),
  );
}

function screenMatches(pattern: string, screen: string): boolean {
  // matchesScreen("*", ·) is false by design (coverage-checks); the bare
  // wildcard attributes every shot of the scenario to the row instead.
  return pattern === "*" || matchesScreen(pattern, screen);
}

/** The scoped row a captured frame belongs to, or null outside the scope. */
export function scopedRowForFrame(
  rows: readonly CoverageRow[],
  scenario: string,
  screen: string,
  viewport: string,
): CoverageRow | null {
  for (const row of rows) {
    if (row.scenario !== scenario || !frameInScope(row, viewport)) continue;
    if (row.screens.some((pattern) => screenMatches(pattern, screen))) {
      return row;
    }
  }
  return null;
}

export interface ShotCall {
  readonly screen: string;
  readonly marker: string;
}

/** `sink.shot(name, { marker })` calls of a scenario source text. */
export function parseShotCalls(text: string): ShotCall[] {
  const calls: ShotCall[] = [];
  const callRe = /sink\.shot\(\s*["']([^"']+)["']\s*,\s*\{([\s\S]*?)\}\s*\)/g;
  for (const match of text.matchAll(callRe)) {
    const marker = match[2]!.match(/\bmarker:\s*["']([^"']+)["']/)?.[1];
    if (marker) calls.push({ screen: match[1]!, marker });
  }
  return calls;
}

/**
 * Marker tokens of a row: the marker of every shot whose screen the row
 * claims (prefix patterns via matchesScreen, the bare "*" via all shots).
 */
export function markersForRow(
  row: CoverageRow,
  scenarioText: string,
): string[] {
  const calls = parseShotCalls(scenarioText);
  const tokens = new Set<string>();
  for (const call of calls) {
    if (row.screens.some((pattern) => screenMatches(pattern, call.screen))) {
      tokens.add(call.marker.replace(/^css=/, ""));
    }
  }
  return [...tokens].sort();
}

/** Full screen names as auxiliary tokens; zero hits is not an error. */
export function screenTokens(row: CoverageRow): string[] {
  const tokens = new Set<string>();
  for (const screen of row.screens) {
    if (screen === "*") continue;
    tokens.add(screen.endsWith("*") ? screen.slice(0, -1) : screen);
  }
  return [...tokens].filter((token) => token !== "");
}
