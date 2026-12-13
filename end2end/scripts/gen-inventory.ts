import { readFile, writeFile } from "node:fs/promises";
import { join } from "node:path";

import { repoRoot } from "../shots/config.ts";
import type { Inventory } from "../shots/inventory-toml.ts";
import { parseInventoryToml } from "../shots/inventory-toml.ts";

/**
 * Regenerates `shots/inventory.generated.ts` from `end2end/documentation/inventory.toml`
 * (uwuwu#1844). The TOML file is the source; the generated module is the
 * typed projection the harness imports. Run via `npm run shots -- gen-inventory`;
 * `--check` only verifies the committed projection matches.
 */

export const INVENTORY_PATH = join(
  repoRoot,
  "end2end",
  "documentation",
  "inventory.toml",
);
export const GEN_PATH = join(
  repoRoot,
  "end2end",
  "shots",
  "inventory.generated.ts",
);

export function renderGenModule(inventory: Inventory): string {
  const descriptorEntries = inventory.scenarios.map((scenario) => {
    const descriptor: Record<string, unknown> = {
      id: scenario.id,
      title: scenario.title,
      route: scenario.route ?? "",
      locale: scenario.locale,
      preset: scenario.preset,
    };
    if (scenario.auth !== undefined) descriptor.auth = scenario.auth;
    if (scenario.consent !== undefined) descriptor.consent = scenario.consent;
    if (scenario.baseURL !== undefined) descriptor.baseURL = scenario.baseURL;
    if (scenario.lessonSeed !== undefined)
      descriptor.lessonSeed = scenario.lessonSeed;
    return descriptor;
  });
  const descriptorsSource = descriptorEntries
    .map(
      (descriptor) =>
        `  ${JSON.stringify(descriptor.id)}: ${JSON.stringify(descriptor, null, 2).split("\n").join("\n  ")},`,
    )
    .join("\n");
  const rows = inventory.states.map((state) => {
    const row: Record<string, unknown> = {
      id: state.id,
      kind: state.kind,
      route: state.route,
      source: state.source,
      scenario: state.scenario,
      screens: [...state.screens],
      viewports: [...state.viewports],
    };
    if (state.viewportsReason !== undefined)
      row.viewportsReason = state.viewportsReason;
    row.status = state.status;
    if (state.exclusion !== undefined) row.exclusion = state.exclusion;
    if (state.aliasOf !== undefined) row.aliasOf = state.aliasOf;
    return row;
  });
  const publishedByFrame: Record<string, unknown> = {};
  for (const state of inventory.states) {
    for (const frame of state.published) {
      publishedByFrame[frame.frame] = {
        url: frame.url,
        uploadedSha256: frame.uploadedSha256,
        uploadedAt: frame.uploadedAt,
      };
    }
  }
  const scenarioFeatures: Record<string, string> = {};
  for (const scenario of inventory.scenarios)
    scenarioFeatures[scenario.id] = scenario.feature;

  return `// Generated from end2end/documentation/inventory.toml by
// scripts/gen-inventory.ts — do not edit by hand (uwuwu#1844).
import type { LessonPin } from "./pin.ts";
import type { PresetId } from "./presets/registry.ts";
import type { CoverageRow } from "./coverage-types.ts";
import type { InventoryState } from "./inventory-toml.ts";

export interface ScenarioDescriptor {
  id: string;
  title: string;
  route: string;
  locale: "ru-RU" | "en-US";
  baseURL?: string;
  preset: PresetId;
  auth?: "session" | "none";
  consent?: "preapproved" | "required";
  lessonSeed?: LessonPin;
}

export const descriptors: Record<string, ScenarioDescriptor> = {
${descriptorsSource}
};

export function listDescriptors(): ScenarioDescriptor[] {
  return Object.values(descriptors);
}

/** Coverage obligation rows, projected from [[states]] of the inventory. */
export const inventory: CoverageRow[] = ${JSON.stringify(rows, null, 2)};

/** Full inventory states including feature and published links. */
export const states: InventoryState[] = ${JSON.stringify(inventory.states, null, 2)};

/** Published CDN links keyed by full frame key. */
export const publishedByFrame: Record<
  string,
  { url: string; uploadedSha256: string; uploadedAt: string }
> = ${JSON.stringify(publishedByFrame, null, 2)};

/** Scenario id -> documentation feature folder. */
export const scenarioFeatures: Record<string, string> = ${JSON.stringify(scenarioFeatures, null, 2)};
`;
}

export async function regenerateInventory(checkOnly = false): Promise<boolean> {
  const parsed = parseInventoryToml(await readFile(INVENTORY_PATH, "utf-8"));
  const rendered = renderGenModule(parsed);
  if (checkOnly) {
    const current = await readFile(GEN_PATH, "utf-8").catch(() => "");
    return current === rendered;
  }
  await writeFile(GEN_PATH, rendered, "utf-8");
  return true;
}
