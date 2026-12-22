import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { describe, it } from "node:test";
import { fileURLToPath } from "node:url";

/**
 * The update drawer sits on a paper veil — the same hue as its own
 * surface (uwuwu#2451, owner decision 14.12.2026: the veil token
 * --backdrop moved from bg-cream to bg-paper). Since uwuwu#2993
 * (owner 22.12.2026) the veil is translucent: paper mixed with
 * transparent, the page reads through. This rewrites the uwuwu#1853
 * guard, which required the surface to differ from the veil: that
 * contract is superseded, not weakened silently. The window is now
 * separated from the veil by its inner border edge — 1px solid
 * border-dark on .update-drawer-content.
 *
 * The guard job runs unit tests without Playwright browsers, so this
 * check resolves the stylesheet's custom properties directly instead of
 * launching a browser. The path override replays the check against a
 * pre-fix fixture. The surface is the last background declaration that
 * applies to the element: `.card` supplies paper, and the drawer rule
 * may override it further down the stylesheet.
 */
const stylesheetPath =
  process.env.ORIGA_CSS_PATH ??
  fileURLToPath(new URL("../origa_ui/input.css", import.meta.url));
const stylesheet = readFileSync(stylesheetPath, "utf8");

interface BackgroundDeclaration {
  value: string;
  order: number;
}

function collectTokens(css: string): Map<string, string> {
  const tokens = new Map<string, string>();
  for (const [, name, value] of css.matchAll(/(--[\w-]+)\s*:\s*([^;]+);/g)) {
    tokens.set(name, value.trim());
  }
  return tokens;
}

function lastRuleBody(selector: string, css: string): string {
  const escaped = selector.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  const rules = [
    ...css.matchAll(new RegExp(`${escaped}\\s*\\{([^}]*)\\}`, "g")),
  ];
  const rule = rules.at(-1);
  assert.ok(rule !== undefined, `missing rule for ${selector}`);
  return rule[1];
}

function declaredBackground(
  selector: string,
  css: string,
): BackgroundDeclaration | null {
  const escaped = selector.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  const rules = [
    ...css.matchAll(new RegExp(`${escaped}\\s*\\{([^}]*)\\}`, "g")),
  ];
  const rule = rules.at(-1);
  if (rule === undefined || rule.index === undefined) return null;
  const backgrounds = [...rule[1].matchAll(/background\s*:\s*([^;]+);/g)];
  const background = backgrounds.at(-1);
  if (background === undefined) return null;
  return { value: background[1].trim(), order: rule.index };
}

function resolveColor(value: string, tokens: Map<string, string>): string {
  const variable = value.match(/^var\((--[\w-]+)\)$/);
  if (variable === null) return value;
  const name = variable[1];
  const resolved = tokens.get(name);
  assert.ok(resolved !== undefined, `undefined CSS variable ${name}`);
  return resolveColor(resolved, tokens);
}

describe("update drawer surface on the translucent paper backdrop (uwuwu#2451, uwuwu#2993)", () => {
  it("keeps veil and surface paper, separated by the inner border edge", () => {
    const tokens = collectTokens(stylesheet);
    const paper = resolveColor("var(--bg-paper)", tokens);

    const backdropRule = declaredBackground(
      ".update-drawer-backdrop",
      stylesheet,
    );
    assert.ok(
      backdropRule !== null,
      "missing background on .update-drawer-backdrop",
    );
    const backdrop = resolveColor(backdropRule.value, tokens).replace(
      /var\(--[\w-]+\)/g,
      (ref) => resolveColor(ref, tokens),
    );
    // uwuwu#2993: same translucent paper as the modal veil — paper hue
    // mixed with transparency, never an opaque color.
    assert.equal(backdropRule.value, "var(--backdrop)");
    const mix = backdrop.match(
      new RegExp(
        `^color-mix\\(\\s*in\\s+srgb\\s*,\\s*${paper}\\s+([\\d.]+)%\\s*,\\s*transparent\\s*\\)$`,
        "i",
      ),
    );
    assert.ok(
      mix !== null,
      `backdrop ${backdrop} must be translucent paper (color-mix of ${paper} with transparent)`,
    );
    const share = Number(mix[1]);
    assert.ok(
      share > 50 && share < 100,
      `backdrop paper share ${share}% must leave the veil translucent (> 50%, < 100%)`,
    );

    const surfaceDeclarations = [
      declaredBackground(".card", stylesheet),
      declaredBackground(".update-drawer-content", stylesheet),
    ].filter(
      (declaration): declaration is BackgroundDeclaration =>
        declaration !== null,
    );
    assert.ok(surfaceDeclarations.length > 0, "no surface background declared");
    const surface = surfaceDeclarations.reduce((first, next) =>
      next.order > first.order ? next : first,
    );
    const content = resolveColor(surface.value, tokens);
    assert.equal(
      content,
      paper,
      `drawer surface ${content} must be the paper token ${paper}`,
    );

    const drawerBody = lastRuleBody(".update-drawer-content", stylesheet);
    const border = drawerBody.match(/border\s*:\s*([^;]+);/);
    assert.ok(border !== null, "update drawer must declare a border");
    const borderParts = border[1].trim().split(/\s+/);
    assert.equal(borderParts[0], "1px", `border width: ${border[1]}`);
    assert.equal(borderParts[1], "solid", `border style: ${border[1]}`);
    assert.equal(
      borderParts[2],
      "var(--border-dark)",
      `border color token: ${border[1]}`,
    );
    const edge = resolveColor(borderParts[2], tokens);
    assert.notEqual(
      edge,
      paper,
      `inner border edge ${edge} must differ from the paper veil ${paper}`,
    );
  });
});
