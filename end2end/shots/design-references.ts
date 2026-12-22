import { readdir, readFile, writeFile } from "node:fs/promises";
import { join } from "node:path";

import { documentationDir, matchesScreenPattern } from "./frames.ts";
import {
  descriptors,
  scenarioFeatures,
  states as inventoryStates,
} from "./inventory.generated.ts";
import type { InventoryState } from "./inventory-toml.ts";
import {
  parseValue,
  TomlError,
  type RawValue,
} from "./inventory-toml-values.ts";

/**
 * Design references: the machine link between a state of the documentation
 * inventory and its etalon in `design/` (the analog of foilcap#2404 and
 * uwuwu#2419, ADR-042 / ADR-127).
 *
 * `end2end/documentation/design-references.toml` is the only input: one row
 * per state — either etalon PNGs (paths relative to `design/`, only screens
 * of `design/manifest.json`) or an explicit reason. From the table the
 * «План и факт» block of every feature README is generated between the
 * `references:generated` markers: the fact frame next to the etalon, per
 * state, screen and viewport. `npm run gen-references` rewrites the blocks,
 * `--check` only verifies them. There is no pixel gate: an etalon is a
 * Chromium render of HTML, a fact frame is the running app.
 */

export const BLOCK_HEADING = "## План и факт";
export const REFERENCES_START = "<!-- references:generated -->";
export const REFERENCES_END = "<!-- /references:generated -->";
/** The README section the block goes before when the markers are not there yet. */
const INSERT_BEFORE = "## Что может сделать пользователь";
/** From `end2end/documentation/features/<feature>/README.md` to the repository root. */
const ROOT_PREFIX = "../../../../";
const ETALON_DIR = "design";
const TABLE_NAME = "design-references.toml";
/** Canvas nodes at least this wide are desktop etalons; narrower ones are mobile. */
const DESKTOP_MIN_WIDTH = 600;

const BLOCK_INTRO =
  "«План» — эталон из дизайна (каталог `design/`), «факт» — снимок текущей " +
  "реализации. Строка — состояние, его экран и размер; связь состояния с " +
  "эталоном ведёт таблица `documentation/design-references.toml`. Блок между " +
  "маркерами `references:generated` собирает команда `gen-references`, руками " +
  "его не менять.";
const TABLE_HEADER =
  "| Состояние | Экран | Размер | Факт | План |\n| --- | --- | --- | --- | --- |";

export interface ScreenReferences {
  readonly screen: string;
  readonly references: readonly string[];
  readonly line: number;
}

export interface StateReferences {
  readonly id: string;
  readonly line: number;
  /** Etalon PNGs relative to `design/`; empty when `reason` is set. */
  readonly references: readonly string[];
  readonly reason: string | null;
  readonly screens: readonly ScreenReferences[];
}

export interface DesignOnlyRow {
  readonly png: string;
  readonly reason: string;
  readonly line: number;
}

export interface DesignReferences {
  readonly states: readonly StateReferences[];
  readonly designOnly: readonly DesignOnlyRow[];
}

export interface EtalonScreen {
  readonly png: string | null;
  readonly title: string;
  readonly width: number;
  readonly height: number;
}

export interface EtalonManifest {
  readonly screens: Readonly<Record<string, EtalonScreen>>;
}

/** A committed fact frame: `<folder>/screenshots/<file>` of the documentation contour. */
export interface FrameName {
  readonly folder: string;
  readonly scenario: string;
  readonly screen: string;
  readonly viewport: string;
  readonly locale: string;
  readonly file: string;
}

export interface ScenarioLabel {
  readonly title: string;
  readonly locale?: string;
}

export interface RenderInput {
  readonly feature: string;
  readonly states: readonly InventoryState[];
  readonly descriptors: Readonly<Record<string, ScenarioLabel>>;
  /** Feature folder of a scenario (a scenario may shoot frames for another feature's state). */
  readonly scenarioFeatures: Readonly<Record<string, string>>;
  readonly table: DesignReferences;
  readonly manifest: EtalonManifest;
  readonly frames: readonly FrameName[];
}

export interface ReferencesResult {
  /** Features whose README changed (write mode). */
  readonly written: string[];
  /** Features whose README differs from the table (check mode). */
  readonly drift: string[];
  /** Table rows rendered across the features. */
  readonly rows: number;
}

