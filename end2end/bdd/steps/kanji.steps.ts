import { expect, type Page } from "@playwright/test";
import { Given, When, Then } from "../fixtures";
import { KanjiPage, ProfilePage } from "../../pages";
import { enrichedContentGate } from "../../helpers/corpus_pin";
import { contrastRatio } from "../../helpers/contrast";
import {
  CARD_CACHE_STATE_KEY,
  CDN_CACHE_NAME,
  PRECACHE_MARKER,
} from "../../helpers/cache_contract";
import {
  customFontRecord,
  platformFontsForNode,
  expectCustomFont,
} from "../../helpers/font_probe";
import { waitPracticeSettled } from "../../helpers/practice_settle";

/**
 * Ceilings from two measurements of this step. In CI (run 48125910709)
 * the positive control took 5.9 s and the marker arrived 12.9 s later;
 * master's older quiet-window step took 11.4 s in run 48089934202. The
 * local debug-WASM run of the same scenario needed 31 s for the marker.
 * 30 s / 60 s give 4.3–5.1× / 4.7× headroom in CI and 1.9× locally —
 * a hung pre-cache fails in about a minute instead of the old 90 s.
 */
const KANJI_ART_REQUEST_TIMEOUT_MS = 30_000;
const KANJI_PRECACHE_TIMEOUT_MS = 60_000;

// The phone detail layout mounts a second DOM branch for the writing
// practice with its own test_id prefix (`kanji-detail-writing-mobile`),
// so every practice element is addressable by data-testid.
const MOBILE_WRITING_CANVAS =
  '[data-testid="kanji-detail-writing-mobile-canvas"]';
const MOBILE_WRITING_CLEAR =
  '[data-testid="kanji-detail-writing-mobile-clear-btn"]';
const MOBILE_WRITING_HINT =
  '[data-testid="kanji-detail-writing-mobile-hint-btn"]';

async function precacheMarkerPresent(page: Page): Promise<boolean> {
  return page.evaluate(
    async ({ cacheName, marker }) => {
      const cache = await caches.open(cacheName);
      const keys = await cache.keys();
      return keys.some((request) => request.url.endsWith(marker));
    },
    { cacheName: CDN_CACHE_NAME, marker: PRECACHE_MARKER },
  );
}

/**
 * Network log across the app-reload When-step of the art-manifest
 * scenario (#540): the Then-step asserts kanji WITHOUT CDN art are never
 * requested once the manifest is in the e2e mirror.
 */
let reloadRequestLog: string[] = [];

/**
 * Deploy-window pin for rare readings. While pinned, a kanji.json without
 * `reading_frequencies` fails the step: a green BDD run must mean the
 * assertion was executed. Flip to `false` only in an explicit fixtures PR
 * that documents the pre-deploy window, then flip it back after the
 * enriched corpus is deployed.
 */
const READING_FREQUENCIES_PINNED = true;

/** N5-set kanji that have no kanji_frames/kanji_animations art on the
 * CDN (verified against the deployed kanji_art_manifest.json). */
const ARTLESS_N5_KANJI_URL_ENCODED = [
  "%E5%85%B6", // 其
  "%E6%AD%A4", // 此
  "%E7%A2%97", // 碗
  "%E8%B3%91", // 賑
  "%E8%BF%9A", // 迚
  "%E9%86%A4", // 醤
  "%E9%9E%84", // 鞄
  "%E9%A3%B4", // 飴
  "%E9%B9%B8", // 鹸
];

When(
  "пользователь перезагружает приложение с залипшим Running и записью сетевых запросов",
  async ({ page }) => {
    reloadRequestLog = [];
    // The reload left a `Running` state from the unfinished onboarding
    // pass: the store used to keep it and the startup skipped pre-cache.
    // Seed that stale state deliberately so the scenario fails until the
    // store treats `Running` from a previous page context as idle.
    // The marker is cleared: a marker left by the earlier run would close
    // the window before this reload's requests start.
    await page.evaluate(
      async ({ cacheName, marker, stateKey }) => {
        // gloo-storage keeps the value as JSON; a raw value would only
        // load through the app's error fallback.
        localStorage.setItem(stateKey, JSON.stringify("Running"));
        const cache = await caches.open(cacheName);
        for (const request of await cache.keys()) {
          if (request.url.endsWith(marker)) await cache.delete(request);
        }
      },
      {
        cacheName: CDN_CACHE_NAME,
        marker: PRECACHE_MARKER,
        stateKey: CARD_CACHE_STATE_KEY,
      },
    );
    page.on("request", (request) => reloadRequestLog.push(request.url()));
    await page.reload({ waitUntil: "domcontentloaded" });
    // The startup pipeline (incl. the card pre-cache trigger in Phase E)
    // runs while/after the overlay; wait it out before asserting.
    await page
      .locator(".loading-overlay")
      .waitFor({ state: "hidden", timeout: 120_000 });
  },
);

