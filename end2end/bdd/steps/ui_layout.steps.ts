import { expect } from "@playwright/test";
import { test, Given, Then } from "../fixtures";
import { readStoredUser, writeStoredUser } from "../../shots/seed.ts";
import { measureTextInk } from "../../helpers/text-ink.ts";
import { measureImportRows } from "../../helpers/import-rows.ts";
import { completeOnboardingToScoring } from "../../helpers/onboarding.ts";
import { OnboardingPage } from "../../pages";

const COUNTER_ID = "01JCBZ8QK0AX4W7YH2Z5P9T3GE";

Given(
  "новый пользователь дошёл до шага сводки импорта с наборами",
  async ({ page }) => {
    const reached = await completeOnboardingToScoring(page, {
      level: "N4",
      stopAtSummary: true,
    });
    expect(reached, "onboarding must stop at the summary step").toBe(true);
    const onboarding = new OnboardingPage(page);
    await expect(onboarding.summaryStep).toBeVisible({ timeout: 15_000 });
  },
);

/** A counter card whose memory is neither new nor known: В ПРОЦЕССЕ. */
Given("у пользователя есть счётный суффикс в процессе", async ({ page }) => {
  const stored = await readStoredUser(page);
  const user = JSON.parse(stored.value) as {
    knowledge_set?: { study_cards?: Record<string, unknown> };
  };
  user.knowledge_set ??= {};
  const cards = (user.knowledge_set.study_cards ??= {});
  const stamp = new Date().toISOString().replace(/\.\d{3}Z$/, "Z");
  const memory = {
    current_state: {
      stability: { value: 3.0 },
      difficulty: { value: 5.0 },
      next_review_date: stamp,
      card_state: "Review",
    },
    reps: 1,
    lapses: 0,
    easy_count: 0,
    good_count: 1,
    last_review_date: stamp,
    last_rating: "Good",
    consecutive_again: 0,
    ghost: null,
    marked_known_at: null,
  };
  cards[COUNTER_ID] = {
    card_id: COUNTER_ID,
    card: {
      Counter: {
        suffix: "本",
        bindings: [1, 2, 3].map((number) => ({ number, memory })),
      },
    },
    memory_history: memory,
    is_favorite: false,
    perfect_streak_since_known: 0,
    favorite_changed_at: null,
  };
  await writeStoredUser(page, stored.key, JSON.stringify(user));
  await page.reload({ waitUntil: "domcontentloaded" });
});

const SURFACES: Record<string, { tag: string; text: string }> = {
  "counter-card": {
    tag: "counter-card-status-",
    text: "counter-card-answer-",
  },
  "counter-detail": {
    tag: "counters-detail-status",
    text: "counters-detail-meaning",
  },
  "kanji-card": { tag: "kanji-card-status-", text: "kanji-card-answer-" },
  "kanji-hero": {
    tag: "kanji-detail-status",
    text: "kanji-detail-meaning",
  },
  "kanji-hero-mobile": {
    tag: "kanji-detail-status-mobile",
    text: "kanji-detail-meaning-mobile",
  },
  "grammar-card": {
    tag: "grammar-card-status-",
    text: "grammar-card-heading-",
  },
  "grammar-hero": {
    tag: "grammar-detail-status",
    text: "grammar-detail-meaning",
  },
  "grammar-hero-mobile": {
    tag: "grammar-detail-status-mobile",
    text: "grammar-detail-meaning-mobile",
  },
};

Then(
  "статус-тег {string} не перекрывает чернила текста",
  async ({ page }, surface: string) => {
    const pair = SURFACES[surface];
    if (!pair) throw new Error(`unknown surface ${surface}`);
    await page
      .locator(`[data-testid^="${pair.tag}"]`)
      .first()
      .waitFor({ timeout: 15_000 });
    await page
      .locator(`[data-testid^="${pair.text}"]`)
      .first()
      .waitFor({ timeout: 15_000 });
    const ids = await page.evaluate(
      ({ tag, text }) => ({
        tag:
          document
            .querySelector(`[data-testid^="${tag}"]`)
            ?.getAttribute("data-testid") ?? "",
        text:
          document
            .querySelector(`[data-testid^="${text}"]`)
            ?.getAttribute("data-testid") ?? "",
        available: Array.from(document.querySelectorAll("[data-testid]"))
          .map((node) => node.getAttribute("data-testid") ?? "")
          .filter((id) => id.startsWith(tag.split("-").slice(0, 2).join("-")))
          .slice(0, 20),
      }),
      pair,
    );
    expect(
      ids.tag,
      `${surface}: status tag rendered; available=${JSON.stringify(ids.available)}`,
    ).not.toBe("");
    expect(ids.text, `${surface}: text rendered`).not.toBe("");
    const measurement = await measureTextInk(page, ids.tag, ids.text);
    await test.info().attach(`ink-${surface}`, {
      body: JSON.stringify(measurement),
      contentType: "application/json",
    });
    expect(measurement, `${surface}: measured`).not.toBeNull();
    expect(measurement!.overlaps, `${surface}: glyphs under the tag`).toBe(0);
    expect(measurement!.outside, `${surface}: glyphs outside their cell`).toBe(
      0,
    );
  },
);

Then("колонки строки импорта разделены и выровнены", async ({ page }) => {
  const rows = await measureImportRows(page);
  await test.info().attach("import-rows", {
    body: JSON.stringify(rows),
    contentType: "application/json",
  });
  expect(
    rows.length,
    "summary shows the four selected sources",
  ).toBeGreaterThan(3);
  const visible = rows.filter((row) => Number.isFinite(row.words.right));
  expect(visible.length).toBeGreaterThan(3);
  const rights = visible.map((row) => row.words.right);
  expect(
    Math.max(...rights) - Math.min(...rights),
    "words column shares its right edge",
  ).toBeLessThanOrEqual(1);
  for (const row of visible) {
    expect(
      row.words.left - row.count.right,
      `gap in row ${row.name}`,
    ).toBeGreaterThanOrEqual(8);
    expect(row.countLines, `set count stays on one line in ${row.name}`).toBe(
      1,
    );
    expect(row.wordLines, `word count stays on one line in ${row.name}`).toBe(
      1,
    );
  }
});
