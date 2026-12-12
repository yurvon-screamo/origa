#!/usr/bin/env node
/**
 * Landing runtime font probe (uwuwu#2118) — MANUAL checkpoint, no CI wiring
 * by design (plan decision: the landing probe channel is a manual run
 * against `make serve-landing`; automatic CI coverage stays the SSR tests).
 *
 * What it proves, per locale page: the node was painted by the loaded
 * custom webfont (CDP `CSS.getPlatformFontsForNode`, voting by
 * `isCustomFont` + `glyphCount` — never by family name alone, and never via
 * `getComputedStyle`, which returns the declared stack even at 404).
 *
 * Map: body node per locale (EN/RU/VI -> Noto Sans, JA -> Noto Sans JP,
 * KO -> Noto Sans KR); EN-home representatives of the rules that override
 * `body` (header link, hero subtitle, FAQ answer, .cmp-grid cell, footer)
 * -> Noto Sans; legal/docs `code` node -> IBM Plex Mono; /vi heading ->
 * Cormorant Garamond with NO non-custom record in the node (a partial
 * Vietnamese fallback would show exactly that). CDP Network log asserts
 * the JP face is fetched on every locale (logo kana) and the KR face only
 * on /ko. Negative control: a second pass with /fonts/landing/** aborted
 * must show no custom Noto Sans.
 *
 * Usage: start the landing (`make serve-landing`), then
 *   cd end2end && npm run font:probe:landing
 * Env: LANDING_BASE_URL (default http://127.0.0.1:3000).
 */
import { chromium } from "playwright-core";

const BASE = process.env.LANDING_BASE_URL || "http://127.0.0.1:3000";

const failures = [];
const check = (label, ok, detail = "") => {
  console.log(
    `${ok ? "PASS" : "FAIL"} ${label}${detail ? ` — ${detail}` : ""}`,
  );
  if (!ok) failures.push(label);
};

async function fontsReady(page) {
  await page.evaluate(() => document.fonts.ready.then(() => undefined));
}

async function platformFonts(page, selector) {
  const session = await page.context().newCDPSession(page);
  try {
    await session.send("DOM.enable");
    await session.send("CSS.enable");
    for (let attempt = 0; attempt < 25; attempt++) {
      const { root } = await session.send("DOM.getDocument");
      const { nodeId } = await session.send("DOM.querySelector", {
        nodeId: root.nodeId,
        selector,
      });
      if (!nodeId) return null;
      const { fonts } = await session.send("CSS.getPlatformFontsForNode", {
        nodeId,
      });
      if (fonts.length > 0) return fonts;
      await page.waitForTimeout(200);
    }
    return [];
  } finally {
    await session.detach().catch(() => {});
  }
}

// Exact family match, except Cormorant: its static Light file reports the
// named-instance platform name "Cormorant Garamond Light Light", so the
// heading check matches by prefix. Noto families stay exact — "Noto Sans
// JP" must never stand in for "Noto Sans".
const custom = (records, family) =>
  records?.find(
    (r) =>
      (r.familyName === family ||
        (family === "Cormorant Garamond" &&
          r.familyName.startsWith("Cormorant Garamond"))) &&
      r.isCustomFont &&
      r.glyphCount > 0,
  );

async function expectFont(page, selector, family, label) {
  const loc = page.locator(selector).first();
  if ((await loc.count()) === 0) {
    check(label, false, `no node matches ${selector}`);
    return;
  }
  await loc.scrollIntoViewIfNeeded();
  await loc.waitFor({ state: "visible" });
  await fontsReady(page);
  const records = await platformFonts(page, selector);
  const hit = custom(records, family);
  check(
    label,
    Boolean(hit),
    hit
      ? `${family} custom, ${hit.glyphCount} glyphs`
      : `records: ${JSON.stringify(records)}`,
  );
  return records;
}

const LOCALES = [
  { prefix: "", code: "en", bodyFamily: "Noto Sans" },
  { prefix: "ru", code: "ru", bodyFamily: "Noto Sans" },
  { prefix: "vi", code: "vi", bodyFamily: "Noto Sans" },
  { prefix: "ja", code: "ja", bodyFamily: "Noto Sans JP" },
  { prefix: "ko", code: "ko", bodyFamily: "Noto Sans KR" },
];

