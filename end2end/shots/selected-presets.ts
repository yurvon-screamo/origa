import type { ScenarioDescriptor } from "./inventory.generated.ts";
import type { PresetId } from "./presets/registry.ts";

/**
 * The presets of the selected scenarios, deduplicated in selection
 * order. Unknown ids contribute nothing: the CLI validates the
 * selection against the inventory before this runs, and a dropped id
 * here must not invent a preset the inventory does not declare.
 */
export function presetsOfScenarios(
  descriptors: readonly ScenarioDescriptor[],
  scenarioIds: readonly string[],
): PresetId[] {
  const presetByScenario = new Map(
    descriptors.map((descriptor) => [descriptor.id, descriptor.preset]),
  );
  return [
    ...new Set(
      scenarioIds
        .map((id) => presetByScenario.get(id))
        .filter((preset): preset is PresetId => preset !== undefined),
    ),
  ];
}
