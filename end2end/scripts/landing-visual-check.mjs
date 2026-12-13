#!/usr/bin/env node
/**
 * Landing visual check (uwuwu#2118) — MANUAL checkpoint alongside
 * landing-font-probe.mjs. Screenshots home + legal (privacy) + compare
 * pages across all five locales on desktop and mobile viewports and
 * asserts the mechanical parts of the acceptance criteria: no horizontal
 * overflow, and the compare grid actually renders. Truncation/wrapping
 * quality is judged from the PNGs by a human (or the task reviewer).
 *
 *   cd end2end && npm run font:visual:landing
 * Env: LANDING_BASE_URL (default http://127.0.0.1:3000),
 *      LANDING_VISUAL_OUT (default /tmp/opencode/landing-2118).
 * Server: `make serve-landing` must be running.
 */
import { mkdirSync } from "node:fs";

import { chromium } from "playwright-core";

const BASE = process.env.LANDING_BASE_URL || "http://127.0.0.1:3000";
const OUT = process.env.LANDING_VISUAL_OUT || "/tmp/opencode/landing-2118";
mkdirSync(OUT, { recursive: true });

const LOCALES = [
  { prefix: "", code: "en" },
  { prefix: "ru", code: "ru" },
  { prefix: "vi", code: "vi" },
  { prefix: "ja", code: "ja" },
  { prefix: "ko", code: "ko" },
];
const VIEWPORTS = [
  { name: "desktop", width: 1280, height: 800 },
  { name: "mobile", width: 390, height: 844 },
];

const failures = [];
const browser = await chromium.launch();
try {
  for (const vp of VIEWPORTS) {
    const ctx = await browser.newContext({
      viewport: { width: vp.width, height: vp.height },
    });
    const page = await ctx.newPage();
    for (const loc of LOCALES) {
      for (const kind of ["home", "legal", "compare"]) {
        const path =
          kind === "home" ? "" : kind === "legal" ? "privacy" : "compare";
        const url = `${BASE}/${loc.prefix ? `${loc.prefix}/` : ""}${path}`;
        await page.goto(url, { waitUntil: "networkidle" });
        await page.evaluate(() => document.fonts.ready.then(() => undefined));
        if (kind === "compare") {
          // The comparison table is the widest fixed layout on the page:
          // its grid must render (not collapse/clip away) at both widths.
          // First cell sits in the header row, which mobile CSS hides
          // (display:none) — probe a feature cell, visible at both widths.
          const cell = page.locator(".cmp-grid__cell--feature").first();
          if ((await cell.count()) > 0) await cell.scrollIntoViewIfNeeded();
          const gridOk =
            (await page.locator(".cmp-grid").count()) > 0 &&
            (await cell.isVisible());
          console.log(
            `${gridOk ? "PASS" : "FAIL"} [${loc.code}] compare ${vp.name}: .cmp-grid rendered`,
          );
          if (!gridOk) failures.push(`${loc.code}/compare/${vp.name} grid`);
        }
        const overflow = await page.evaluate(() => {
          const el = document.documentElement;
          return { scroll: el.scrollWidth, client: el.clientWidth };
        });
        const file = `${OUT}/${loc.code}-${kind}-${vp.name}.png`;
        await page.screenshot({ path: file, fullPage: true });
        const ok = overflow.scroll <= overflow.client + 1;
        console.log(
          `${ok ? "PASS" : "FAIL"} [${loc.code}] ${kind} ${vp.name}: ` +
            `scrollWidth=${overflow.scroll} clientWidth=${overflow.client} -> ${file}`,
        );
        if (!ok) failures.push(`${loc.code}/${kind}/${vp.name} overflow`);
      }
    }
    await ctx.close();
  }
} finally {
  await browser.close();
}

if (failures.length > 0) {
  console.error(
    `\n${failures.length} visual failure(s): ${failures.join("; ")}`,
  );
  process.exit(1);
}
console.log("landing visual check: no horizontal overflow anywhere");
