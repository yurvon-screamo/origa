/**
 * Runtime font probe (uwuwu#2118): which font actually painted a node's
 * text, as opposed to the declared stack.
 *
 * `getComputedStyle(el).fontFamily` returns the declared stack — identical
 * for every locale and still "green" when every woff2 404s. The platform
 * font list from CDP (`CSS.getPlatformFontsForNode`) instead reports the
 * font the browser really used per text run: family name, whether it is a
 * custom (webfont) face, and how many glyphs it painted. Voting goes by
 * `isCustomFont` + `glyphCount`, never by family name alone: on the owner's
 * machine the system `sans-serif` may itself resolve to Noto Sans, so the
 * name proves nothing without `isCustomFont`.
 *
 * The negative control lives in the BDD suite: with every woff2 aborted at
 * the route level, the same probe must report NO custom record for the
 * expected family. A probe that cannot fail is not evidence.
 */

import type { Locator, Page } from "@playwright/test";
import { waitForFontsReady } from "./wait.ts";

export interface PlatformFontRecord {
  familyName: string;
  isCustomFont: boolean;
  glyphCount: number;
}

interface PlatformFontsResponse {
  fonts?: PlatformFontRecord[];
}

export interface CustomFontOptions {
  /**
   * Families whose platform name is a named instance of the requested
   * family (Cormorant Garamond Light reports "Cormorant Garamond Light
   * Light"), matched by prefix. Exact-match families such as the Noto
   * trio are never passed here — a prefix match would let JP stand in
   * for the Latin face.
   */
  prefixFamilies?: readonly string[];
}

/**
 * Pure voting rule: the record for `familyName` counts as proof only when it
 * is a custom font that actually painted glyphs. Exact family match — the
 * stacks name "Noto Sans", "Noto Sans JP" and "Noto Sans KR" separately and
 * a substring match would let JP stand in for the Latin face.
 */
export function customFontRecord(
  records: PlatformFontRecord[],
  familyName: string,
  options: CustomFontOptions = {},
): PlatformFontRecord | undefined {
  const prefix =
    options.prefixFamilies?.includes(familyName) ?? false;
  return records.find(
    (r) =>
      (r.familyName === familyName ||
        (prefix && r.familyName.startsWith(familyName))) &&
      r.isCustomFont &&
      r.glyphCount > 0,
  );
}

/**
 * Asserts (throws) unless `records` contains a custom-font record for
 * `familyName`. The error prints the whole platform list so a failure shows
 * what the browser really used instead of a bare false.
 */
export function assertCustomFont(
  records: PlatformFontRecord[],
  familyName: string,
  context: string,
  options: CustomFontOptions = {},
): void {
  if (!customFontRecord(records, familyName, options)) {
    const seen = records
      .map(
        (r) =>
          `${r.familyName} (custom=${r.isCustomFont}, glyphs=${r.glyphCount})`,
      )
      .join(", ");
    throw new Error(
      `font probe: no custom "${familyName}" at ${context}; platform fonts: [${seen}]`,
    );
  }
}

const PROBE_ATTEMPTS = 25;
const PROBE_RETRY_MS = 200;

/**
 * Platform fonts for the first node matching `selector`, after the node is
 * visible and `document.fonts.ready` has settled (right after
 * `domcontentloaded` CDP can still return an empty list). Retries briefly,
 * then fails loudly: an empty result after the wait is an error, never a
 * silent pass.
 */
async function queryPlatformFonts(
  page: Page,
  selector: string,
): Promise<PlatformFontRecord[]> {
  const session = await page.context().newCDPSession(page);
  try {
    await session.send("DOM.enable");
    await session.send("CSS.enable");
    for (let attempt = 1; attempt <= PROBE_ATTEMPTS; attempt++) {
      const { root } = await session.send("DOM.getDocument");
      const { nodeId } = await session.send("DOM.querySelector", {
        nodeId: root.nodeId,
        selector,
      });
      if (!nodeId) {
        throw new Error(`font probe: no node matches "${selector}"`);
      }
      const response = (await session.send("CSS.getPlatformFontsForNode", {
        nodeId,
      })) as PlatformFontsResponse;
      const fonts = response.fonts ?? [];
      if (fonts.length > 0) {
        return fonts;
      }
      if (attempt < PROBE_ATTEMPTS) {
        await page.waitForTimeout(PROBE_RETRY_MS);
      }
    }
    throw new Error(
      `font probe: empty platform font list for "${selector}" after fonts.ready`,
    );
  } finally {
    await session.detach().catch(() => undefined);
  }
}

export async function platformFontsForNode(
  page: Page,
  selector: string,
): Promise<PlatformFontRecord[]> {
  const locator = page.locator(selector).first();
  await locator.waitFor({ state: "visible" });
  await waitForFontsReady(page);
  return queryPlatformFonts(page, selector);
}

/**
 * Same probe addressed by a Playwright locator (text engines, chained
 * filters) instead of CSS: the node is tagged with a temporary attribute
 * the CDP query can find, then untagged. The tag is removed even on
 * failure so a later probe never sees a stale mark.
 */
export async function platformFontsForLocator(
  page: Page,
  locator: Locator,
): Promise<PlatformFontRecord[]> {
  const target = locator.first();
  await target.waitFor({ state: "visible" });
  await waitForFontsReady(page);
  const attr = "data-font-probe-target";
  await target.evaluate((el, name) => el.setAttribute(name, "1"), attr);
  try {
    return await queryPlatformFonts(page, `[${attr}="1"]`);
  } finally {
    await target
      .evaluate((el, name) => el.removeAttribute(name), attr)
      .catch(() => undefined);
  }
}

/**
 * Full probe assertion: the node at `selector` was painted by a loaded
 * custom webfont of family `familyName`. Returns the records for callers
 * that also want the negative direction (e.g. "/vi heading has no
 * non-custom record").
 */
export async function expectCustomFont(
  page: Page,
  selector: string,
  familyName: string,
  options: CustomFontOptions = {},
): Promise<PlatformFontRecord[]> {
  const records = await platformFontsForNode(page, selector);
  assertCustomFont(records, familyName, `"${selector}"`, options);
  return records;
}

/** Locator-addressed twin of {@link expectCustomFont}. */
export async function expectCustomFontForLocator(
  page: Page,
  locator: Locator,
  familyName: string,
  options: CustomFontOptions = {},
): Promise<PlatformFontRecord[]> {
  const records = await platformFontsForLocator(page, locator);
  assertCustomFont(records, familyName, "locator target", options);
  return records;
}
