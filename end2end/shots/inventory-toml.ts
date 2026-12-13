/**
 * Strict parser and canonical serializer for the documentation inventory
 * (`end2end/documentation/inventory.toml`, uwuwu#1844).
 *
 * The inventory is the single source of truth for shot scenarios and
 * coverage obligations. This module implements exactly the TOML subset the
 * canonical generator emits: `[[scenarios]]` / `[[states]]` /
 * `[[states.published]]` sections, double-quoted strings (only `\"`, `\\`
 * and `\n` escapes), integers, booleans, one-line string arrays, one-line
 * inline tables, and whole-line `#` comments. Anything else — unknown key,
 * duplicate key, unterminated string, misplaced section — is a loud error
 * naming the line, so a hand edit outside the subset cannot silently rot.
 */

export interface LessonSeedPin {
  readonly seed: number;
  readonly expect: {
    readonly kind: string;
    readonly withinCards: number;
    readonly atCard?: number;
  };
  readonly note: string;
}

export interface InventoryScenario {
  readonly id: string;
  readonly title: string;
  readonly route: string | null;
  readonly locale: string;
  readonly preset: string;
  readonly auth?: string;
  readonly consent?: string;
  readonly baseURL?: string;
  readonly feature: string;
  readonly lessonSeed?: LessonSeedPin;
}

export interface PublishedFrame {
  /** Full frame key: `<scenario>--<screen>--<viewport>--<locale>`. */
  readonly frame: string;
  readonly url: string;
  readonly uploadedSha256: string;
  readonly uploadedAt: string;
}

export interface InventoryState {
  readonly id: string;
  readonly kind: string;
  readonly route: string | null;
  readonly source: string;
  readonly scenario: string | null;
  readonly screens: readonly string[];
  readonly viewports: readonly string[];
  readonly viewportsReason?: string;
  readonly status: string;
  readonly exclusion?: {
    readonly code: string;
    readonly reason: string;
    readonly source?: string;
  };
  readonly aliasOf?: string;
  readonly feature: string;
  readonly published: readonly PublishedFrame[];
}

export interface Inventory {
  readonly scenarios: readonly InventoryScenario[];
  readonly states: readonly InventoryState[];
}

const SCENARIO_KEYS = new Set([
  "id",
  "title",
  "route",
  "locale",
  "preset",
  "auth",
  "consent",
  "baseURL",
  "feature",
  "lessonSeed",
]);
const STATE_KEYS = new Set([
  "id",
  "kind",
  "route",
  "source",
  "scenario",
  "screens",
  "viewports",
  "viewportsReason",
  "status",
  "exclusion",
  "aliasOf",
  "feature",
]);
const PUBLISHED_KEYS = new Set([
  "frame",
  "url",
  "uploadedSha256",
  "uploadedAt",
]);

interface RawTable {
  readonly [key: string]: RawValue;
}
type RawValue = string | number | boolean | string[] | RawTable;

class TomlError extends Error {
  constructor(line: number, message: string) {
    super(`inventory.toml:${line}: ${message}`);
    this.name = "TomlError";
  }
}

function parseString(raw: string, line: number): string {
  let out = "";
  for (let i = 1; i < raw.length; i += 1) {
    const ch = raw[i] as string;
    if (ch === '"') {
      if (raw.slice(i + 1).trim() !== "") {
        throw new TomlError(line, "characters after closing quote");
      }
      return out;
    }
    if (ch === "\\") {
      const next = raw[i + 1];
      if (next === '"') out += '"';
      else if (next === "\\") out += "\\";
      else if (next === "n") out += "\n";
      else throw new TomlError(line, `unsupported escape \\${next ?? ""}`);
      i += 1;
      continue;
    }
    out += ch;
  }
  throw new TomlError(line, "unterminated string");
}

function splitTopLevel(raw: string, line: number): string[] {
  const parts: string[] = [];
  let depth = 0;
  let inString = false;
  let current = "";
  for (let i = 0; i < raw.length; i += 1) {
    const ch = raw[i] as string;
    if (inString) {
      current += ch;
      if (ch === "\\") {
        current += raw[i + 1] ?? "";
        i += 1;
      } else if (ch === '"') inString = false;
      continue;
    }
    if (ch === '"') inString = true;
    else if (ch === "[" || ch === "{") depth += 1;
    else if (ch === "]" || ch === "}") depth -= 1;
    if (ch === "," && depth === 0 && !inString) {
      parts.push(current);
      current = "";
      continue;
    }
    current += ch;
  }
  if (inString) throw new TomlError(line, "unterminated string");
  if (current.trim() !== "") parts.push(current);
  return parts;
}