When("дождавшись запросов кандзи-арта", async ({ page }) => {
  // Positive control: the pre-cache must reach the kanji art stage —
  // at least one covered kanji produces a request. Without this the
  // negative assertion below could pass vacuously.
  const artRequestCount = () =>
    reloadRequestLog.filter(
      (url) =>
        url.includes("kanji_frames/") || url.includes("kanji_animations/"),
    ).length;

  // Сначала сам факт запроса арта: без него счётчик просто «стабилен»
  // (ноль запросов не меняется), и контроль прошёл бы вхолостую.
  await expect
    .poll(artRequestCount, {
      timeout: KANJI_ART_REQUEST_TIMEOUT_MS,
      message:
        "Positive control failed: no kanji art requests observed — the pre-cache never reached the art stage",
    })
    .toBeGreaterThan(0);

  // Терминальный признак: маркер пишется после того, как все запросы
  // прекэша завершились. Тишина счётчика здесь была бы прокси конца —
  // остановленный на середине поток ушёл бы по ней в зелёный.
  try {
    await expect
      .poll(() => precacheMarkerPresent(page), {
        timeout: KANJI_PRECACHE_TIMEOUT_MS,
        intervals: [250],
        message: `${PRECACHE_MARKER} in the ${CDN_CACHE_NAME} cache was not written`,
      })
      .toBe(true);
  } catch (error) {
    throw new Error(
      `kanji art pre-cache marker ${PRECACHE_MARKER} in cache ` +
        `${CDN_CACHE_NAME} did not appear within ` +
        `${KANJI_PRECACHE_TIMEOUT_MS} ms — last art request count ${artRequestCount()}`,
      { cause: error },
    );
  }
});

Then("кандзи без арта на CDN не запрашиваются", async () => {
  const offenders = reloadRequestLog.filter((url) =>
    ARTLESS_N5_KANJI_URL_ENCODED.some(
      (encoded) =>
        url.includes(`kanji_frames/${encoded}`) ||
        url.includes(`kanji_animations/${encoded}`),
    ),
  );
  expect(
    offenders,
    `kanji without CDN art must not be requested (#540 manifest filter), got: ${offenders.join(", ")}`,
  ).toEqual([]);
});

Given("у пользователя есть добавленное кандзи", async ({ page }) => {
  const kanjiPage = new KanjiPage(page);
  await kanjiPage.goto();
  await expect(kanjiPage.kanjiPage).toBeVisible({ timeout: 15_000 });
  await kanjiPage.addBtn.click();
  await expect(kanjiPage.drawer).toBeVisible({ timeout: 10_000 });
  // Pick exactly one kanji (the first in the current level) so scenarios
  // like "Удаление кандзи" can reach the empty-state after a single delete.
  // Tests that need many kanji use the separate "много кандзи" Given.
  const firstItem = kanjiPage.drawer.getByTestId("kanji-drawer-item").first();
  await expect(firstItem).toBeVisible({ timeout: 10_000 });
  await firstItem.click();
  await kanjiPage.drawerAddBtn.click();
  await expect(kanjiPage.drawer).not.toBeVisible({ timeout: 30_000 });
  await expect(kanjiPage.kanjiGrid).toBeVisible({ timeout: 30_000 });
});

When("пользователь открывает страницу кандзи", async ({ page }) => {
  const kanjiPage = new KanjiPage(page);
  await kanjiPage.goto();
  await expect(kanjiPage.kanjiPage).toBeVisible({ timeout: 15_000 });
});

