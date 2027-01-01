import {
  TomlError,
  splitTopLevel,
  asString,
  asNumber,
} from "./inventory-toml-values-part-a.ts";
import {
  parseString,
  parseArrayValue,
  parseInlineTable,
  parseValue,
} from "./inventory-toml-values-part-b.ts";
import { asRecord } from "./inventory-toml-values-part-c.ts";
export { asRecord };

export { parseString, parseValue };

export { TomlError, splitTopLevel, asString, asNumber };

/**
 * Value-level parsing of the inventory TOML subset (uwuwu#1844 review
 * split): strings, arrays, inline tables and scalar helpers shared by
 * the section parser in inventory-toml.ts.
 */

export interface RawTable {
  readonly [key: string]: RawValue;
}
export type RawValue = string | number | boolean | string[] | RawTable;