function parseValue(raw: string, line: number): RawValue {
  const text = raw.trim();
  if (text.startsWith('"')) return parseString(text, line);
  if (text.startsWith("[")) {
    if (!text.endsWith("]")) throw new TomlError(line, "unterminated array");
    const inner = text.slice(1, -1).trim();
    if (inner === "") return [];
    return splitTopLevel(inner, line).map((part) => {
      const value = parseValue(part, line);
      if (typeof value !== "string") {
        throw new TomlError(line, "array items must be strings");
      }
      return value;
    });
  }
  if (text.startsWith("{")) {
    if (!text.endsWith("}"))
      throw new TomlError(line, "unterminated inline table");
    const inner = text.slice(1, -1).trim();
    const table: Record<string, RawValue> = {};
    if (inner === "") return table;
    for (const part of splitTopLevel(inner, line)) {
      const eq = part.indexOf("=");
      if (eq < 0)
        throw new TomlError(line, `malformed inline entry: ${part.trim()}`);
      const key = part.slice(0, eq).trim();
      if (key in table) throw new TomlError(line, `duplicate key ${key}`);
      table[key] = parseValue(part.slice(eq + 1), line);
    }
    return table;
  }
  if (text === "true") return true;
  if (text === "false") return false;
  if (/^-?\d+$/.test(text)) return Number.parseInt(text, 10);
  throw new TomlError(line, `unsupported value: ${text}`);
}

function asString(
  value: RawValue | undefined,
  line: number,
  key: string,
): string {
  if (typeof value !== "string")
    throw new TomlError(line, `${key} must be a string`);
  return value;
}

function asNumber(
  value: RawValue | undefined,
  line: number,
  key: string,
): number {
  if (typeof value !== "number")
    throw new TomlError(line, `${key} must be an integer`);
  return value;
}

function asRecord(
  value: RawValue | undefined,
  line: number,
  key: string,
): Record<string, RawValue> {
  if (
    value === undefined ||
    value === null ||
    typeof value !== "object" ||
    Array.isArray(value)
  ) {
    throw new TomlError(line, `${key} must be an inline table`);
  }
  return value as Record<string, RawValue>;
}

interface RawEntry {
  readonly values: Record<string, RawValue>;
  readonly line: number;
}

/** Parses the canonical TOML subset; throws `inventory.toml:<line>: …`. */
export function parseInventoryToml(text: string): Inventory {
  const scenarioEntries: RawEntry[] = [];
  const stateEntries: { entry: RawEntry; published: RawEntry[] }[] = [];
  let section: "scenarios" | "states" | "published" | null = null;
  let current: RawEntry | null = null;

  const lines = text.split("\n");
  for (let index = 0; index < lines.length; index += 1) {
    const lineNo = index + 1;
    const line = (lines[index] as string).trim();
    if (line === "" || line.startsWith("#")) continue;
    if (line.startsWith("[[")) {
      if (!line.endsWith("]]"))
        throw new TomlError(lineNo, "malformed section header");
      const name = line.slice(2, -2).trim();
      if (name === "scenarios") {
        section = "scenarios";
        current = { values: {}, line: lineNo };
        scenarioEntries.push(current);
      } else if (name === "states") {
        section = "states";
        current = { values: {}, line: lineNo };
        stateEntries.push({ entry: current, published: [] });
      } else if (name === "states.published") {
        const owner = stateEntries[stateEntries.length - 1];
        if (!owner) throw new TomlError(lineNo, "published without a state");
        section = "published";
        current = { values: {}, line: lineNo };
        owner.published.push(current);
      } else {
        throw new TomlError(lineNo, `unknown section ${name}`);
      }
      continue;
    }
    if (line.startsWith("["))
      throw new TomlError(lineNo, "plain sections are outside the subset");
    if (!current || !section)
      throw new TomlError(lineNo, "key outside any section");
    const eq = line.indexOf("=");
    if (eq < 0) throw new TomlError(lineNo, "expected key = value");
    const key = line.slice(0, eq).trim();
    const allowed =
      section === "scenarios"
        ? SCENARIO_KEYS
        : section === "states"
          ? STATE_KEYS
          : PUBLISHED_KEYS;
    if (!allowed.has(key))
      throw new TomlError(lineNo, `unknown key ${key} in [[${section}]]`);
    if (key in current.values)
      throw new TomlError(lineNo, `duplicate key ${key}`);
    current.values[key] = parseValue(line.slice(eq + 1), lineNo);
  }

  const scenarios = scenarioEntries.map((entry) => toScenario(entry));
  const states = stateEntries.map(({ entry, published }) =>
    toState(entry, published),
  );
  return { scenarios, states };
}