When("открывает добавление кандзи", async ({ page }) => {
  const kanjiPage = new KanjiPage(page);
  await kanjiPage.addBtn.click();
  await expect(kanjiPage.drawer).toBeVisible({ timeout: 10_000 });
});

When("подтверждает добавление кандзи", async ({ page }) => {
  const kanjiPage = new KanjiPage(page);
  // The "add" button stays disabled until at least one kanji is selected.
  // If the upstream scenario skipped an explicit selection step (e.g. the
  // "Добавление кандзи N5" path), fall back to "select all".
  if (await kanjiPage.drawerAddBtn.isEnabled().catch(() => false)) {
    // already enabled — something is selected
  } else {
    await kanjiPage.drawerSelectAllBtn.click();
    await expect(kanjiPage.drawerAddBtn).toBeEnabled({ timeout: 10_000 });
  }
  await kanjiPage.drawerAddBtn.click();
  await expect(kanjiPage.drawer).not.toBeVisible({ timeout: 30_000 });
});

Then("кандзи отображается в сетке", async ({ page }) => {
  const kanjiPage = new KanjiPage(page);
  await expect(kanjiPage.kanjiGrid).toBeVisible({ timeout: 30_000 });
  await expect(kanjiPage.emptyState).not.toBeVisible();
});

Then("отображается более одного кандзи", async ({ page }) => {
  const kanjiPage = new KanjiPage(page);
  const count = await kanjiPage.getCardCount();
  expect(count).toBeGreaterThan(1);
});

Then("на странице кандзи отображается пустое состояние", async ({ page }) => {
  const kanjiPage = new KanjiPage(page);
  await expect(kanjiPage.emptyState).toBeVisible();
});

When("пользователь удаляет первое кандзи", async ({ page }) => {
  const kanjiPage = new KanjiPage(page);
  await kanjiPage.deleteCardByIndex(0);
});

When("пользователь отменяет удаление первого кандзи", async ({ page }) => {
  const kanjiPage = new KanjiPage(page);
  await kanjiPage.cancelDeleteCardByIndex(0);
});

When("нажимает кнопку возврата на кандзи", async ({ page }) => {
  await page.goto("/home");
  await page.waitForURL(/\/home$/, { timeout: 10_000 });
});

When("пользователь отмечает первое кандзи как известное", async ({ page }) => {
  const kanjiPage = new KanjiPage(page);
  await kanjiPage.markCardAsKnownByIndex(0);
});

