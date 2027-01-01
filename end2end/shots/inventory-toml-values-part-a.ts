// Part of `inventory-toml-values.ts`, extracted without behavior change (uwuwu#3493).
import type { RawValue } from "./inventory-toml-values";

export class TomlError extends Error {
  constructor(line: number, message: string) {
    super(`inventory.toml:${line}: ${message}`);
    this.name = "TomlError";
  }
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
