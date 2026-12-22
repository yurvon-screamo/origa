import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { describe, it } from "node:test";
import { fileURLToPath } from "node:url";

/**
 * The modal window must stay paper on the paper veil (uwuwu#2451), and
 * the veil itself is translucent paper: the page behind reads through
 * (uwuwu#2993).
 *
 * Regression pin for the layering bug the fresh S0 baseline proved by
 * number (grammar-delete-modal: 0.6% paper inside surfaces on a fresh
 * bundle): .modal-content declares `transform`, which makes it a
 * stacking context, so the offset ::after shadow painted OVER a
 * background declared on the element itself and filled the whole
 * window bg-aged. The fix moves the paper surface + border onto
 * ::before (z-index -1) and pushes the aged offset shadow to ::after
 * (z-index -2), so the shadow shows only as the offset strip.
 *
 * The guard job runs unit tests without a browser, so this check
 * resolves custom properties and the pseudo-element layering directly
 * from the stylesheet, like update-drawer-contrast.test.ts. The
 * ORIGA_CSS_PATH override replays it against a pre-fix fixture.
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

/** Resolves every var(--x) inside a value, not only whole-value uses. */
function expandVars(value: string, tokens: Map<string, string>): string {
  return value.replace(/var\(--[\w-]+\)/g, (ref) => resolveColor(ref, tokens));
}

/**
 * Alpha of a `color-mix(in srgb, <paper> N%, transparent)` value; null when
 * the value is not that shape (an opaque color returns null too).
 */
function translucentPaperAlpha(
  value: string,
  paper: string,
): number | null {
  const mix = value.match(
    /^color-mix\(\s*in\s+srgb\s*,\s*([^,]+?)\s+(\d+(?:\.\d+)?)%\s*,\s*transparent\s*\)$/i,
  );
  if (mix === null) return null;
  if (mix[1].toLowerCase() !== paper.toLowerCase()) return null;
  return Number(mix[2]) / 100;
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

function declaredValue(body: string, property: string): string | null {
  const values = [
    ...body.matchAll(new RegExp(`${property}\\s*:\\s*([^;]+);`, "g")),
  ];
  const value = values.at(-1);
  return value === undefined ? null : value[1].trim();
}

function resolveColor(value: string, tokens: Map<string, string>): string {
  const variable = value.match(/^var\((--[\w-]+)\)$/);
  if (variable === null) return value;
  const name = variable[1];
  const resolved = tokens.get(name);
  assert.ok(resolved !== undefined, `undefined CSS variable ${name}`);
  return resolveColor(resolved, tokens);
}

describe("modal paper layer on the translucent paper veil (uwuwu#2451, uwuwu#2993)", () => {
  it("paints the modal veil as translucent paper through the --backdrop token", () => {
    // Arrange
    const tokens = collectTokens(stylesheet);
    const paper = resolveColor("var(--bg-paper)", tokens);

    // Act
    const veil = declaredValue(
      lastRuleBody(".modal-backdrop", stylesheet),
      "background",
    );
    const alpha = translucentPaperAlpha(
      veil === null ? "" : expandVars(resolveColor(veil, tokens), tokens),
      paper,
    );

    // Assert
    assert.ok(veil !== null, "missing background on .modal-backdrop");
    assert.equal(
      veil,
      "var(--backdrop)",
      `.modal-backdrop must paint through the --backdrop token, got ${veil}`,
    );
    // uwuwu#2993 (owner, 22.12.2026: "Вариант 1"): the veil keeps the
    // paper hue of uwuwu#2451 but lets the page read through. Fully
    // opaque paper is the regression this pins against.
    assert.ok(
      alpha !== null && alpha > 0.5 && alpha < 1,
      `--backdrop ${veil} must be paper mixed with transparency (0.5 < alpha < 1), got alpha ${alpha}`,
    );
  });

  it("keeps the paper surface on ::before above the aged offset shadow", () => {
    // Arrange
    const tokens = collectTokens(stylesheet);
    const paper = resolveColor("var(--bg-paper)", tokens);
    const aged = resolveColor("var(--bg-aged)", tokens);

    // Act
    const elementBody = lastRuleBody(".modal-content", stylesheet);
    const beforeBody = lastRuleBody(".modal-content::before", stylesheet);
    const afterBody = lastRuleBody(".modal-content::after", stylesheet);

    // Assert: no surface background on the element itself — in the
    // transform stacking context the ::after shadow would cover it.
    assert.equal(
      declaredValue(elementBody, "background"),
      null,
      ".modal-content must not declare its own background (the ::after shadow paints over it)",
    );

    // Assert: ::before must exist and cover the window — without
    // content the pseudo-element is never generated, and without
    // absolute positioning + inset 0 the surface collapses instead of
    // covering the window (the aged ::after would fill it again).
    assert.equal(
      declaredValue(beforeBody, "content"),
      '""',
      ".modal-content::before must declare content so the pseudo-element is generated",
    );
    assert.equal(
      declaredValue(beforeBody, "position"),
      "absolute",
      ".modal-content::before must be absolutely positioned over the window",
    );
    assert.equal(
      declaredValue(beforeBody, "inset"),
      "0",
      ".modal-content::before must cover the whole window (inset: 0)",
    );

    const beforeBackground = declaredValue(beforeBody, "background");
    assert.ok(
      beforeBackground !== null,
      "missing background on .modal-content::before",
    );
    assert.equal(
      resolveColor(beforeBackground, tokens),
      paper,
      `.modal-content::before ${beforeBackground} must be the paper token`,
    );

    const beforeBorder = declaredValue(beforeBody, "border");
    assert.ok(
      beforeBorder !== null,
      "missing border on .modal-content::before",
    );
    const [width, style, edgeToken] = beforeBorder.trim().split(/\s+/);
    assert.equal(width, "1px", `::before border width: ${beforeBorder}`);
    assert.equal(style, "solid", `::before border style: ${beforeBorder}`);
    assert.equal(
      edgeToken,
      "var(--border-dark)",
      `::before border token: ${beforeBorder}`,
    );
    assert.notEqual(
      resolveColor(edgeToken, tokens),
      paper,
      "the modal edge must differ from the paper veil it sits on",
    );

    const afterBackground = declaredValue(afterBody, "background");
    assert.ok(
      afterBackground !== null,
      "missing background on .modal-content::after",
    );
    assert.equal(
      resolveColor(afterBackground, tokens),
      aged,
      `.modal-content::after ${afterBackground} must stay the aged offset shadow`,
    );

    // Assert: layering order — the shadow sits below the surface.
    const beforeZValue = declaredValue(beforeBody, "z-index");
    const afterZValue = declaredValue(afterBody, "z-index");
    assert.ok(beforeZValue !== null, "::before must declare a numeric z-index");
    assert.ok(afterZValue !== null, "::after must declare a numeric z-index");
    const beforeZ = Number(beforeZValue);
    const afterZ = Number(afterZValue);
    assert.ok(
      Number.isInteger(beforeZ),
      `::before z-index ${beforeZValue} must be numeric`,
    );
    assert.ok(
      Number.isInteger(afterZ),
      `::after z-index ${afterZValue} must be numeric`,
    );
    assert.ok(
      afterZ < beforeZ,
      `offset shadow z-index ${afterZ} must paint below the paper surface z-index ${beforeZ}`,
    );
  });
});
