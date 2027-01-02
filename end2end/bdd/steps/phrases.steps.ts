import { expect, type Locator, type Page } from "@playwright/test";
import { When, Then } from "../fixtures";
import { PhrasesPage, WordsPage } from "../../pages";
import { waitForFontsReady, waitUntilStable } from "../../helpers/wait";
import { measureRubyOverlap } from "../../helpers/kinsoku_cells.ts";
import { measureWordPitch } from "../../helpers/kinsoku_pitch.ts";
import { measureRubyGap } from "../../helpers/kinsoku_ruby.ts";
import { measureRubySegments } from "../../helpers/kinsoku_segments.ts";

When("пользователь открывает страницу фраз", async ({ page }) => {
  const phrasesPage = new PhrasesPage(page);
  await phrasesPage.goto();
  await phrasesPage.expectPhrasesVisible();
});

When(
  "ищет фразу {string} на странице фраз",
  async ({ page }, query: string) => {
    const phrasesPage = new PhrasesPage(page);
    await phrasesPage.searchInput.fill(query);
  },
);

When("нажимает навигацию к фразам", async ({ page }) => {
  // #823: phrases left the nav bars — the entry point is the words
  // header button now.
  const wordsPage = new WordsPage(page);
  await wordsPage.phrasesButton.click({ timeout: 10_000 });
  await page.waitForURL(/\/phrases$/, { timeout: 10_000 });
});

Then("страница фраз отображается", async ({ page }) => {
  const phrasesPage = new PhrasesPage(page);
  await expect(phrasesPage.phrasesPage).toBeVisible({ timeout: 15_000 });
});

Then("поле поиска фраз содержит {string}", async ({ page }, query: string) => {
  const phrasesPage = new PhrasesPage(page);
  await expect(phrasesPage.searchInput).toHaveValue(query, { timeout: 10_000 });
});

Then("на странице фраз отображается пустое состояние", async ({ page }) => {
  const phrasesPage = new PhrasesPage(page);
  await expect(phrasesPage.emptyState).toBeVisible();
});

Then("отображается поле поиска фраз", async ({ page }) => {
  const phrasesPage = new PhrasesPage(page);
  await expect(phrasesPage.searchInput).toBeVisible();
});

When("нажимает кнопку возврата с фраз", async ({ page }) => {
  await page.goto("/home");
  await page.waitForURL(/\/home$/, { timeout: 10_000 });
});

Then("отображаются кнопки фильтрации фраз", async ({ page }) => {
  await expect(
    page.getByTestId(/phrase.*filter|filter.*phrase/).first(),
  ).toBeVisible({ timeout: 10_000 });
});

Then("карточки фраз имеют непустой текст", async ({ page }) => {
  await expect(page.getByTestId("phrases-card-item").first()).toBeVisible({
    timeout: 30_000,
  });
  const text = await page
    .getByTestId("phrases-card-item")
    .first()
    .textContent();
  expect(text?.trim().length ?? 0).toBeGreaterThan(0);
});

// Main CJK ideograph block only — a deliberate subset of the
// translator's has_kanji ranges (Ext-A/compat omitted): any card this
// filter picks is guaranteed to grow a ruby, which is the direction
// the assertion needs. No need to sync this regex with the translator
// gate if the gate ever widens.
const KANJI_RE = /[\u4E00-\u9FFF]/;

Then("текст фраз содержит фуригану", async ({ page }) => {
  // Furigana arrives either from the precompute blob (#521 fast path)
  // or from the background tokenizer warmup — generous timeout covers
  // the latter in CI (~344 MB dictionary download from the mirror).
  // Anchored to the card (not the translator span): the translator's
  // no-language fallback branch renders plain text without inner
  // test ids, and the card is the stable container either way.
  //
  // The card is picked by kanji presence, NOT by list position (#584):
  // the first card may legitimately be an all-kana phrase — the
  // translator gates ruby on has_kanji (translator.rs), so it renders
  // no ruby by design — and the fresh-user card order floats (Ulid
  // sort), which made ruby-in-first-card a data gamble that flaked
  // this scenario. A kanji-bearing card must always grow a ruby once
  // its tokens render; that invariant is the furigana contract this
  // step pins.
  const kanjiCard = page
    .getByTestId("phrases-card-item")
    .filter({ hasText: KANJI_RE })
    .first();
  await expect(kanjiCard).toBeVisible({ timeout: 30_000 });
  await expect(
    kanjiCard.locator(".furigana-ruby").first(),
    "kanji-bearing phrase card must render furigana ruby",
  ).toBeVisible({ timeout: 120_000 });
});