When("пользователь открывает детали первого кандзи", async ({ page }) => {
  await page.getByTestId("kanji-card-item").first().click();
  await page.waitForURL(/\/kanji\//, { timeout: 10_000 });
  await expect(page.getByTestId("kanji-detail")).toBeVisible({
    timeout: 15_000,
  });
});

Then("отображается страница деталей кандзи", async ({ page }) => {
  await expect(page.getByTestId("kanji-detail")).toBeVisible({
    timeout: 15_000,
  });
});

Then("отображается содержимое деталей кандзи", async ({ page }) => {
  await expect(page.getByTestId("kanji-detail")).toBeVisible({
    timeout: 10_000,
  });
});

Then("отображается поле написания кандзи", async ({ page }) => {
  const kanjiPage = new KanjiPage(page);
  // The BDD project is desktop Chrome: the writing column is inline.
  // The phone's «НАПИСАНИЕ» tab is exercised by the kanji-writing-practice
  // shot, not by this step.
  await expect(kanjiPage.drawingCanvas).toBeVisible({ timeout: 120_000 });
});

When("пользователь открывает вкладку написания кандзи", async ({ page }) => {
  await page.getByTestId("kanji-detail-tabs-writing").click();
  await expect(page.locator(MOBILE_WRITING_CANVAS)).toBeVisible({
    timeout: 60_000,
  });
});

Then("холст письма целиком выше нижней панели навигации", async ({ page }) => {
  const canvas = page.locator(MOBILE_WRITING_CANVAS);
  await expect(canvas).toBeVisible({ timeout: 15_000 });
  // uwuwu#2253: the controls row (Clear/Hint) sits BELOW the canvas on
  // the detail page, so the canvas alone is no longer the lowest
  // element of the practice block — the acceptance protocol measures
  // the lowest of (canvas, controls row) against the tab bar. The
  // branch must be TERMINAL before measuring: while the art loads,
  // load_error is still false and the controls row already renders
  // (Hint disabled), so "first visible of clear/hint/error" settles
  // on the loading layout and races the art resolution. Terminal
  // signs: the error block visible, or Hint enabled (strokes parsed).
  // The error branch here is a FAIL, not a measured fallback: this
  // scenario's kanji art is pinned into the e2e corpus manifest
  // (kanji_animations/南.svg in end2end/cdn-manifest.txt), so reaching
  // the error branch in CI means the fixture mirror lost the art —
  // a broken contour that must go red, not a layout to accept.
  const settled = await waitPracticeSettled(
    page,
    "kanji-detail-writing-mobile-progress",
    "kanji-detail-writing-mobile-hint-btn",
  );
  expect(
    settled,
    "the writing practice must settle (art resolved or error shown) within 60s",
  ).not.toBeNull();
  expect(
    settled,
    "kanji art unavailable in the e2e corpus mirror is a broken fixture contour: " +
      "the scenario kanji's SVG must be listed in end2end/cdn-manifest.txt " +
      "(kanji_animations/南.svg) so the CI mirror serves it; measuring the " +
      "error branch instead would silently unpin the controls row",
  ).toBe("ready");
  await expect(page.locator(MOBILE_WRITING_CLEAR)).toBeVisible({
    timeout: 15_000,
  });
  await expect(page.locator(MOBILE_WRITING_HINT)).toBeVisible({
    timeout: 15_000,
  });
  const measuredSelectors = [
    MOBILE_WRITING_CANVAS,
    MOBILE_WRITING_CLEAR,
    MOBILE_WRITING_HINT,
  ];
  const probe = await page.evaluate((selectors) => {
    const scrollable =
      document.documentElement.scrollHeight >
      document.documentElement.clientHeight;
    if (scrollable) {
      window.scrollTo(0, document.documentElement.scrollHeight);
    }
    const bar = document.querySelector('[data-testid="bottom-tab"]');
    if (!bar) return null;
    const rects = selectors.map((selector) => {
      const el = document.querySelector(selector);
      if (!el) return null;
      const r = el.getBoundingClientRect();
      return { selector, top: r.top, bottom: r.bottom };
    });
    if (rects.some((r) => r === null)) return null;
    const br = bar.getBoundingClientRect();
    return {
      scrollable,
      rects: rects.map((r) => r!),
      barTop: br.top,
      viewportHeight: window.innerHeight,
    };
  }, measuredSelectors);
  expect(
    probe,
    "canvas, controls and bottom tab bar must be rendered",
  ).not.toBeNull();
  const m = probe!;
  const canvasRect = m.rects[0];
  expect(
    canvasRect.top,
    "canvas top must be inside the viewport",
  ).toBeGreaterThanOrEqual(0);
  for (const rect of m.rects) {
    expect(
      m.barTop - rect.bottom,
      `${rect.selector} must end at least 16px above the bottom tab bar at max scroll (bottom=${rect.bottom.toFixed(1)}, barTop=${m.barTop.toFixed(1)}, scrollable=${m.scrollable})`,
    ).toBeGreaterThanOrEqual(16);
  }
});

Then("поле рисования имеет видимую границу", async ({ page }) => {
  const kanjiPage = new KanjiPage(page);
  await expect(kanjiPage.drawingCanvas).toBeVisible({ timeout: 10_000 });
  const style = await kanjiPage.drawingCanvas.evaluate((element) => {
    const computed = getComputedStyle(element);
    return {
      width: computed.borderTopWidth,
      border: computed.borderTopColor,
      paper: computed.backgroundColor,
    };
  });
  expect(
    Number.parseFloat(style.width),
    "the drawing field must show a boundary, not blend into the card",
  ).toBeGreaterThan(0);
  expect(
    contrastRatio(style.border, style.paper),
    "the boundary must stay readable against the canvas paper",
  ).toBeGreaterThanOrEqual(3);
});

Then("чтения кандзи отображаются отдельными тегами", async ({ page }) => {
  // Hero card renders readings via <ReadingGroup>, one .reading-tag span per
  // reading. At least one of the ON/KUN groups must surface a tag.
  const onGroup = page.getByTestId("kanji-detail-on-readings");
  const kunGroup = page.getByTestId("kanji-detail-kun-readings");
  // Each tag carries a data-rare attribute (stringified "true"/"false"
  // by ReadingGroup), so we can count via that stable attribute instead
  // of the CSS class — class selectors are brittle in CI minified builds.
  const onTags = onGroup.locator("[data-rare]");
  const kunTags = kunGroup.locator("[data-rare]");
  // Tags mount after the kanji dictionary loads — wait web-first instead
  // of an instant count() that races the dictionary load.
  await expect(onTags.or(kunTags).first()).toBeVisible({ timeout: 15_000 });
  const onCount = await onTags.count();
  const kunCount = await kunTags.count();
  expect(onCount + kunCount).toBeGreaterThan(0);
});

Then("в карточке кандзи отображаются compact-чтения", async ({ page }) => {
  await expect(
    page.getByTestId("kanji-card-compact-readings").first(),
  ).toBeVisible({
    timeout: 10_000,
  });
});

Given('у пользователя есть кандзи "厳"', async ({ page }) => {
  const kanjiPage = new KanjiPage(page);
  await kanjiPage.goto();
  await expect(kanjiPage.kanjiPage).toBeVisible({ timeout: 15_000 });
  await kanjiPage.addBtn.click();
  await expect(kanjiPage.drawer).toBeVisible({ timeout: 10_000 });
  // 厳 is an N1 kanji — switch level, search, select, add.
  await kanjiPage.selectLevel("N1");
  await kanjiPage.searchKanji("厳");
  await kanjiPage.selectKanji("厳");
  await kanjiPage.addSelectedKanji();
  await expect(kanjiPage.kanjiGrid).toBeVisible({ timeout: 30_000 });
});

When("пользователь открывает детали этого кандзи", async ({ page }) => {
  await page.getByTestId("kanji-card-item").first().click();
  await page.waitForURL(/\/kanji\//, { timeout: 10_000 });
  await expect(page.getByTestId("kanji-detail")).toBeVisible({
    timeout: 15_000,
  });
});

Then("редкие чтения кандзи отображаются приглушёнными", async ({ page }) => {
  // ReadingGroup renders rare readings with data-rare="true" (stringified
  // for tachys determinism). Scoped to the kanji-detail hero to avoid
  // matching lesson cards.
  //
  // Reading tags mount only after the kanji dictionary loads, so the
  // step first waits for ANY tag (web-first): an instant count() raced
  // the dictionary load and misreported "ReadingGroup is broken" on
  // slow cold loads.
  //
  // When kanji.json lacks reading_frequencies (pre-deploy), NO reading is
  // rare → data-rare="true" never appears. That is not a passing assertion:
  // fail with the remedy, or return only when the pin explicitly marks the
  // deploy window as an accepted state.
  const detail = page.getByTestId("kanji-detail");
  const rareTags = detail.locator('[data-rare="true"]');
  const normalTags = detail.locator('[data-rare="false"]');
  await expect(rareTags.or(normalTags).first()).toBeVisible({
    timeout: 15_000,
  });
  const rareCount = await rareTags.count();
  if (rareCount === 0 && (await normalTags.count()) === 0) {
    throw new Error("No reading tags rendered at all — ReadingGroup is broken");
  }
  const gate = enrichedContentGate(READING_FREQUENCIES_PINNED, rareCount > 0);
  if (gate === "pinned-skip") {
    console.warn(
      "READING_FREQUENCIES_PINNED is false: rare-readings assertion skipped " +
        "by an explicit fixtures PR for the pre-deploy window",
    );
    return;
  }
  if (gate === "fail") {
    throw new Error(
      "Rare readings assertion not executed: kanji.json on CDN lacks " +
        "reading_frequencies while the pin expects it. Deploy via " +
        "scripts/enrich_kanji_reading_frequencies.py --apply && python " +
        "scripts/deploy_cdn.py, or flip READING_FREQUENCIES_PINNED in an " +
        "explicit fixtures PR for the pre-deploy window.",
    );
  }
  expect(rareCount).toBeGreaterThanOrEqual(1);
});

Then("частые чтения кандзи отображаются обычным стилем", async ({ page }) => {
  // Normal tags render regardless of the reading-frequency pin: this step
  // always requires them and never takes the pinned-skip branch.
  const detail = page.getByTestId("kanji-detail");
  const normalTags = detail.locator('[data-rare="false"]');
  await expect(normalTags.first()).toBeVisible({ timeout: 10_000 });
});

When("нажимает кнопку выбора всех кандзи", async ({ page }) => {
  const kanjiPage = new KanjiPage(page);
  await kanjiPage.drawerSelectAllBtn.click();
});

Given("у пользователя есть много кандзи", async ({ page }) => {
  const kanjiPage = new KanjiPage(page);
  await kanjiPage.goto();
  await expect(kanjiPage.kanjiPage).toBeVisible({ timeout: 15_000 });
  await kanjiPage.addBtn.click();
  await expect(kanjiPage.drawer).toBeVisible({ timeout: 10_000 });
  await kanjiPage.drawerSelectAllBtn.click();
  await kanjiPage.drawerAddBtn.click();
  await expect(kanjiPage.drawer).not.toBeVisible({ timeout: 60_000 });
});

When("выбирает уровни кандзи N5 и N4", async ({ page }) => {
  const kanjiPage = new KanjiPage(page);
  const n5Btn = page.getByTestId("kanji-level-n5");
  if (await n5Btn.isVisible().catch(() => false)) {
    await n5Btn.click();
    await kanjiPage.drawerSelectAllBtn.click();
  }
  const n4Btn = page.getByTestId("kanji-level-n4");
  if (await n4Btn.isVisible().catch(() => false)) {
    await n4Btn.click();
    await kanjiPage.drawerSelectAllBtn.click();
  }
});

// Runtime font proof (uwuwu#2118): replaced the getComputedStyle surrogate
// (declared stack — green even when every woff2 404s) with the CDP platform
// font probe. The probe target is the leaf span holding the kanji glyph:
// CDP returns an empty list for a bare container with no direct text runs.
// The negative control below aborts every woff2 and must then see NO custom
// JP record — a probe that cannot fail is not evidence.
const KANJI_CHAR_PROBE =
  '[data-testid="kanji-card-item"] .kanji-card-kanji-char';
// Native gloss leaf: renders in the profile language (RU gloss by default,
// VI diacritics / KO hangul after a language switch) — the body-text probe
// target for the locale map (plan uwuwu#2118: RU/VI → Noto Sans, KO → KR).
const KANJI_GLOSS_PROBE =
  '[data-testid="kanji-card-item"] .kanji-card-answer';

Then("CJK шрифты загружены", async ({ page }) => {
  await expect(page.getByTestId("kanji-page")).toBeVisible();
  await expectCustomFont(page, KANJI_CHAR_PROBE, "Noto Sans JP");
  // RU body positive: the gloss must be painted by the loaded Noto Sans
  // webfont, not merely declare it in the stack (mismatched FaceSpec
  // logicals degrade to a silent system sans — the ADR-030 class).
  await expectCustomFont(page, KANJI_GLOSS_PROBE, "Noto Sans");
});

Given(
  "пользователь выбрал вьетнамский язык интерфейса",
  async ({ page }) => {
    const profilePage = new ProfilePage(page);
    await profilePage.goto();
    await profilePage.selectLanguage("vietnamese");
    await profilePage.waitForAutoSave();
    await new KanjiPage(page).goto();
  },
);

Given("пользователь выбрал корейский язык интерфейса", async ({ page }) => {
  const profilePage = new ProfilePage(page);
  await profilePage.goto();
  await profilePage.selectLanguage("korean");
  await profilePage.waitForAutoSave();
  await new KanjiPage(page).goto();
});

Then("тело кандзи отрисовано Noto Sans", async ({ page }) => {
  await expect(page.getByTestId("kanji-page")).toBeVisible();
  await expectCustomFont(page, KANJI_GLOSS_PROBE, "Noto Sans");
});

Then("тело кандзи отрисовано Noto Sans KR", async ({ page }) => {
  await expect(page.getByTestId("kanji-page")).toBeVisible();
  await expectCustomFont(page, KANJI_GLOSS_PROBE, "Noto Sans KR");
});

Given("шрифтовые файлы заблокированы на маршруте", async ({ page }) => {
  await page.route("**/*.woff2", (route) => route.abort());
});

Then("виден только системный fallback-шрифт", async ({ page }) => {
  await expect(page.getByTestId("kanji-page")).toBeVisible();
  const records = await platformFontsForNode(page, KANJI_CHAR_PROBE);
  expect(
    customFontRecord(records, "Noto Sans JP"),
    `expected no custom Noto Sans JP under aborted fonts, got: ${JSON.stringify(records)}`,
  ).toBeUndefined();
  expect(
    customFontRecord(records, "Noto Sans"),
    `expected no custom Noto Sans under aborted fonts, got: ${JSON.stringify(records)}`,
  ).toBeUndefined();
});

Given("у пользователя есть кандзи нескольких уровней", async ({ page }) => {
  const kanjiPage = new KanjiPage(page);
  await kanjiPage.goto();
  await expect(kanjiPage.kanjiPage).toBeVisible({ timeout: 15_000 });
  await kanjiPage.addBtn.click();
  await expect(kanjiPage.drawer).toBeVisible({ timeout: 10_000 });
  // Pick a couple of N5 kanji, switch to N4, pick a couple there. This
  // guarantees both grid-N5 and grid-N4 sections will render.
  await kanjiPage.selectLevel("N5");
  const n5First = kanjiPage.drawer.getByTestId("kanji-drawer-item").first();
  await n5First.click();
  await kanjiPage.selectLevel("N4");
  const n4First = kanjiPage.drawer.getByTestId("kanji-drawer-item").first();
  await n4First.click();
  await kanjiPage.addSelectedKanji();
  await expect(kanjiPage.kanjiGrid).toBeVisible({ timeout: 30_000 });
});

When(
  "выбирает фильтр уровня кандзи {string}",
  async ({ page }, level: string) => {
    const testid = `kanji-filter-jlpt-${level.toLowerCase()}`;
    await page.getByTestId(testid).click();
  },
);

Then(
  "отображается только группа кандзи уровня {string}",
  async ({ page }, level: string) => {
    await expect(page.getByTestId(`kanji-grid-${level}`)).toBeVisible({
      timeout: 10_000,
    });
    for (const other of ["N5", "N4", "N3", "N2", "N1", "other"]) {
      if (other !== level) {
        await expect(page.getByTestId(`kanji-grid-${other}`)).not.toBeVisible();
      }
    }
  },
);

When("пользователь ищет кандзи {string}", async ({ page }, query: string) => {
  const kanjiPage = new KanjiPage(page);
  await kanjiPage.searchKanji(query);
});

Then(
  "кандзи {string} отображается в сетке",
  async ({ page }, kanji: string) => {
    const kanjiPage = new KanjiPage(page);
    const card = kanjiPage.kanjiGrid
      .getByTestId("kanji-card-item")
      .filter({ hasText: kanji });
    await expect(card.first()).toBeVisible({ timeout: 10_000 });
  },
);

When(
  "выбирает уровень кандзи {string} в drawer",
  async ({ page }, level: string) => {
    const kanjiPage = new KanjiPage(page);
    await kanjiPage.selectLevel(level as "N5" | "N4" | "N3" | "N2" | "N1");
  },
);

When(
  "ищет в drawer добавления кандзи {string}",
  async ({ page }, query: string) => {
    const kanjiPage = new KanjiPage(page);
    await kanjiPage.searchDrawerKanji(query);
  },
);

When("выбирает кандзи {string} в drawer", async ({ page }, kanji: string) => {
  const kanjiPage = new KanjiPage(page);
  const item = kanjiPage.drawer
    .getByTestId("kanji-drawer-item")
    .filter({ hasText: kanji })
    .first();
  await expect(item).toBeVisible({ timeout: 10_000 });
  await item.click();
});

Then(
  "в drawer добавления кандзи отображается {string}",
  async ({ page }, kanji: string) => {
    const kanjiPage = new KanjiPage(page);
    const item = kanjiPage.drawer
      .getByTestId("kanji-drawer-item")
      .filter({ hasText: kanji });
    await expect(item.first()).toBeVisible({ timeout: 10_000 });
  },
);