const browser = await chromium.launch();
try {
  // --- positive pass -----------------------------------------------------
  // Fresh context per locale: a shared cache would serve JP/KR from memory
  // and make the Network assertions vacuous.
  for (const loc of LOCALES) {
    const ctx = await browser.newContext({
      viewport: { width: 1280, height: 900 },
    });
    const locPage = await ctx.newPage();
    const fetched = [];
    locPage.on("request", (req) => {
      if (req.url().includes(".woff2"))
        fetched.push(req.url().split("/").pop());
    });
    const url = `${BASE}/${loc.prefix ? `${loc.prefix}/` : ""}`;
    await locPage.goto(url, { waitUntil: "networkidle" });
    await expectFont(
      locPage,
      ".home-hero__subtitle",
      loc.bodyFamily,
      `[${loc.code}] body -> ${loc.bodyFamily}`,
    );
    check(
      `[${loc.code}] network: JP face fetched (logo kana)`,
      fetched.some((k) => k.startsWith("noto-sans-jp")),
      fetched.join(", "),
    );
    check(
      `[${loc.code}] network: KR face ${loc.code === "ko" ? "fetched" : "absent"}`,
      loc.code === "ko"
        ? fetched.some((k) => k.startsWith("noto-sans-kr"))
        : !fetched.some((k) => k.startsWith("noto-sans-kr")),
      fetched.join(", "),
    );
    await ctx.close();
  }

  const page = await browser.newPage({
    viewport: { width: 1280, height: 900 },
  });

  // Representatives of body-overriding rules (EN home).
  await page.goto(`${BASE}/`, { waitUntil: "networkidle" });
  await expectFont(
    page,
    ".landing-header__link",
    "Noto Sans",
    "[en] header link -> Noto Sans",
  );
  await expectFont(
    page,
    ".home-hero__subtitle",
    "Noto Sans",
    "[en] hero subtitle -> Noto Sans",
  );
  await expectFont(
    page,
    ".feat-faq__answer",
    "Noto Sans",
    "[en] FAQ answer -> Noto Sans",
  );
  await expectFont(
    page,
    ".landing-footer__link",
    "Noto Sans",
    "[en] footer link -> Noto Sans",
  );
  await page.goto(`${BASE}/compare`, { waitUntil: "networkidle" });
  await expectFont(
    page,
    ".cmp-grid__cell",
    "Noto Sans",
    "[en] .cmp-grid cell -> Noto Sans",
  );

  // code node -> IBM Plex Mono (first page that has one).
  let codeChecked = false;
  for (const path of ["privacy", "terms", "blog", "docs/data-sources"]) {
    await page.goto(`${BASE}/${path}`, { waitUntil: "networkidle" });
    const sel =
      ".legal-doc__body code, .blog-post__body code, .docs-article__body code";
    if ((await page.locator(sel).count()) > 0) {
      await expectFont(
        page,
        sel,
        "IBM Plex Mono",
        `[en] ${path} code -> IBM Plex Mono`,
      );
      codeChecked = true;
      break;
    }
  }
  check("code node found on a landing page", codeChecked);

  // /vi heading: Cormorant custom AND no non-custom record in the node.
  await page.goto(`${BASE}/vi/`, { waitUntil: "networkidle" });
  const headingRecords = await expectFont(
    page,
    ".home-hero__title",
    "Cormorant Garamond",
    "[vi] heading -> Cormorant Garamond",
  );
  check(
    "[vi] heading has no system-fallback record",
    Boolean(headingRecords) && headingRecords.every((r) => r.isCustomFont),
    JSON.stringify(headingRecords),
  );

  // --- negative control ----------------------------------------------------
  const neg = await browser.newPage({ viewport: { width: 1280, height: 900 } });
  await neg.route("**/fonts/landing/**", (route) => route.abort());
  await neg.goto(`${BASE}/`, { waitUntil: "networkidle" });
  await neg
    .locator(".home-hero__subtitle")
    .first()
    .waitFor({ state: "visible" });
  await fontsReady(neg);
  const negRecords = await platformFonts(neg, ".home-hero__subtitle");
  check(
    "negative control: aborted landing fonts -> no custom Noto Sans",
    !custom(negRecords, "Noto Sans"),
    JSON.stringify(negRecords),
  );
  await neg.close();
} finally {
  await browser.close();
}

if (failures.length > 0) {
  console.error(
    `\n${failures.length} probe failure(s): ${failures.join("; ")}`,
  );
  process.exit(1);
}
console.log("\nlanding font probe: all checks green");
