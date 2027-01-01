// Part of `inventory-toml-values.ts`, extracted without behavior change (uwuwu#3493).
import {
  TomlError,
  splitTopLevel,
  asString,
  asNumber,
} from "./inventory-toml-values-part-a.ts";
import type { RawValue } from "./inventory-toml-values";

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
