import { expect, type Page } from "@playwright/test";
import { Given, When, Then, test } from "../fixtures";
import { WordsPage } from "../../pages";
import {
  clearVocabularyCache,
  stallVocabulary,
} from "../../helpers/vocabulary_stall.ts";

/** App log lines that tell the story of the recovery; they land in the
 * test annotations, so a red run names the stage that stalled. */
const RETRY_LINE = /Retrying the failed dictionaries/;
const RECOVERY_LOG =
  /recovery|Retrying the failed|Failed to load|warmed up|warmup failed/i;
const recoveryLog: string[] = [];
/** Armed once the first boot is over, before the steps that inspect the
 * open app: a warm tree retries within seconds. The app's own log line
 * names the retry — the loading overlay alone cannot (a deck sync shows
 * the same overlay for a few milliseconds). */
const watch: { announced: Promise<unknown> | null } = { announced: null };
let recoveryWatchStartedAt = 0;

function recordRecoveryLog(page: Page): void {
  page.on("console", (message) => {
    const text = message.text();
    if (recoveryLog.length < 200 && RECOVERY_LOG.test(text)) {
      recoveryLog.push(`${Date.now() % 1000000} ${text.slice(0, 200)}`);
    }
  });
}

/**
 * Deferred recovery of a partially failed startup (uwuwu#3080): a CDN
 * request that stalls past the idle timeout must not leave the dictionary
 * missing until an app restart.
 */

/** Upper bound of the recovery from the end of the failed boot: the
 * tokenizer warmup wait (60 s), the first pause (5 s) and the reload of
 * the dictionary. */
const RECOVERY_BUDGET_MS = 150_000;

function firstWordCard(page: Page) {
  return new WordsPage(page).wordsGrid.getByTestId("words-card-item").first();
}

Given(
  "кэш словаря слов пуст и первый ответ задерживается на {int} секунд",
  async ({ page }, seconds: number) => {
    recoveryLog.length = 0;
    recordRecoveryLog(page);
    await clearVocabularyCache(page);
    await stallVocabulary(page, seconds);
  },
);

When("приложение открылось без экрана ошибки", async ({ page }) => {
  // The stalled dictionary failed, the rest loaded from cache: the app
  // opens on what it has (ADR-053, partial failure).
  await page
    .getByTestId("app-loading-overlay")
    .waitFor({ state: "detached", timeout: 90_000 });
  // The first boot's overlay is gone: the next one is the recovery retry.
  recoveryWatchStartedAt = Date.now();
  const announced: Promise<unknown> = page.waitForEvent("console", {
    predicate: (message) => RETRY_LINE.test(message.text()),
    timeout: RECOVERY_BUDGET_MS,
  });
  // A rejection before the watcher is awaited must not stay unhandled.
  announced.catch(() => undefined);
  watch.announced = announced;
  await expect(page.getByTestId("app-load-error")).toBeHidden();
});

Then("карточка слова показывает неизвестный перевод", async ({ page }) => {
  // The app is open, the word dictionary is the missing part: the card
  // renders the question without a translation.
  const card = firstWordCard(page);
  await card.scrollIntoViewIfNeeded();
  await expect(
    card.getByTestId("words-card-translations"),
    "a missing dictionary leaves the translation unknown",
  ).toHaveText("?");
});

Then("отображается плашка незагрузившихся словарей", async ({ page }) => {
  await expect(page.getByTestId("recovery-banner")).toBeVisible();
});

Then("плашка незагрузившихся словарей не отображается", async ({ page }) => {
  await expect(page.getByTestId("recovery-banner")).toBeHidden();
});

When(
  "не позже чем через {int} секунд словари загружаются повторно без перезапуска",
  async ({ page }, seconds: number) => {
    test.info().annotations.push({
      type: "recovery-log",
      description: recoveryLog.join("\n"),
    });
    const budget = seconds * 1000;
    const overlay = page.getByTestId("app-loading-overlay");
    if (watch.announced === null) {
      throw new Error("the retry watcher was never armed");
    }
    await watch.announced;
    const retryAfterMs = Date.now() - recoveryWatchStartedAt;
    const remaining = Math.max(budget - retryAfterMs, 1_000);
    await overlay.waitFor({ state: "detached", timeout: remaining });
    const recoveredAfterMs = Date.now() - recoveryWatchStartedAt;
    test
      .info()
      .annotations.push(
        {
          type: "recovery",
          description: `retry announced after ${retryAfterMs} ms`,
        },
        {
          type: "recovery",
          description: `overlay detached after ${recoveredAfterMs} ms`,
        },
      );
    for (const line of recoveryLog) console.warn(`[recovery-log] ${line}`);
    console.warn(
      `[recovery] retry announced after ${retryAfterMs} ms, detached after ${recoveredAfterMs} ms`,
    );
    expect(
      recoveredAfterMs,
      `the recovery must conclude within ${RECOVERY_BUDGET_MS} ms`,
    ).toBeLessThanOrEqual(RECOVERY_BUDGET_MS);
    // The recovery restarts the pipeline in place: the page object stays,
    // no navigation was issued by the test.
    await expect(page).toHaveURL(/\/words/);
  },
);

Then("карточка слова показывает перевод", async ({ page }) => {
  const translations = firstWordCard(page).getByTestId(
    "words-card-translations",
  );
  await expect(translations).not.toHaveText("?");
  await expect(translations).not.toHaveText("");
});
