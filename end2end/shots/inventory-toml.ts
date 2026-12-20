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

import {
  asNumber,
  asRecord,
  asString,
  parseValue,
  TomlError,
  type RawValue,
} from "./inventory-toml-values.ts";

export interface LessonSeedPin {
  readonly seed: number;
  readonly expect?: {
    readonly kind: string;
    readonly withinCards: number;
    readonly atCard?: number;
  };
  readonly acquaintance?: {
    readonly grammarCardId: string;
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

interface RawEntry {
  readonly values: Record<string, RawValue>;
  readonly line: number;
}

type SectionName = "scenarios" | "states" | "published";

interface SectionReader {
  readonly scenarioEntries: RawEntry[];
  readonly stateEntries: { entry: RawEntry; published: RawEntry[] }[];
  section: SectionName | null;
  current: RawEntry | null;
}

function openSection(
  reader: SectionReader,
  name: string,
  lineNo: number,
): void {
  const fresh = (): RawEntry => ({ values: {}, line: lineNo });
  if (name === "scenarios") {
    reader.section = "scenarios";
    reader.current = fresh();
    reader.scenarioEntries.push(reader.current);
  } else if (name === "states") {
    reader.section = "states";
    reader.current = fresh();
    reader.stateEntries.push({ entry: reader.current, published: [] });
  } else if (name === "states.published") {
    const owner = reader.stateEntries[reader.stateEntries.length - 1];
    if (!owner) throw new TomlError(lineNo, "published without a state");
    reader.section = "published";
    reader.current = fresh();
    owner.published.push(reader.current);
  } else {
    throw new TomlError(lineNo, `unknown section ${name}`);
  }
}

function readKeyLine(
  reader: SectionReader,
  line: string,
  lineNo: number,
): void {
  const { section, current } = reader;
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

/** Parses the canonical TOML subset; throws `inventory.toml:<line>: …`. */
export function parseInventoryToml(text: string): Inventory {
  const reader: SectionReader = {
    scenarioEntries: [],
    stateEntries: [],
    section: null,
    current: null,
  };
  const lines = text.split("\n");
  for (let index = 0; index < lines.length; index += 1) {
    const lineNo = index + 1;
    const line = (lines[index] as string).trim();
    if (line === "" || line.startsWith("#")) continue;
    if (line.startsWith("[[")) {
      if (!line.endsWith("]]"))
        throw new TomlError(lineNo, "malformed section header");
      openSection(reader, line.slice(2, -2).trim(), lineNo);
      continue;
    }
    if (line.startsWith("["))
      throw new TomlError(lineNo, "plain sections are outside the subset");
    readKeyLine(reader, line, lineNo);
  }

  const scenarios = reader.scenarioEntries.map((entry) => toScenario(entry));
  const states = reader.stateEntries.map(({ entry, published }) =>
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
  const expect =
    seed.expect === undefined
      ? undefined
      : asRecord(seed.expect, line, "lessonSeed.expect");
  const acquaintance =
    seed.acquaintance === undefined
      ? undefined
      : asRecord(seed.acquaintance, line, "lessonSeed.acquaintance");
  if (expect === undefined && acquaintance === undefined) {
    // A seed alone orders nothing: a walk pin needs its expect order,
    // a seed-only pin needs the acquaintance card it orders.
    throw new TomlError(
      line,
      "lessonSeed must carry expect and/or acquaintance",
    );
  }
  return {
    ...base,
    lessonSeed: {
      seed: asNumber(seed.seed, line, "lessonSeed.seed"),
      ...(expect === undefined
        ? {}
        : {
            expect: {
              kind: asString(expect.kind, line, "lessonSeed.expect.kind"),
              withinCards: asNumber(
                expect.withinCards,
                line,
                "lessonSeed.expect.withinCards",
              ),
              ...(expect.atCard === undefined
                ? {}
                : {
                    atCard: asNumber(
                      expect.atCard,
                      line,
                      "lessonSeed.expect.atCard",
                    ),
                  }),
            },
          }),
      ...(acquaintance === undefined
        ? {}
        : {
            acquaintance: {
              grammarCardId: asString(
                acquaintance.grammarCardId,
                line,
                "lessonSeed.acquaintance.grammarCardId",
              ),
            },
          }),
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

export { serializeInventoryToml } from "./inventory-toml-serialize.ts";
