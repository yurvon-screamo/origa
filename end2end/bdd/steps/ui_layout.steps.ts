import { expect } from "@playwright/test";
import { test, Given, When, Then } from "../fixtures";
import { readStoredUser, writeStoredUser } from "../../shots/seed.ts";
import {
  GRAMMAR_HERO_CARD_SELECTOR,
  measureTextInk,
} from "../../helpers/text-ink.ts";
import { measureImportRows } from "../../helpers/import-rows.ts";
import { completeOnboardingToScoring } from "../../helpers/onboarding.ts";
import { OnboardingPage } from "../../pages";

const COUNTER_ID = "01JCBZ8QK0AX4W7YH2Z5P9T3GE";

interface MemoryState {
  current_state: {
    stability: { value: number };
    difficulty: { value: number };
    next_review_date: string;
    card_state: string;
  };
  reps: number;
  lapses: number;
  easy_count: number;
  good_count: number;
  last_review_date: string;
  last_rating: string;
  consecutive_again: number;
  ghost: null;
  marked_known_at: null;
}

interface SeedCard {
  card_id: string;
  card: {
    Counter: {
      suffix: string;
      bindings: { number: number; memory: MemoryState }[];
    };
  };
  memory_history: MemoryState;
  is_favorite: boolean;
  perfect_streak_since_known: number;
  favorite_changed_at: null;
}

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
  const memory: MemoryState = {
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
  const card: SeedCard = {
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
  cards[COUNTER_ID] = card;
  await writeStoredUser(page, stored.key, JSON.stringify(user));
  await page.reload({ waitUntil: "domcontentloaded" });
});

const SURFACES = {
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
    // The JP rule form used to share the badge row and has no test id.
    // Measure every glyph of the hero card, not only the marked RU meaning.
    cardSelector: GRAMMAR_HERO_CARD_SELECTOR,
  },
} as const;

type SurfaceId = keyof typeof SURFACES;
interface SurfaceSpec {
  tag: string;
  text: string;
  cardSelector?: string;
}

Then(
  "статус-тег {string} не перекрывает чернила текста",
  async ({ page }, rawSurface: string) => {
    if (!(rawSurface in SURFACES)) {
      throw new Error(`unknown surface ${rawSurface}`);
    }
    const surface = rawSurface as SurfaceId;
    const pair: SurfaceSpec = SURFACES[surface];
    const measurement = await measureTextInk(page, pair.tag, pair.text, {
      cardSelector: pair.cardSelector,
    });
    await test.info().attach(`ink-${surface}`, {
      body: JSON.stringify(measurement),
      contentType: "application/json",
    });
    expect(measurement, `${surface}: measured`).not.toBeNull();
    expect(
      measurement!.inkRects.length,
      `${surface}: измерены чернила текста`,
    ).toBeGreaterThan(0);
    expect(measurement!.overlaps, `${surface}: glyphs under the tag`).toBe(0);
    expect(measurement!.outside, `${surface}: glyphs outside their cell`).toBe(
      0,
    );
  },
);

When("пользователь устанавливает ширину 360px", async ({ page }) => {
  await page.setViewportSize({ width: 360, height: 844 });
});

Then("имена строк импорта не рвутся посреди слова", async ({ page }) => {
  const rows = await measureImportRows(page);
  const broken = rows.flatMap((row) =>
    row.brokenNameWords.map((word) => `${row.name}: ${word}`),
  );
  const measured = rows.reduce((total, row) => total + row.nameWordCount, 0);
  await test.info().attach("import-name-words", {
    body: JSON.stringify(rows),
    contentType: "application/json",
  });
  expect(rows.length, "сводка показывает строки импорта").toBeGreaterThan(0);
  expect(measured, "измерено хотя бы одно слово имени").toBeGreaterThan(0);
  expect(broken, `целые слова имён: ${JSON.stringify(broken)}`).toEqual([]);
});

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
  const visible = rows.filter((row) => Number.isFinite(row.wordsRight));
  expect(visible.length).toBeGreaterThan(3);
  const rights = visible.map((row) => row.wordsRight);
  expect(
    Math.max(...rights) - Math.min(...rights),
    "words column shares its right edge",
  ).toBeLessThanOrEqual(1);
  for (const row of visible) {
    expect(
      row.nameToCountGap,
      `gap between name and counts in ${row.name}`,
    ).toBeGreaterThanOrEqual(8);
    expect(
      row.countToWordsGap,
      `gap between counters in ${row.name}`,
    ).toBeGreaterThanOrEqual(8);
    // The set count and the word count are one right-aligned group: the
    // old layout put the set count next to the name (gap in the hundreds).
    expect(
      row.countToWordsGap,
      `counters stay in one right group in ${row.name}`,
    ).toBeLessThanOrEqual(16);
    expect(row.countLines, `set count stays on one line in ${row.name}`).toBe(
      1,
    );
    expect(row.wordLines, `word count stays on one line in ${row.name}`).toBe(
      1,
    );
  }
});