class ReferencesError extends Error {
  constructor(line: number, message: string) {
    super(`${TABLE_NAME}:${line}: ${message}`);
    this.name = "ReferencesError";
  }
}

interface RawRow {
  readonly values: Record<string, RawValue>;
  readonly line: number;
}

type Section = "state" | "state.screen" | "design_only";

const SECTION_KEYS: Readonly<Record<Section, ReadonlySet<string>>> = {
  state: new Set(["id", "references", "reason"]),
  "state.screen": new Set(["screen", "references"]),
  design_only: new Set(["png", "reason"]),
};

function readText(row: RawRow, key: string): string | undefined {
  const value = row.values[key];
  if (value === undefined) return undefined;
  if (typeof value !== "string")
    throw new ReferencesError(row.line, `${key} must be a string`);
  return value;
}

function readPngList(row: RawRow, key: string): string[] | undefined {
  const value = row.values[key];
  if (value === undefined) return undefined;
  if (!Array.isArray(value))
    throw new ReferencesError(row.line, `${key} must be an array of strings`);
  return value.map((item) => {
    if (typeof item !== "string" || item.trim() === "")
      throw new ReferencesError(
        row.line,
        `${key} must be an array of non-empty strings`,
      );
    return item;
  });
}

function readNonBlank(row: RawRow, key: string): string | null {
  const value = readText(row, key);
  if (value === undefined) return null;
  if (value.trim() === "")
    throw new ReferencesError(row.line, `${key} must not be blank`);
  return value;
}

/** Parses the table; a row outside the subset is a loud error naming the line. */
export function parseDesignReferences(tableText: string): DesignReferences {
  const fail = (line: number, message: string): Error =>
    new ReferencesError(line, message);
  const stateRows: { row: RawRow; screens: RawRow[] }[] = [];
  const designOnlyRows: RawRow[] = [];
  let section: Section | null = null;
  let current: RawRow | null = null;
  const lines = tableText.split("\n");
  for (let index = 0; index < lines.length; index += 1) {
    const lineNo = index + 1;
    const line = (lines[index] as string).trim();
    if (line === "" || line.startsWith("#")) continue;
    if (line.startsWith("[[")) {
      if (!line.endsWith("]]")) throw fail(lineNo, "malformed section header");
      const name = line.slice(2, -2).trim();
      const fresh = (): RawRow => ({ values: {}, line: lineNo });
      if (name === "state") {
        section = "state";
        current = fresh();
        stateRows.push({ row: current, screens: [] });
      } else if (name === "state.screen") {
        const owner = stateRows[stateRows.length - 1];
        if (!owner) throw fail(lineNo, "state.screen without a state");
        section = "state.screen";
        current = fresh();
        owner.screens.push(current);
      } else if (name === "design_only") {
        section = "design_only";
        current = fresh();
        designOnlyRows.push(current);
      } else {
        throw fail(lineNo, `unknown section ${name}`);
      }
      continue;
    }
    if (line.startsWith("["))
      throw fail(lineNo, "plain sections are outside the subset");
    if (!current || !section) throw fail(lineNo, "key outside any section");
    const eq = line.indexOf("=");
    if (eq < 0) throw fail(lineNo, "expected key = value");
    const key = line.slice(0, eq).trim();
    if (!SECTION_KEYS[section].has(key))
      throw fail(lineNo, `unknown key ${key} in [[${section}]]`);
    if (key in current.values) throw fail(lineNo, `duplicate key ${key}`);
    try {
      current.values[key] = parseValue(line.slice(eq + 1), lineNo);
    } catch (error) {
      if (error instanceof TomlError)
        throw fail(lineNo, error.message.replace(/^inventory\.toml:\d+: /, ""));
      throw error;
    }
  }

  const states = stateRows.map(({ row, screens }) => {
    const id = readText(row, "id") ?? "";
    if (id === "") throw fail(row.line, "id must not be empty");
    const references = readPngList(row, "references") ?? [];
    const reason = readNonBlank(row, "reason");
    if (references.length > 0 === (reason !== null))
      throw fail(row.line, `${id}: exactly one of references or reason`);
    const stateScreens = screens.map((screenRow) => {
      if (references.length === 0)
        throw fail(
          screenRow.line,
          `${id}: state.screen needs state references`,
        );
      const screen = readText(screenRow, "screen") ?? "";
      if (screen === "") throw fail(screenRow.line, "screen must not be empty");
      const screenReferences = readPngList(screenRow, "references") ?? [];
      if (screenReferences.length === 0)
        throw fail(
          screenRow.line,
          `${id}.${screen}: references must not be empty`,
        );
      return { screen, references: screenReferences, line: screenRow.line };
    });
    return { id, line: row.line, references, reason, screens: stateScreens };
  });
  const designOnly = designOnlyRows.map((row) => {
    const png = readNonBlank(row, "png");
    const reason = readNonBlank(row, "reason");
    if (png === null) throw fail(row.line, "png is required");
    if (reason === null) throw fail(row.line, "reason is required");
    return { png, reason, line: row.line };
  });
  return { states, designOnly };
}

