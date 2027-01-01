// Part of `inventory-toml-values.ts`, extracted without behavior change (uwuwu#3493).
import {
  TomlError,
  splitTopLevel,
  asString,
  asNumber,
} from "./inventory-toml-values-part-a.ts";
import type { RawValue } from "./inventory-toml-values";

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

export function parseArrayValue(inner: string, line: number): string[] {
  if (inner === "") return [];
  return splitTopLevel(inner, line).map((part) => {
    const value = parseValue(part, line);
    if (typeof value !== "string") {
      throw new TomlError(line, "array items must be strings");
    }
    return value;
  });
}

export function parseInlineTable(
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
