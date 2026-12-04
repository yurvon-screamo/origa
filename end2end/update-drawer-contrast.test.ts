import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { describe, it } from "node:test";
import { fileURLToPath } from "node:url";

/**
 * The update drawer sits on an opaque cream veil. Its own surface must
 * stay a different color, otherwise the dialog reads as a sheet of the
 * backdrop with only its hairline border to reveal it.
 *
 * The guard job runs unit tests without Playwright browsers, so this
 * check resolves the stylesheet's custom properties directly instead of
 * launching a browser. The path override replays the check against a
 * pre-fix fixture. The browser-based computed-style probe that first
 * reproduced the defect is recorded in the task body.
 */
const stylesheetPath =
  process.env.ORIGA_CSS_PATH ??
  fileURLToPath(new URL("../origa_ui/input.css", import.meta.url));
const stylesheet = readFileSync(stylesheetPath, "utf8");

function collectTokens(css: string): Map<string, string> {
  const tokens = new Map<string, string>();
  for (const [, name, value] of css.matchAll(/(--[\w-]+)\s*:\s*([^;]+);/g)) {
    tokens.set(name, value.trim());
  }
  return tokens;
}

function declaredBackground(selector: string, css: string): string {
  const escaped = selector.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  const rules = [
    ...css.matchAll(new RegExp(`${escaped}\\s*\\{([^}]*)\\}`, "g")),
  ];
  const rule = rules.at(-1);
  assert.ok(rule, `missing rule ${selector}`);
  const backgrounds = [...rule[1].matchAll(/background\s*:\s*([^;]+);/g)];
  const background = backgrounds.at(-1);
  assert.ok(background, `missing background in ${selector}`);
  return background[1].trim();
}

function resolveColor(value: string, tokens: Map<string, string>): string {
  const variable = value.match(/^var\((--[\w-]+)\)$/);
  if (variable === null) return value;
  const name = variable[1];
  const resolved = tokens.get(name);
  assert.ok(resolved !== undefined, `undefined CSS variable ${name}`);
  return resolveColor(resolved, tokens);
}

describe("update drawer surface on the opaque backdrop", () => {
  it("keeps the drawer surface distinct from the veil color", () => {
    const tokens = collectTokens(stylesheet);
    const backdrop = resolveColor(
      declaredBackground(".update-drawer-backdrop", stylesheet),
      tokens,
    );
    const content = resolveColor(
      declaredBackground(".update-drawer-content", stylesheet),
      tokens,
    );
    assert.notEqual(
      content,
      backdrop,
      `drawer surface ${content} must differ from backdrop ${backdrop}`,
    );
  });
});