/** `design/manifest.json` of the Stitch sync; a wrong shape is a loud error. */
export function parseEtalonManifest(json: string): EtalonManifest {
  const fail = (message: string): Error =>
    new Error(`${ETALON_DIR}/manifest.json: ${message}`);
  let parsed: unknown;
  try {
    parsed = JSON.parse(json);
  } catch {
    throw fail("not JSON");
  }
  if (typeof parsed !== "object" || parsed === null)
    throw fail("not an object");
  const raw = (parsed as { screens?: unknown }).screens;
  if (typeof raw !== "object" || raw === null) throw fail("no screens object");
  const screens: Record<string, EtalonScreen> = {};
  for (const [uri, value] of Object.entries(raw as Record<string, unknown>)) {
    if (typeof value !== "object" || value === null)
      throw fail(`${uri}: not an object`);
    const entry = value as Record<string, unknown>;
    const size = (key: string): number =>
      typeof entry[key] === "number" ? (entry[key] as number) : 0;
    screens[uri] = {
      png: typeof entry.png === "string" ? entry.png : null,
      title: typeof entry.title === "string" ? entry.title : uri,
      width: size("width"),
      height: size("height"),
    };
  }
  return { screens };
}

/** Every PNG the manifest names (the etalons a reference may point at). */
export function etalonPngs(manifest: EtalonManifest): Set<string> {
  const pngs = new Set<string>();
  for (const screen of Object.values(manifest.screens)) {
    if (screen.png !== null) pngs.add(screen.png);
  }
  return pngs;
}

/** Every etalon a table row points at, state rows and screen rows alike. */
export function referencedPngs(table: DesignReferences): Set<string> {
  const pngs = new Set<string>();
  for (const state of table.states) {
    for (const png of state.references) pngs.add(png);
    for (const screen of state.screens)
      for (const png of screen.references) pngs.add(png);
  }
  return pngs;
}

/**
 * Structural problems of the table against the live inventory and manifest.
 * An empty list is the contract: every state has its row, every reference is
 * a manifest etalon, every etalon is either referenced or accounted for in
 * `design_only`. Whether the etalon is the right one for the state is the
 * owner's call — no check here can see it.
 */
export function referenceTableProblems(
  table: DesignReferences,
  states: readonly InventoryState[],
  manifest: EtalonManifest,
): string[] {
  const problems: string[] = [];
  const pngs = etalonPngs(manifest);
  const rows = new Map<string, StateReferences>();
  for (const row of table.states) {
    if (rows.has(row.id)) problems.push(`${row.id}: duplicate state row`);
    rows.set(row.id, row);
  }
  for (const state of states) {
    if (!rows.has(state.id))
      problems.push(`${state.id}: no row in ${TABLE_NAME}`);
  }
  const known = new Set(states.map((state) => state.id));
  for (const id of rows.keys()) {
    if (!known.has(id))
      problems.push(`${id}: row without a state in the inventory`);
  }
  for (const row of table.states) {
    for (const png of row.references)
      if (!pngs.has(png))
        problems.push(`${row.id}: ${png} is not a manifest etalon`);
    const state = states.find((item) => item.id === row.id);
    for (const screen of row.screens) {
      if (!state?.screens.includes(screen.screen))
        problems.push(
          `${row.id}: screen ${screen.screen} is not one of its inventory screens`,
        );
      for (const png of screen.references)
        if (!pngs.has(png))
          problems.push(
            `${row.id}.${screen.screen}: ${png} is not a manifest etalon`,
          );
    }
  }
  const referenced = referencedPngs(table);
  const designOnly = new Set<string>();
  for (const row of table.designOnly) {
    if (designOnly.has(row.png))
      problems.push(`${row.png}: duplicate design_only row`);
    designOnly.add(row.png);
    if (!pngs.has(row.png))
      problems.push(`${row.png}: design_only is not a manifest etalon`);
    if (referenced.has(row.png))
      problems.push(`${row.png}: design_only but referenced by a state`);
  }
  for (const png of pngs) {
    if (!referenced.has(png) && !designOnly.has(png))
      problems.push(
        `${png}: etalon referenced by no state and missing from design_only`,
      );
  }
  return problems;
}

