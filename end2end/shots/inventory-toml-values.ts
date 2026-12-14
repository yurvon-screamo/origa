/**
 * Value-level parsing of the inventory TOML subset (uwuwu#1844 review
 * split): strings, arrays, inline tables and scalar helpers shared by
 * the section parser in inventory-toml.ts.
 */

export interface RawTable {
  readonly [key: string]: RawValue;
}
export type RawValue = string | number | boolean | string[] | RawTable;

export class TomlError extends Error {
  constructor(line: number, message: string) {
    super(`inventory.toml:${line}: ${message}`);
    this.name = "TomlError";
  }
}

export function parseString(raw: string, line: number): string {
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

export function splitTopLevel(raw: string, line: number): string[] {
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

function parseArrayValue(inner: string, line: number): string[] {
  if (inner === "") return [];
  return splitTopLevel(inner, line).map((part) => {
    const value = parseValue(part, line);
    if (typeof value !== "string") {
      throw new TomlError(line, "array items must be strings");
    }
    return value;
  });
}

function parseInlineTable(
  inner: string,
  line: number,
): Record<string, RawValue> {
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

export function parseValue(raw: string, line: number): RawValue {
  const text = raw.trim();
  if (text.startsWith('"')) return parseString(text, line);
  if (text.startsWith("[")) {
    if (!text.endsWith("]")) throw new TomlError(line, "unterminated array");
    return parseArrayValue(text.slice(1, -1).trim(), line);
  }
  if (text.startsWith("{")) {
    if (!text.endsWith("}"))
      throw new TomlError(line, "unterminated inline table");
    return parseInlineTable(text.slice(1, -1).trim(), line);
  }
  if (text === "true") return true;
  if (text === "false") return false;
  if (/^-?\d+$/.test(text)) return Number.parseInt(text, 10);
  throw new TomlError(line, `unsupported value: ${text}`);
}

export function asString(
  value: RawValue | undefined,
  line: number,
  key: string,
): string {
  if (typeof value !== "string")
    throw new TomlError(line, `${key} must be a string`);
  return value;
}

export function asNumber(
  value: RawValue | undefined,
  line: number,
  key: string,
): number {
  if (typeof value !== "number")
    throw new TomlError(line, `${key} must be an integer`);
  return value;
}

export function asRecord(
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