function toScenario(entry: RawEntry): InventoryScenario {
  const v = entry.values;
  const line = entry.line;
  const base: InventoryScenario = {
    id: asString(v.id, line, "id"),
    title: asString(v.title, line, "title"),
    route: v.route === undefined ? null : asString(v.route, line, "route"),
    locale: asString(v.locale, line, "locale"),
    preset: asString(v.preset, line, "preset"),
    auth: v.auth === undefined ? undefined : asString(v.auth, line, "auth"),
    consent:
      v.consent === undefined
        ? undefined
        : asString(v.consent, line, "consent"),
    baseURL:
      v.baseURL === undefined
        ? undefined
        : asString(v.baseURL, line, "baseURL"),
    feature: asString(v.feature, line, "feature"),
  };
  if (v.lessonSeed === undefined) return base;
  const seed = asRecord(v.lessonSeed, line, "lessonSeed");
  const expect = asRecord(seed.expect, line, "lessonSeed.expect");
  return {
    ...base,
    lessonSeed: {
      seed: asNumber(seed.seed, line, "lessonSeed.seed"),
      expect: {
        kind: asString(expect.kind, line, "lessonSeed.expect.kind"),
        withinCards: asNumber(
          expect.withinCards,
          line,
          "lessonSeed.expect.withinCards",
        ),
        atCard:
          expect.atCard === undefined
            ? undefined
            : asNumber(expect.atCard, line, "lessonSeed.expect.atCard"),
      },
      note: asString(seed.note, line, "lessonSeed.note"),
    },
  };
}

function toState(entry: RawEntry, published: RawEntry[]): InventoryState {
  const v = entry.values;
  const line = entry.line;
  const screens = v.screens;
  if (!Array.isArray(screens))
    throw new TomlError(line, "screens must be an array");
  const viewports = v.viewports;
  if (!Array.isArray(viewports))
    throw new TomlError(line, "viewports must be an array");
  const state: InventoryState = {
    id: asString(v.id, line, "id"),
    kind: asString(v.kind, line, "kind"),
    route: v.route === undefined ? null : asString(v.route, line, "route"),
    source: asString(v.source, line, "source"),
    scenario:
      v.scenario === undefined ? null : asString(v.scenario, line, "scenario"),
    screens,
    viewports,
    viewportsReason:
      v.viewportsReason === undefined
        ? undefined
        : asString(v.viewportsReason, line, "viewportsReason"),
    status: asString(v.status, line, "status"),
    aliasOf:
      v.aliasOf === undefined
        ? undefined
        : asString(v.aliasOf, line, "aliasOf"),
    feature: asString(v.feature, line, "feature"),
    published: published.map((item) => {
      const pv = item.values;
      return {
        frame: asString(pv.frame, item.line, "published.frame"),
        url: asString(pv.url, item.line, "published.url"),
        uploadedSha256: asString(
          pv.uploadedSha256,
          item.line,
          "published.uploadedSha256",
        ),
        uploadedAt: asString(pv.uploadedAt, item.line, "published.uploadedAt"),
      };
    }),
  };
  if (v.exclusion === undefined) return state;
  const exclusion = asRecord(v.exclusion, line, "exclusion");
  return {
    ...state,
    exclusion: {
      code: asString(exclusion.code, line, "exclusion.code"),
      reason: asString(exclusion.reason, line, "exclusion.reason"),
      source:
        exclusion.source === undefined
          ? undefined
          : asString(exclusion.source, line, "exclusion.source"),
    },
  };
}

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
    lines.push("[[scenarios]]");
    lines.push(`id = ${quote(scenario.id)}`);
    lines.push(`title = ${quote(scenario.title)}`);
    if (scenario.route !== null) lines.push(`route = ${quote(scenario.route)}`);
    lines.push(`locale = ${quote(scenario.locale)}`);
    lines.push(`preset = ${quote(scenario.preset)}`);
    if (scenario.auth !== undefined)
      lines.push(`auth = ${quote(scenario.auth)}`);
    if (scenario.consent !== undefined)
      lines.push(`consent = ${quote(scenario.consent)}`);
    if (scenario.baseURL !== undefined)
      lines.push(`baseURL = ${quote(scenario.baseURL)}`);
    lines.push(`feature = ${quote(scenario.feature)}`);
    if (scenario.lessonSeed !== undefined) {
      const { seed, expect, note } = scenario.lessonSeed;
      const atCard =
        expect.atCard === undefined ? "" : `, atCard = ${expect.atCard}`;
      lines.push(
        `lessonSeed = { seed = ${seed}, expect = { kind = ${quote(expect.kind)}, withinCards = ${expect.withinCards}${atCard} }, note = ${quote(note)} }`,
      );
    }
    lines.push("");
  }
  for (const state of inventory.states) {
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
  return `${lines.join("\n").trimEnd()}\n`;
}