/** Etalons of one screen pattern of a state: the screen row, else the state row. */
export function etalonsForPattern(
  row: StateReferences,
  pattern: string,
): readonly string[] {
  return (
    row.screens.find((item) => item.screen === pattern)?.references ??
    row.references
  );
}

const tagOf = (id: string): string => id.replace(":", "-");

function viewportClass(viewport: string): "desktop" | "mobile" {
  return viewport.startsWith("desktop") ? "desktop" : "mobile";
}

function etalonsForViewport(
  references: readonly string[],
  viewport: string,
  widthOf: (png: string) => number,
): readonly string[] {
  const wanted = viewportClass(viewport);
  const matching = references.filter((png) => {
    const isDesktop = widthOf(png) >= DESKTOP_MIN_WIDTH;
    return isDesktop === (wanted === "desktop");
  });
  // A reference set without a variant of this size shows what it has.
  return matching.length > 0 ? matching : references;
}

/** The «План и факт» block of one feature: pure, no I/O. */
export function renderReferencesBlock(input: RenderInput): string {
  const widths = new Map<string, number>();
  for (const screen of Object.values(input.manifest.screens)) {
    if (screen.png !== null) widths.set(screen.png, screen.width);
  }
  const widthOf = (png: string): number => widths.get(png) ?? 0;
  const rows = new Map(input.table.states.map((row) => [row.id, row] as const));
  const lines = [BLOCK_HEADING, "", BLOCK_INTRO, "", TABLE_HEADER];
  const withoutPlan: string[] = [];
  let rendered = 0;
  for (const state of input.states) {
    // An alias state repeats the frames of its target; the target carries the plan.
    if (state.status !== "covered" || state.aliasOf !== undefined) continue;
    const row = rows.get(state.id);
    if (!row) throw new Error(`${state.id}: no row in ${TABLE_NAME}`);
    if (row.reason !== null) {
      withoutPlan.push(`- \`${tagOf(state.id)}\` — ${row.reason}`);
      continue;
    }
    const scenario = state.scenario === null ? "" : state.scenario;
    const title = input.descriptors[scenario]?.title ?? "";
    const locale = input.descriptors[scenario]?.locale;
    const label =
      title === ""
        ? `\`${tagOf(state.id)}\``
        : `\`${tagOf(state.id)}\` ${title}`;
    // Frames live in the folder of their scenario, which is not always the
    // folder of the state (the jft-card scenario shoots for the home feature).
    const folder = input.scenarioFeatures[scenario] ?? input.feature;
    const prefix =
      folder === input.feature ? "screenshots" : `../${folder}/screenshots`;
    for (const pattern of state.screens) {
      const references = etalonsForPattern(row, pattern);
      for (const viewport of state.viewports) {
        const matching = input.frames.filter(
          (item) =>
            item.folder === folder &&
            item.scenario === scenario &&
            item.viewport === viewport &&
            matchesScreenPattern(pattern, item.screen),
        );
        const frame =
          matching.find((item) => item.locale === locale) ?? matching[0];
        const fact =
          frame === undefined ? "—" : `![факт](${prefix}/${frame.file})`;
        const plan = etalonsForViewport(references, viewport, widthOf)
          .map((png) => `![план](${ROOT_PREFIX}${ETALON_DIR}/${png})`)
          .join(" ");
        lines.push(
          `| ${label} | ${pattern} | ${viewport} | ${fact} | ${plan} |`,
        );
        rendered += 1;
      }
    }
  }
  if (rendered === 0) lines.push("| — | — | — | — | — |");
  if (withoutPlan.length > 0)
    lines.push("", "Без плана в дизайне:", "", ...withoutPlan);
  return lines.join("\n");
}

