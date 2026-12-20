/**
 * Canonical serializer of the documentation inventory TOML subset
 * (uwuwu#1844 review split: the parser stays in inventory-toml.ts).
 *
 * Emits the one key order the strict parser accepts; round-tripping a
 * parsed inventory reproduces the canonical bytes exactly.
 */
import type {
  Inventory,
  InventoryScenario,
  InventoryState,
} from "./inventory-toml.ts";

function quote(value: string): string {
  return `"${value.replace(/\\/g, "\\\\").replace(/"/g, '\\"').replace(/\n/g, "\\n")}"`;
}

function stringArray(values: readonly string[]): string {
  return `[${values.map(quote).join(", ")}]`;
}

/** Serializes the inventory in the one canonical key order of the subset. */
export function serializeInventoryToml(inventory: Inventory): string {
  const lines: string[] = [
    "# Documentation inventory — the single source of truth for shot",
    "# scenarios and coverage obligations (uwuwu#1844). Edit by hand inside",
    "# the subset, then regenerate the projection:",
    "#   npm run shots -- gen-inventory",
    "",
  ];
  for (const scenario of inventory.scenarios) {
    emitScenario(lines, scenario);
  }
  for (const state of inventory.states) {
    emitState(lines, state);
  }
  return `${lines.join("\n").trimEnd()}\n`;
}

function emitScenario(lines: string[], scenario: InventoryScenario): void {
  lines.push("[[scenarios]]");
  lines.push(`id = ${quote(scenario.id)}`);
  lines.push(`title = ${quote(scenario.title)}`);
  if (scenario.route !== null) lines.push(`route = ${quote(scenario.route)}`);
  lines.push(`locale = ${quote(scenario.locale)}`);
  lines.push(`preset = ${quote(scenario.preset)}`);
  if (scenario.auth !== undefined) lines.push(`auth = ${quote(scenario.auth)}`);
  if (scenario.consent !== undefined)
    lines.push(`consent = ${quote(scenario.consent)}`);
  if (scenario.baseURL !== undefined)
    lines.push(`baseURL = ${quote(scenario.baseURL)}`);
  lines.push(`feature = ${quote(scenario.feature)}`);
  if (scenario.lessonSeed !== undefined) {
    const { seed, expect, acquaintance, note } = scenario.lessonSeed;
    const parts = [`seed = ${seed}`];
    if (expect !== undefined) {
      const atCard =
        expect.atCard === undefined ? "" : `, atCard = ${expect.atCard}`;
      parts.push(
        `expect = { kind = ${quote(expect.kind)}, withinCards = ${expect.withinCards}${atCard} }`,
      );
    }
    if (acquaintance !== undefined) {
      parts.push(
        `acquaintance = { grammarCardId = ${quote(acquaintance.grammarCardId)} }`,
      );
    }
    parts.push(`note = ${quote(note)}`);
    lines.push(`lessonSeed = { ${parts.join(", ")} }`);
  }
  lines.push("");
}

function emitState(lines: string[], state: InventoryState): void {
  lines.push("[[states]]");
  lines.push(`id = ${quote(state.id)}`);
  lines.push(`kind = ${quote(state.kind)}`);
  if (state.route !== null) lines.push(`route = ${quote(state.route)}`);
  lines.push(`source = ${quote(state.source)}`);
  if (state.scenario !== null)
    lines.push(`scenario = ${quote(state.scenario)}`);
  lines.push(`screens = ${stringArray(state.screens)}`);
  lines.push(`viewports = ${stringArray(state.viewports)}`);
  if (state.viewportsReason !== undefined) {
    lines.push(`viewportsReason = ${quote(state.viewportsReason)}`);
  }
  lines.push(`status = ${quote(state.status)}`);
  if (state.exclusion !== undefined) {
    const { code, reason, source } = state.exclusion;
    const sourcePart =
      source === undefined ? "" : `, source = ${quote(source)}`;
    lines.push(
      `exclusion = { code = ${quote(code)}, reason = ${quote(reason)}${sourcePart} }`,
    );
  }
  if (state.aliasOf !== undefined)
    lines.push(`aliasOf = ${quote(state.aliasOf)}`);
  lines.push(`feature = ${quote(state.feature)}`);
  for (const frame of state.published) {
    lines.push("");
    lines.push("[[states.published]]");
    lines.push(`frame = ${quote(frame.frame)}`);
    lines.push(`url = ${quote(frame.url)}`);
    lines.push(`uploadedSha256 = ${quote(frame.uploadedSha256)}`);
    lines.push(`uploadedAt = ${quote(frame.uploadedAt)}`);
  }
  lines.push("");
}
