import { expect } from "@playwright/test";

import { Then, When } from "../fixtures";
import { GrammarPage } from "../../pages";

// Grammar practice steps live apart from the list/detail steps: the
// session's question/answer cycle is a separate chunk of the feature.

When("нажимает кнопку практики", async ({ page }) => {
  // On desktop the practice session is rendered inline (no tabs to click);
  // on mobile it lives behind the "practice" tab. Pick whichever applies.
  const practiceTab = page.getByTestId("grammar-detail-tabs-practice");
  if (await practiceTab.isVisible().catch(() => false)) {
    await practiceTab.click();
  }
  await expect(
    page
      .getByTestId("grammar-practice-progress")
      .or(page.getByTestId("grammar-practice-complete"))
      .or(page.getByTestId("grammar-practice-no-words")),
  ).toBeVisible({ timeout: 15_000 });
});

Then("отображается сессия практики с вопросами", async ({ page }) => {
  await expect(page.getByTestId("grammar-practice-progress")).toBeVisible({
    timeout: 15_000,
  });
});

Then("отображается вопрос практики", async ({ page }) => {
  await expect(page.getByTestId("grammar-practice-progress")).toBeVisible({
    timeout: 15_000,
  });
});

Then("отображаются варианты ответа практики", async ({ page }) => {
  await expect(page.getByTestId("grammar-practice-option-0")).toBeVisible({
    timeout: 10_000,
  });
});

When("даёт неверный ответ в сессии практики", async ({ page }) => {
  const grammarPage = new GrammarPage(page);
  const first = grammarPage.practiceOptions[0];
  // The generator draws the correct index from entropy; one preset
  // question gives a wrong answer with probability 3/4. Cycles through
  // «Ответ → Следующий → Ещё раз» give each round a fresh draw.
  const MAX_ROUNDS = 30;
  for (let round = 0; round < MAX_ROUNDS; round += 1) {
    await expect(first).toBeVisible({ timeout: 10_000 });
    await first.click();
    await expect(grammarPage.practiceNextBtn).toBeVisible({ timeout: 10_000 });
    const classes = (await first.getAttribute("class")) ?? "";
    if (classes.includes("quiz-option-wrong")) return;
    await grammarPage.practiceNextBtn.click();
    await expect(grammarPage.practiceComplete).toBeVisible({
      timeout: 10_000,
    });
    await grammarPage.practiceAgainBtn.click();
    await expect(grammarPage.practiceProgress).toBeVisible({
      timeout: 10_000,
    });
  }
  throw new Error(
    `a wrong answer never appeared within ${MAX_ROUNDS} practice rounds`,
  );
});

Then(
  "каждая кнопка ответа создаёт контекст для знака вердикта",
  async ({ page }) => {
    const options = page.getByTestId(/^grammar-practice-option-/);
    await expect(options).toHaveCount(4, { timeout: 10_000 });
    // ✓/✕ are absolutely positioned ::after badges. Without a
    // positioning context on the clicked button both badges land on
    // the section card corner and overlap (uwuwu#1939).
    await expect
      .poll(
        async () =>
          options.evaluateAll((elements) =>
            elements.every(
              (element) => getComputedStyle(element).position === "relative",
            ),
          ),
        { timeout: 10_000 },
      )
      .toBe(true);
  },
);

Then("знаки вердикта соответствуют классу каждой опции", async ({ page }) => {
  const options = page.getByTestId(/^grammar-practice-option-/);
  await expect(options).toHaveCount(4, { timeout: 10_000 });
  const badges = await options.evaluateAll((elements) =>
    elements.map((element) => ({
      classes: element.className,
      content: getComputedStyle(element, "::after").content,
    })),
  );
  const byClass = (name: string) =>
    badges.filter((badge) => badge.classes.includes(name));

  // The When-step guarantees a wrong answer: the selected button owns
  // the cross, the revealed option keeps the check, the two distractors
  // stay unmarked. The badge is the ::after of its own button.
  expect(
    byClass("quiz-option-wrong"),
    "one selected wrong option",
  ).toHaveLength(1);
  expect(
    byClass("quiz-option-correct"),
    "one revealed correct option",
  ).toHaveLength(1);
  expect(byClass("quiz-option-dimmed"), "two dimmed distractors").toHaveLength(
    2,
  );
  expect(byClass("quiz-option-wrong")[0].content).toBe('"✕"');
  expect(byClass("quiz-option-correct")[0].content).toBe('"✓"');
  for (const dimmed of byClass("quiz-option-dimmed")) {
    expect(dimmed.content).toBe("none");
  }
});

When("отвечает на все вопросы практики", async ({ page }) => {
  // Each question: pick the first option, then advance via Next. After an
  // option is clicked the practice session locks all options (pointer-
  // events-none) and surfaces the Next button, so the loop has to prefer
  // Next over re-clicking an option. On the last question Next sets
  // is_completed and the completion screen replaces the question card.
  // Upper bound is QUESTION_COUNT (20 in Rust) + buffer for retries.
  const MAX_ANSWER_ITERATIONS = 30;
  for (let i = 0; i < MAX_ANSWER_ITERATIONS; i++) {
    const complete = page.getByTestId("grammar-practice-complete");
    if (await complete.isVisible({ timeout: 1_000 }).catch(() => false)) break;

    const nextBtn = page.getByTestId("grammar-practice-next-btn");
    if (await nextBtn.isVisible({ timeout: 500 }).catch(() => false)) {
      await nextBtn.click();
      continue;
    }

    const option = page.getByTestId("grammar-practice-option-0");
    if (await option.isVisible({ timeout: 2_000 }).catch(() => false)) {
      const klass = (await option.getAttribute("class")) ?? "";
      if (!klass.includes("pointer-events-none")) {
        await option.click();
        continue;
      }
    }
    // Сессия блокирует опции сразу после ответа и показывает кнопку
    // «Далее». Ждём состояния, а не фиксированной паузы: таймаут
    // здесь — явный провал шага (раньше цикл молча крутился и падал
    // позже, в Then, с невнятным сообщением).
    await expect
      .poll(
        async () => {
          if (await complete.isVisible().catch(() => false)) return true;
          if (await nextBtn.isVisible().catch(() => false)) return true;
          const classes = await option
            .getAttribute("class", { timeout: 1_000 })
            .catch(() => null);
          // No option at all is not "the option is unlocked" —
          // keep waiting for the session to move on.
          if (classes === null) return false;
          return !classes.includes("pointer-events-none");
        },
        { timeout: 10_000 },
      )
      .toBe(true);
  }
});

Then("отображается завершение практики", async ({ page }) => {
  await expect(page.getByTestId("grammar-practice-complete")).toBeVisible({
    timeout: 15_000,
  });
});