/**
 * Puts the block between the markers. A README without markers gets them
 * before its first action section; a lone marker is a loud error.
 */
export function applyReferencesBlock(readme: string, block: string): string {
  const wrapped = `${REFERENCES_START}\n${block}\n\n${REFERENCES_END}`;
  const start = readme.indexOf(REFERENCES_START);
  const end = readme.indexOf(REFERENCES_END);
  if (start >= 0 && end > start)
    return (
      readme.slice(0, start) +
      wrapped +
      readme.slice(end + REFERENCES_END.length)
    );
  if (start >= 0 || end >= 0)
    throw new Error("unbalanced references:generated markers");
  const anchor = readme.indexOf(`\n${INSERT_BEFORE}`);
  if (anchor < 0)
    throw new Error(`no ${INSERT_BEFORE} heading to insert the block before`);
  return `${readme.slice(0, anchor).trimEnd()}\n\n${wrapped}\n${readme.slice(anchor)}`;
}

/**
 * Parts of a frame file name, `<scenario>--<screen>--<viewport>--<locale>`.
 * A local copy of the private parser in `frames.ts` on purpose: that module
 * is a shared input of the scoped frames' source digest, and exporting one
 * symbol from it would declare every scoped frame stale.
 */
function parseFrameName(
  name: string,
): Omit<FrameName, "folder" | "file"> | null {
  const parts = name.replace(/\.png$/, "").split("--");
  if (parts.length < 4) return null;
  return {
    scenario: parts[0] as string,
    screen: parts.slice(1, -2).join("--"),
    viewport: parts[parts.length - 2] as string,
    locale: parts[parts.length - 1] as string,
  };
}

/** Every committed frame of the contour, by feature folder. */
export async function readContourFrames(docDir: string): Promise<FrameName[]> {
  const featuresDir = join(docDir, "features");
  const frames: FrameName[] = [];
  for (const folder of (await readdir(featuresDir)).sort()) {
    const shotsDir = join(featuresDir, folder, "screenshots");
    let files: string[];
    try {
      files = await readdir(shotsDir);
    } catch {
      continue;
    }
    for (const file of files.filter((name) => name.endsWith(".png")).sort()) {
      const parsed = parseFrameName(file);
      if (parsed) frames.push({ ...parsed, folder, file });
    }
  }
  return frames;
}

/**
 * Rewrites (or, with `check`, compares) the «План и факт» block of every
 * feature README from the committed table, inventory, manifest and frames.
 * A structural problem of the table fails before anything is written.
 */
export async function generateDesignReferences(
  repoRoot: string,
  check: boolean,
): Promise<ReferencesResult> {
  const docDir = documentationDir(repoRoot);
  const table = parseDesignReferences(
    await readFile(join(docDir, TABLE_NAME), "utf-8"),
  );
  const manifest = parseEtalonManifest(
    await readFile(join(repoRoot, ETALON_DIR, "manifest.json"), "utf-8"),
  );
  const problems = referenceTableProblems(table, inventoryStates, manifest);
  if (problems.length > 0) throw new Error(problems.join("\n"));
  const features = [
    ...new Set(inventoryStates.map((state) => state.feature)),
  ].sort();
  const frames = await readContourFrames(docDir);
  const written: string[] = [];
  const drift: string[] = [];
  let rows = 0;
  for (const feature of features) {
    const states = inventoryStates.filter((state) => state.feature === feature);
    const block = renderReferencesBlock({
      feature,
      states,
      descriptors,
      scenarioFeatures,
      table,
      manifest,
      frames,
    });
    rows += block.split("\n").filter((line) => line.startsWith("| `")).length;
    const readmePath = join(docDir, "features", feature, "README.md");
    const readme = await readFile(readmePath, "utf-8");
    const next = applyReferencesBlock(readme, block);
    if (next === readme) continue;
    if (check) {
      drift.push(feature);
    } else {
      await writeFile(readmePath, next, "utf-8");
      written.push(feature);
    }
  }
  return { written, drift, rows };
}