// uwuwu#2258 ruby-layout oracle on the phrases cards (the token-ruby
// path). The kanji-bearing card selection mirrors the furigana step
// above (#584): first card may be all-kana by legitimate data order.
async function kanjiPhraseCard(page: Page): Promise<Locator> {
  const card = page
    .getByTestId("phrases-card-item")
    .filter({ hasText: KANJI_RE })
    .first();
  await expect(card).toBeVisible({ timeout: 30_000 });
  await expect(
    card.locator(".furigana-ruby").first(),
    "kanji-bearing phrase card must render furigana ruby",
  ).toBeVisible({ timeout: 120_000 });
  // CJK webfonts load with font-display: block (ADR-028): before they
  // land, line boxes are measured on fallback metrics and the ruby
  // overlap oracle reads the pre-fix geometry (uwuwu#2258 CI flake,
  // received 6px). fonts.ready marks the settled state (helpers/wait),
  // but on a slow runner it can resolve before the JP face even starts
  // loading (the ruby is laid out, the face is not requested yet) —
  // explicitly load the faces the measurement depends on first
  // (received 2px in CI at 49144899566/49154586086, 0px locally).
  await page.evaluate(async () => {
    await Promise.all([
      document.fonts.load('20px "Noto Sans JP"', "漢あア"),
      document.fonts.load('20px "Cormorant Garamond"', "漢あア"),
    ]);
  });
  await waitForFontsReady(page);
  return card;
}

Then("фуригана фразы не пересекает строку выше", async ({ page }) => {
  // Mobile width forces the sentence onto several lines — on desktop a
  // short card can legitimately stay on one line and the overlap check
  // would pass vacuously (uwuwu#2258 verification strategy).
  await page.setViewportSize({ width: 390, height: 844 });
  await page.reload({ waitUntil: "domcontentloaded" });
  const card = await kanjiPhraseCard(page);
  const overlap = await measureRubyOverlap(card, { byCell: false });
  expect(
    overlap,
    "аннотация фуриганы пересекает строку выше на карточке фразы",
  ).toBeLessThanOrEqual(1);
});

Then("между аннотациями фразы есть зазор", async ({ page }) => {
  // The first kanji card may carry a single ruby (花火…そろそろでしょうか
  // has exactly one). Measure EVERY kanji card in the sample and take the
  // minimum (uwuwu#2258 review round 1, Low-2): stopping at the first
  // measurable card would miss a stuck pair on any later card.
  await kanjiPhraseCard(page);
  const cards = page
    .getByTestId("phrases-card-item")
    .filter({ hasText: KANJI_RE });
  const count = Math.min(await cards.count(), 10);
  let gap: number | null = null;
  for (let i = 0; i < count; i++) {
    const cardGap = await measureRubyGap(cards.nth(i));
    if (cardGap !== null) {
      gap = gap === null ? cardGap : Math.min(gap, cardGap);
    }
  }
  expect(
    gap,
    "ни на одной из первых кандзи-карточек нет двух аннотаций в одной строке — зазор не измерим",
  ).not.toBeNull();
  expect(
    gap!,
    "соседние аннотации фуриганы слипаются без зазора",
  ).toBeGreaterThan(0);
});

Then("шаг глифов слов фразы не шире нормы", async ({ page }) => {
  // Card order floats with the fresh test user (Ulid sort — see the
  // furigana step above, #584): the first kanji card may carry only
  // single-kanji segments, so scan the kanji cards like the gap step and
  // assert the norm on every multi-kanji word found (uwuwu#2258 round 5
  // CI flake: first card had no multi-kanji segment). Requiring at least
  // one measured word overall keeps the Low-3 pin.
  await kanjiPhraseCard(page);
  const cards = page
    .getByTestId("phrases-card-item")
    .filter({ hasText: KANJI_RE });
  const count = Math.min(await cards.count(), 10);
  let measured = 0;
  for (let i = 0; i < count; i++) {
    const card = cards.nth(i);
    const segments = await measureRubySegments(card);
    const surfaces = [
      ...new Set(
        segments
          .filter(
            (seg) =>
              seg.surface.length >= 2 &&
              /^[\u4E00-\u9FFF]+$/u.test(seg.surface),
          )
          .map((seg) => seg.surface),
      ),
    ];
    if (surfaces.length === 0) continue;
    const reports = await measureWordPitch(card, surfaces);
    for (const report of reports) {
      expect(report.found, `слово ${report.word} не найдено на карточке`).toBe(
        true,
      );
      // A word split by a line wrap reports pitchEm null (diagnostic
      // only); the norm applies to one-line occurrences.
      if (report.pitchEm === null) continue;
      measured++;
      expect(
        report.pitchEm,
        `средний шаг слова ${report.word} шире нормы ${report.allowedEm}em`,
      ).toBeLessThanOrEqual(report.allowedEm);
    }
  }
  expect(
    measured,
    "ни в одной из первых кандзи-карточек нет много кандзи слов в одну строку — шаг не измерен",
  ).toBeGreaterThan(0);
});

