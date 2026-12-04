import { expect, type Page } from "@playwright/test";

interface PlaceholderLook {
  transform: string;
  color: string;
  text: string;
}

/** Reads the painted placeholder, not the CSS source (uwuwu#1800/#1874). */
export async function readPlaceholderLook(
  page: Page,
  testId: string,
): Promise<PlaceholderLook> {
  const look = await page.evaluate((id) => {
    const field = document.querySelector(`[data-testid="${id}"]`) as
      | HTMLInputElement
      | HTMLTextAreaElement
      | null;
    if (!field) return null;
    const style = getComputedStyle(field, "::placeholder");
    return {
      transform: style.textTransform,
      color: style.color,
      text: field.getAttribute("placeholder") ?? "",
    };
  }, testId);
  expect(look, `${testId} field present`).toBeTruthy();
  return look!;
}

export async function placeholderColor(
  page: Page,
  testId: string,
): Promise<string> {
  const look = await readPlaceholderLook(page, testId);
  expect(look.color, `${testId} placeholder has a computed color`).toBeTruthy();
  return look.color;
}

export function colorAlpha(color: string): number {
  // `rgba(r, g, b, a)` — alpha is the last number; `oklch(...)` /
  // `color(srgb ... / a)` — alpha follows the slash; no slash = opaque.
  if (color.startsWith("rgba")) {
    const values = color.match(/[\d.]+/g);
    return values ? Number.parseFloat(values[values.length - 1]) : Number.NaN;
  }
  const afterSlash = color.split("/")[1];
  if (afterSlash) {
    const values = afterSlash.match(/[\d.]+/g);
    return values ? Number.parseFloat(values[0]) : Number.NaN;
  }
  return 1;
}

/** A content hint is sentence case: no CSS uppercasing (uwuwu#1800/#1874). */
export async function expectSentenceCasePlaceholder(
  page: Page,
  testId: string,
): Promise<void> {
  const look = await readPlaceholderLook(page, testId);
  expect(look.transform, `${testId} placeholder is not uppercased`).toBe(
    "none",
  );
  expect(look.text.length, `${testId} hint text present`).toBeGreaterThan(0);
  // Japanese copy has no case pairs, so the copy check applies only where
  // the hint actually carries cased letters.
  if (look.text.toLowerCase() !== look.text.toUpperCase()) {
    expect(look.text, `${testId} hint copy is not shouty caps`).not.toBe(
      look.text.toUpperCase(),
    );
  }
}

/** The hint is painted before focus: a readable placeholder is part of the contract. */
export async function expectPlaceholderPainted(
  page: Page,
  testId: string,
): Promise<void> {
  const alpha = colorAlpha(await placeholderColor(page, testId));
  expect(
    alpha,
    `${testId} placeholder is painted before focus (alpha > 0)`,
  ).toBeGreaterThan(0);
}

/** Read-only probe: the focused field has a fully transparent hint. */
export async function expectPlaceholderTransparent(
  page: Page,
  testId: string,
): Promise<void> {
  const alpha = colorAlpha(await placeholderColor(page, testId));
  expect(
    alpha,
    `${testId} placeholder is fully transparent while focused`,
  ).toBe(0);
}

/** The caret never overlaps a hint: the placeholder fades on focus. */
export async function expectPlaceholderHiddenOnFocus(
  page: Page,
  testId: string,
): Promise<void> {
  await page.getByTestId(testId).click();
  await expect(async () => {
    await expectPlaceholderTransparent(page, testId);
  }).toPass({ timeout: 5_000 });
}