When("ищет фразы {string}", async ({ page }, query: string) => {
  const phrasesPage = new PhrasesPage(page);
  // Шаг-действие: заполнили поиск. Дальше поиск догружает детали фраз
  // в фоне, и следующий Then сам ждёт результат (toHaveCount с
  // авто-ретраем) — фиксированная пауза здесь только задерживала
  // прогон и ничего не гарантировала.
  await phrasesPage.searchPhrases(query);
});

Then("на странице фраз нет карточек", async ({ page }) => {
  await expect(page.getByTestId("phrases-card-item")).toHaveCount(0, {
    timeout: 10_000,
  });
});

/**
 * Network log across the phrases-page-load When-step of the lazy-load
 * scenario (#540-В1): the Then-step counts phrase data chunk requests.
 */
let phrasesRequestLog: string[] = [];

/**
 * The chunk stream has no terminal marker, so the quiet window stays.
 * Run 48089934202 put the assertion step at 1.0 s; the PR's rerun
 * (48125910709) put it at 1.5 s because one late sample adds three
 * 500 ms intervals — 5 s keeps 3.3× headroom over that run. The
 * ceiling bounds the wait, but a timeout is caught below and folded
 * into the assertion text; the negative assertion decides the verdict.
 */
const PHRASE_CHUNK_TIMEOUT_MS = 5_000;

When(
  "пользователь открывает страницу фраз с записью сетевых запросов",
  async ({ page }) => {
    phrasesRequestLog = [];
    page.on("request", (request) => phrasesRequestLog.push(request.url()));
    const phrasesPage = new PhrasesPage(page);
    await phrasesPage.goto();
    await phrasesPage.expectPhrasesVisible();
  },
);

Then(
  "количество загруженных чанков данных фраз ограничено видимой пачкой",
  async () => {
    const chunkUrl = /\/phrases\/data\/p\d{4}\.json/;
    const countNow = () =>
      phrasesRequestLog.filter((url) => chunkUrl.test(url)).length;

    // Wait for the request stream to stabilize: two consecutive samples
    // with the same count mean the burst is over. The pre-#540 behavior
    // (fetch EVERY chunk of the user's ~6k phrases) kept the stream busy
    // for a long time and would sail far past the bound below; the lazy
    // visible-slice load settles quickly on a few dozen chunks.
    let settleError = "";
    await waitUntilStable(countNow, {
      label: "phrase data chunk requests",
      quietMs: 1_000,
      timeoutMs: PHRASE_CHUNK_TIMEOUT_MS,
      pollMs: 500,
    }).catch((error: unknown) => {
      // Поток не устоялся — уходим к проверке ниже: она сообщает
      // фактическое число загруженных чанков, это и есть actionable
      // сигнал (как и раньше, когда цикл просто исчерпывал итерации).
      settleError = error instanceof Error ? error.message : String(error);
    });

    const finalCount = countNow();
    expect(
      finalCount,
      `the lazy phrases page must load only the visible slice's chunks (#540), got ${finalCount}` +
        (settleError
          ? ` — the request stream never settled: ${settleError}`
          : ""),
    ).toBeLessThanOrEqual(60);
    // Positive control: data WAS loaded (the preceding step already
    // asserted non-empty card text, this guards against a vacuous zero).
    expect(
      finalCount,
      "the visible slice must actually fetch its chunks",
    ).toBeGreaterThan(0);
  },
);

When("удаляет первую фразу", async ({ page }) => {
  await page
    .getByTestId("phrases-card-item")
    .first()
    .locator('[data-testid*="delete"]')
    .first()
    .click();
});

Then("отображается сообщение о подтверждении удаления", async ({ page }) => {
  const phrasesPage = new PhrasesPage(page);
  await expect(phrasesPage.deleteModal).toBeVisible();
});
