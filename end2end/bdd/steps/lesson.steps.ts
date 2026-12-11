import { expect, type Page } from "@playwright/test";
import { Given, When, Then } from "../fixtures";
import { HomePage, LessonPage, WordsPage } from "../../pages";
import {
  answerTrainingForgot,
  answerTrainingRemember,
  awaitHandVisible,
  completeAcquaintanceHandIfPresent,
  completeLessonFlexible,
  completeTrainingUntilCriterion,
  runAcquaintancePresentation,
} from "../../helpers/lesson";
import { readStoredUser, writeStoredUser } from "../../shots/seed.ts";
import { measureWordLines, SMALL_KANA } from "../../helpers/kinsoku.ts";
import { getAppBaseUrl } from "../../config";
import { dueCorpus } from "../../shots/presets/due-corpus.ts";
import { pinnedLessonRoute, requiredPin } from "../../shots/pin.ts";
import { waitPracticeSettled } from "../../helpers/practice_settle";

When(
  "пользователь добавил слово из текста {string}",
  async ({ page }, text: string) => {
    const wordsPage = new WordsPage(page);
    await wordsPage.goto();
    await wordsPage.expectWordsVisible();
    await wordsPage.openAddModal();
    await wordsPage.enterText(text);
    await wordsPage.analyzeText();
    await wordsPage.selectFirstWord();
    await wordsPage.addSelectedWords();
    await expect(wordsPage.wordsGrid).toBeVisible({ timeout: 10_000 });
  },
);

When("пользователь начинает урок", async ({ page }) => {
  const homePage = new HomePage(page);
  await homePage.goto();
  await homePage.startLesson();
});

Given("у пользователя готова рука кандзи с письмом", async ({ page }) => {
  // The due-corpus preset of the shots scenario lesson-reading-quiz:
  // a full imported corpus whose due queue is kanji cards only, so the
  // pinned hand (seed 5) deals the writing card deterministically.
  // Applied here — before any onboarding skip — because the preset
  // itself drives the onboarding import on a fresh profile.
  await dueCorpus({ page, baseURL: getAppBaseUrl() });
});

When(
  "пользователь открывает закреплённую руку письма на desktop 1280x800",
  async ({ page }) => {
    await page.setViewportSize({ width: 1280, height: 800 });
    await page.goto(pinnedLessonRoute(requiredPin("lesson-reading-quiz")));
    await page
      .getByTestId("lesson-page")
      .waitFor({ state: "visible", timeout: 90_000 });
    // Walk the pinned hand like the shots scenario does: answer each
    // card with its own controls until the writing card appears. The
    // walk is bounded — a hand that never deals the writing card is a
    // drift (re-pin the shots scenario), not a retry.
    const writingCanvas = page.getByTestId("writing-practice-canvas");
    let found = false;
    // Bound 60, not the pin's 12: a wrong quiz answer re-queues its
    // card (Again semantics), so the writing card's position in the
    // walk depends on which answers landed wrong — the hand itself
    // is 27 cards. 60 covers a full hand plus re-queues; a card the
    // walk truly cannot advance still fails the bound as a drift.
    for (let card = 1; card <= 60; card += 1) {
      if (await writingCanvas.isVisible().catch(() => false)) {
        found = true;
        break;
      }
      if (
        await page
          .getByTestId("lesson-complete-screen")
          .isVisible()
          .catch(() => false)
      ) {
        break;
      }
      await advanceLessonCard(page);
    }
    expect(
      found,
      "the pinned hand must deal the writing card within 60 walked cards",
    ).toBe(true);
  },
);

/** Advances one lesson card past its question side (shots walk mirror). */
async function advanceLessonCard(page: Page): Promise<void> {
  // Bounded waits, not instant isVisible probes: a card still
  // settling (answer side animating in, art resolving) must not be
  // read as "control absent" and skipped into a stuck loop.
  const visible = async (testId: string): Promise<boolean> =>
    page
      .getByTestId(testId)
      .waitFor({ state: "visible", timeout: 2_000 })
      .then(() => true)
      .catch(() => false);
  const click = async (testId: string): Promise<void> => {
    await page
      .getByTestId(testId)
      .click({ timeout: 4_000 })
      .catch(() => undefined);
    await page.waitForTimeout(500);
  };
  // Quiz cards: the submit button appears only after a selection (and
  // a bare submit would not advance anyway) — pick the first option,
  // submit when offered, then take the feedback's next button.
  const optionCount = await page
    .locator('[data-testid^="quiz-option-"]')
    .count()
    .catch(() => 0);
  if (optionCount > 0) {
    await click("quiz-option-0");
    if (await visible("quiz-submit-btn")) await click("quiz-submit-btn");
    await click("lesson-card-next-btn");
    return;
  }
  // A card whose reveal already landed (a previous advance click
  // revealed it but its rating click missed) shows the rating buttons
  // directly — rate it instead of looking for a reveal that is gone.
  if (await visible("lesson-rating-btn-good")) {
    await click("lesson-rating-btn-good");
    return;
  }
  const pairs: ReadonlyArray<readonly [string, string]> = [
    ["yesno-no-btn", "lesson-card-next-btn"],
    ["audio-recall-reveal-btn", "audio-recall-know-btn"],
    ["lesson-show-answer-btn", "lesson-rating-btn-again"],
    ["lesson-card-next-btn", "lesson-card-next-btn"],
  ];
  for (const [revealId, advanceId] of pairs) {
    if (await visible(revealId)) {
      await click(revealId);
      if (advanceId !== revealId) await click(advanceId);
      return;
    }
  }
  await page.waitForTimeout(700);
}

Then(
  "холст письма в уроке занимает основную часть карточки",
  async ({ page }) => {
    const viewport = page.viewportSize();
    expect(viewport, "the scenario viewport must be set").not.toBeNull();
    expect(
      `${viewport!.width}x${viewport!.height}`,
      "the acceptance triple is calibrated for 1280x800 (54svh ceiling)",
    ).toBe("1280x800");
    // Terminal settle, then a loud fail on the error branch: the
    // pinned hand's writing kanji art (食) is listed in
    // end2end/cdn-manifest.txt, so the error branch here means the
    // CI corpus mirror lost the art — a broken fixture contour, not
    // a layout to measure (the error block is taller and would also
    // skew the shares). uwuwu#2253.
    const settled = await waitPracticeSettled(
      page,
      "writing-practice-progress",
      "writing-practice-hint-btn",
    );
    expect(
      settled,
      "kanji art unavailable in the e2e corpus mirror is a broken fixture contour: " +
        "the pinned writing kanji's SVG must be listed in end2end/cdn-manifest.txt " +
        "(kanji_animations/食.svg) so the CI mirror serves it; measuring the " +
        "error branch instead would skew the geometry shares",
    ).toBe("ready");
    const probe = await page.evaluate(() => {
      const canvas = document.querySelector(
        '[data-testid="writing-practice-canvas"]',
      );
      const card = document.querySelector('[data-testid="lesson-card-root"]');
      if (!canvas || !card) return null;
      const c = canvas.getBoundingClientRect();
      const r = card.getBoundingClientRect();
      const pad = getComputedStyle(card);
      return {
        width: c.width,
        height: c.height,
        innerWidth:
          r.width -
          Number.parseFloat(pad.paddingLeft) -
          Number.parseFloat(pad.paddingRight),
        innerHeight:
          r.height -
          Number.parseFloat(pad.paddingTop) -
          Number.parseFloat(pad.paddingBottom),
      };
    });
    expect(
      probe,
      "writing-practice-canvas and lesson-card-root must be rendered",
    ).not.toBeNull();
    const m = probe!;
    const context = `canvas ${m.width.toFixed(1)}x${m.height.toFixed(1)}px in ${m.innerWidth.toFixed(0)}x${m.innerHeight.toFixed(0)} inner card at 1280x800`;
    // Width and height separately: the squashed-canvas regression
    // (explicit height overriding aspect-ratio) keeps the width and
    // collapses the height — deriving shares from width alone would
    // pass it green. uwuwu#2253.
    expect(
      Math.abs(m.width - m.height),
      `canvas must stay square (${context})`,
    ).toBeLessThanOrEqual(2);
    expect(
      Math.min(m.width, m.height),
      `canvas side must be at least 430px (${context})`,
    ).toBeGreaterThanOrEqual(430);
    expect(
      m.height / m.innerHeight,
      `height share of the inner card must be at least 60% (${context})`,
    ).toBeGreaterThanOrEqual(0.6);
    expect(
      (m.width * m.height) / (m.innerWidth * m.innerHeight),
      `area share of the inner card must be at least 25% (${context})`,
    ).toBeGreaterThanOrEqual(0.25);
  },
);

When(
  "пользователь добавил все слова из текста {string}",
  async ({ page }, text: string) => {
    const wordsPage = new WordsPage(page);
    await wordsPage.goto();
    await wordsPage.expectWordsVisible();
    await wordsPage.openAddModal();
    await wordsPage.enterText(text);
    await wordsPage.analyzeText();
    // analyze_text() pre-selects every token — add them all as-is.
    await wordsPage.addSelectedWords();
    await expect(wordsPage.wordsGrid).toBeVisible({ timeout: 10_000 });
  },
);

When(
  "пользователь отвечает в тренировке «Помню» {int} раз подряд",
  async ({ page, acqTrainingLog }, times: number) => {
    const training = page.getByTestId("acquaintance-training");
    await training.waitFor({ state: "visible", timeout: 10_000 });
    for (let i = 0; i < times; i++) {
      // Карта читается ДО ответа по свежему DOM (прошлый ответ подтверждён
      // ростом data-rotation-index внутри хелпера).
      acqTrainingLog.push((await training.getAttribute("data-card-id")) ?? "");
      const recorded = await answerTrainingRemember(page);
      expect(recorded, `ответ №${i + 1} не записался`).toBe(true);
    }
  },
);

Then(
  "каждый круг тренировки показывает каждую карту ровно один раз",
  async ({ acqTrainingLog }) => {
    const all = [...acqTrainingLog];
    const cards = Array.from(new Set(all));
    expect(
      cards.length,
      `в тренировке должно быть несколько карт, лог: ${all.join(",")}`,
    ).toBeGreaterThan(1);
    const fullRounds = Math.floor(all.length / cards.length);
    expect(
      fullRounds,
      `лог должен содержать хотя бы один полный круг, лог: ${all.join(",")}`,
    ).toBeGreaterThan(0);
    // Полные окна: множество карт каждого круга == множество всех карт,
    // без повторов внутри круга (независимо от перемешивания между кругами).
    for (let round = 0; round < fullRounds; round++) {
      const window = all.slice(
        round * cards.length,
        (round + 1) * cards.length,
      );
      expect(
        new Set(window).size,
        `круг ${round + 1} не должен повторять карты, лог: ${all.join(",")}`,
      ).toBe(cards.length);
      expect(
        cards.every((c) => window.includes(c)),
        `круг ${round + 1} должен показать каждую карту, лог: ${all.join(",")}`,
      ).toBe(true);
    }
  },
);

Then("фронт тренировки показывает слово или аудио", async ({ page }) => {
  const front = page.getByTestId("acquaintance-training-front");
  await front.waitFor({ state: "visible", timeout: 10_000 });
  const japanese = /[\u3040-\u30ff\u4e00-\u9faf]/;
  const audioButton = front.getByTestId("acquaintance-audio-front-play");

  // Текстовый фронт на Forward даёт и проигрыш монеты при доступном
  // аудио, и недоступность аудио. Три исхода пробы:
  //   звук    — кнопка повтора видна, текст слова спрятан;
  //   тишина  — текстовый фронт со словом, кнопки нет;
  //   ошибка  — сбой DOM-опроса: исключение падает шаг с причиной.
  const state = { audioCount: 0, text: "" };
  try {
    await expect
      .poll(
        async () => {
          state.audioCount = await audioButton.count();
          state.text = (await front.textContent()) ?? "";
          return state.audioCount > 0 || japanese.test(state.text);
        },
        { timeout: 1_000, intervals: [50, 100, 200] },
      )
      .toBe(true);
  } catch (error) {
    throw new Error(
      `фронт тренировки: сбой DOM-опроса или за 1 с не показаны слово и кнопка аудио: ${String(error)}`,
      { cause: error },
    );
  }

  // Текстовую ветку доказал poll: слово видно, кнопки аудио нет.
  if (state.audioCount > 0) {
    expect(state.audioCount, "аудио-фронт: ровно одна кнопка повтора").toBe(1);
    await expect(audioButton, "аудио-фронт: кнопка видима").toBeVisible();
    expect(state.text, "аудио-фронт прячет японское слово").not.toMatch(
      japanese,
    );
  }
});

Then("фронт тренировки показывает перевод", async ({ page }) => {
  const front = page.getByTestId("acquaintance-training-front");
  await front.waitFor({ state: "visible", timeout: 10_000 });
  const text = (await front.textContent()) ?? "";
  expect(
    text,
    "фронт рус→яп показывает перевод — без японских символов",
  ).not.toMatch(/[\u3040-\u30ff\u4e00-\u9faf]/);
});

Then("отображается страница урока с карточкой", async ({ page }) => {
  const lessonPage = new LessonPage(page);
  await expect(lessonPage.lessonPage).toBeVisible({ timeout: 15_000 });
  // Новый юзер начинает урок с руки знакомства — её слайд и есть карточка.
  const handVisible = await page
    .getByTestId("acquaintance-view")
    .waitFor({ state: "visible", timeout: 15_000 })
    .then(() => true)
    .catch(() => false);
  if (handVisible) return;
  await expect(lessonPage.lessonError).not.toBeVisible({ timeout: 15_000 });
  await expect(lessonPage.lessonLoading).toBeHidden({ timeout: 30_000 });
  await expect(lessonPage.lessonContent).toBeVisible({ timeout: 15_000 });
});

When("пользователь проходит руку знакомства", async ({ page }) => {
  const handSeen = await completeAcquaintanceHandIfPresent(page);
  expect(handSeen, "рука знакомства должна быть показана").toBe(true);
});

When("пользователь проходит показ руки знакомства", async ({ page }) => {
  const view = page.getByTestId("acquaintance-view");
  await expect(view).toBeVisible({ timeout: 15_000 });
  await runAcquaintancePresentation(page);
});

When("нажимает кнопку показа ответа тренировки", async ({ page }) => {
  const reveal = page.getByTestId("acquaintance-reveal-btn");
  const ready = await reveal
    .waitFor({ state: "visible", timeout: 20_000 })
    .then(() => true)
    .catch(() => false);
  if (!ready) {
    const trainingCount = await page
      .getByTestId("acquaintance-training")
      .count();
    const answerCount = await page
      .getByTestId("acquaintance-training-answer")
      .count();
    throw new Error(
      `reveal-btn not shown in 20s: training=${trainingCount}, answer=${answerCount}`,
    );
  }
  await reveal.click({ timeout: 5_000 });
});

Then("отображаются кнопки оценки тренировки", async ({ page }) => {
  await expect(page.getByTestId("acquaintance-rating-dont-know")).toBeVisible();
  await expect(page.getByTestId("acquaintance-rating-remember")).toBeVisible();
});

Then("подписи кнопок оценки не обрезаются", async ({ page }) => {
  const labels = await page
    .getByTestId(/acquaintance-rating-/)
    .locator(".btn-text")
    .evaluateAll((nodes) =>
      nodes.map((node) => ({
        text: node.textContent?.trim() ?? "",
        clipped: node.scrollWidth > node.clientWidth + 1,
      })),
    );
  expect(labels, "кнопки оценки должны содержать подписи").not.toHaveLength(0);
  expect(
    labels.filter((label) => label.clipped),
    `подписи не должны обрезаться: ${JSON.stringify(labels)}`,
  ).toEqual([]);
});

Given("в карточке слова длинное японское слово", async ({ page }) => {
  // Rewrite the seeded Vocabulary card before the lesson builds its hand:
  // a one-character word can never wrap, so it cannot falsify kinsoku.
  const stored = await readStoredUser(page);
  const user = JSON.parse(stored.value) as {
    knowledge_set?: {
      study_cards?: Record<
        string,
        { card?: Record<string, { word?: { text?: string } }> }
      >;
    };
  };
  const cards = Object.values(user.knowledge_set?.study_cards ?? {});
  const card = cards.find((entry) => entry.card?.Vocabulary?.word);
  if (!card) throw new Error("seeded vocabulary card is missing");
  card.card!.Vocabulary!.word!.text = "国際オリンピック委員会";
  await writeStoredUser(page, stored.key, JSON.stringify(user));
  await page.reload({ waitUntil: "domcontentloaded" });
});

Then("крупное слово переносится по правилам kinsoku", async ({ page }) => {
  const slide = page.getByTestId("acquaintance-word-slide");
  const next = page.getByTestId("acquaintance-next-btn");
  for (let i = 0; i < 12; i++) {
    if (await slide.isVisible().catch(() => false)) break;
    await next.click({ timeout: 2_000 }).catch(() => undefined);
    // Bounded wait for the re-render instead of a fixed sleep.
    await slide
      .waitFor({ state: "visible", timeout: 700 })
      .then(() => true)
      .catch(() => false);
  }
  await expect(slide, "сценарий должен дойти до слайда слова").toBeVisible({
    timeout: 10_000,
  });

  const word = slide.locator(".word-presentation").first();
  // <rp> parentheses carry furigana; strip them before matching the surface.
  const surface = (await word.textContent())?.replace(/\([^)]*\)/g, "") ?? "";
  expect(
    surface.includes("国際オリンピック委員会"),
    `ожидалось длинное слово, получено "${surface}"`,
  ).toBe(true);

  const geometry = await measureWordLines(word);
  expect(
    geometry.lines.length,
    "слово должно реально переноситься",
  ).toBeGreaterThan(1);
  for (const line of geometry.lines) {
    expect(
      SMALL_KANA.test(line.first),
      `строка начинается с "${line.first}"`,
    ).toBe(false);
    expect(line.left).toBeGreaterThanOrEqual(geometry.container.left - 2);
    expect(line.right).toBeLessThanOrEqual(geometry.container.right + 2);
  }
});

Then("отображается рука знакомства с карточкой", async ({ page }) => {
  await expect(page.getByTestId("acquaintance-view")).toBeVisible({
    timeout: 15_000,
  });
  await expect(page.getByTestId("acquaintance-phase-tag")).toContainText(
    /ACQUAINTANCE|ЗНАКОМСТВО/i,
  );
});

Then("полоса руки находится в хедере урока", async ({ page }) => {
  // Полоса занимает слот LessonProgress в общем хедере (header.rs):
  // прогресс не съедает полезную высоту карточки знакомства.
  const header = page.getByTestId("lesson-header");
  await expect(header).toBeVisible({ timeout: 15_000 });
  await expect(header.getByTestId("acquaintance-strip")).toBeVisible();
});

Then("отображается полоса прогресса руки", async ({ page }) => {
  await expect(page.getByTestId("acquaintance-strip")).toBeVisible({
    timeout: 15_000,
  });
});

When("оценивает каждую карточку как Good", async ({ page }) => {
  const lessonPage = new LessonPage(page);
  // Новые карты идут через руку знакомства (acquaintance): проходим её
  // честно (показ → тренировка до критерия → переходный экран), после
  // чего добиваем классический урок рейтингом Good. Ревью карт руки
  // назначены на завтра — сразу после перехода урок обычно пуст.
  // Bounded wait (не мгновенный снапшот): рука может смонтироваться
  // позже проверки — иначе шаг молча ушёл бы в классическую ветку.
  if (await awaitHandVisible(page, 5_000)) {
    await runAcquaintancePresentation(page);
    await completeTrainingUntilCriterion(page);
    // Completed-экран монтируется ПОСЛЕ завершения персистенции руки
    // (фикс #462: сейв до stage=Completed) — кнопка «К повторению»
    // существует только у зафиксированного состояния, полная
    // перезагрузка следующим шагом уже не может обогнать запись.
    // При пустом ревью переходного экрана нет: рука закрывает урок
    // сразу экраном завершения — кнопки «К повторению» тоже нет.
    const toReviews = page.getByTestId("acquaintance-to-reviews-btn");
    if (await toReviews.isVisible().catch(() => false)) {
      await toReviews.click({ timeout: 5_000 });
    }
  }
  if (await lessonPage.lessonContent.isVisible().catch(() => false)) {
    await completeLessonFlexible(lessonPage, page);
  }
});

When("нажимает кнопку возврата с урока", async ({ page }) => {
  const lessonPage = new LessonPage(page);
  await lessonPage.clickBack();
});

When("нажимает кнопку звука", async ({ page }) => {
  const lessonPage = new LessonPage(page);
  await lessonPage.toggleMute();
});

Then("звук переключён", async ({ page }) => {
  const lessonPage = new LessonPage(page);
  await expect(lessonPage.muteButton).toHaveAttribute("data-muted", "true");
});

When("пользователь устанавливает размер экрана планшета", async ({ page }) => {
  await page.setViewportSize({ width: 820, height: 1180 });
});

Then("содержимое урока занимает полную высоту", async ({ page }) => {
  const lessonPage = new LessonPage(page);
  await expect(lessonPage.lessonPage).toBeVisible({ timeout: 15_000 });
  await expect(lessonPage.lessonLoading).toBeHidden({ timeout: 30_000 });
  // Для нового юзера урок — это рука знакомства: слайд + панель действий.
  const handVisible = await page
    .getByTestId("acquaintance-view")
    .waitFor({ state: "visible", timeout: 15_000 })
    .then(() => true)
    .catch(() => false);
  if (handVisible) {
    const hand = page.getByTestId("acquaintance-view");
    const handHeight = await hand.evaluate(
      (el) => (el as HTMLElement).clientHeight,
    );
    expect(handHeight).toBeGreaterThan(500);
    return;
  }
  await expect(lessonPage.lessonContent).toBeVisible({ timeout: 15_000 });
  const height = await lessonPage.lessonContent.evaluate(
    (el) => (el as HTMLElement).clientHeight,
  );
  expect(height).toBeGreaterThan(700);
});

When(
  "пользователь отмечает текущую карту руки известной",
  async ({ page, acqKnownCard }) => {
    const slide = page.getByTestId("acquaintance-slide");
    await slide.waitFor({ state: "visible", timeout: 15_000 });
    acqKnownCard.value = (await slide.getAttribute("data-card-id")) ?? null;
    await page.getByTestId("acquaintance-know-btn").click({ timeout: 5_000 });
    await page
      .getByTestId("acquaintance-know-confirm-confirm")
      .click({ timeout: 5_000 });
    await page
      .getByTestId("acquaintance-know-confirm")
      .waitFor({ state: "hidden", timeout: 15_000 })
      .catch(() => null);
  },
);

Then(
  "рука не уменьшается и показывается новая карта",
  async ({ page, acqKnownCard }) => {
    const slide = page.getByTestId("acquaintance-slide");
    await slide.waitFor({ state: "visible", timeout: 15_000 });
    // Замена асинхронна (mark-known → пул → слайды): ждём, пока слот
    // займёт новая карта — рендер мог не успеть за скрытием модалки.
    await expect
      .poll(async () => (await slide.getAttribute("data-card-id")) ?? "", {
        timeout: 15_000,
        intervals: [100, 200, 400],
      })
      .not.toBe(acqKnownCard.value ?? "");
    const aria = await page
      .getByTestId("acquaintance-strip")
      .getAttribute("aria-label");
    expect(aria, `рука не уменьшилась, aria: ${aria}`).toContain("1/");
    // Пул больше HAND_MAX_SIZE, а компаньоны и замена сохраняют размер руки:
    // знаменатель aria-label после замены ровно 7, не «не меньше 7».
    expect(
      Number((aria ?? "0/0").split("/")[1]),
      `рука после замены: HAND_MAX_SIZE, aria: ${aria}`,
    ).toBe(7);
  },
);

Then("отображается экран перехода к повторению", async ({ page }) => {
  await expect(page.getByTestId("acquaintance-completed")).toBeVisible({
    timeout: 15_000,
  });
  await expect(page.getByTestId("acquaintance-to-reviews-btn")).toBeVisible();
});

// Пустое ревью после руки: урок завершается сразу экраном завершения
// («Следующий урок» / «На главную»), без переходного экрана руки.
Then("отображается экран завершения урока", async ({ page }) => {
  const lessonPage = new LessonPage(page);
  await expect(lessonPage.completeScreen).toBeVisible({ timeout: 15_000 });
});

When("пользователь продолжает к повторению", async ({ page }) => {
  await page
    .getByTestId("acquaintance-to-reviews-btn")
    .click({ timeout: 5_000 });
});

// --- Полный круг руки (миграция acquaintance_flow.spec.ts, S7) ---

// Тренировка до полного критерия — contrast с fast-path «Уже знаю»
// из шага «проходит руку знакомства»: честная ротация каждой карты.
When(
  "пользователь отвечает в тренировке до полного критерия",
  async ({ page }) => {
    await completeTrainingUntilCriterion(page);
  },
);

// После перехода к повторению у свежего юзера ревью-карт нет —
// открывается обычный урок либо его штатное пустое состояние.
Then(
  "отображается содержимое урока или пустое состояние урока",
  async ({ page }) => {
    const lessonPage = new LessonPage(page);
    await expect(
      lessonPage.lessonContent.or(lessonPage.lessonEmptyState),
    ).toBeVisible({ timeout: 15_000 });
    await expect(page.getByTestId("acquaintance-view")).not.toBeVisible();
  },
);

// Отмена подтверждения «Уже знаю»: модалка закрывается без побочных
// действий — карта не выбывает из руки и не заменяется. Видимость
// модалки ассертится отдельным Then (When = action, Then = assertion).
When(
  "пользователь нажимает «Уже знаю» в показе",
  async ({ page, acqKnownCard }) => {
    const slide = page.getByTestId("acquaintance-slide");
    await slide.waitFor({ state: "visible", timeout: 15_000 });
    acqKnownCard.value = (await slide.getAttribute("data-card-id")) ?? null;
    await page.getByTestId("acquaintance-know-btn").click({ timeout: 5_000 });
  },
);

Then("отображается подтверждение «Уже знаю»", async ({ page }) => {
  await expect(page.getByTestId("acquaintance-know-confirm")).toBeVisible();
});

When("пользователь отменяет подтверждение «Уже знаю»", async ({ page }) => {
  await page
    .getByTestId("acquaintance-know-confirm-cancel")
    .click({ timeout: 5_000 });
});

Then(
  "модалка закрыта и карта остаётся в руке",
  async ({ page, acqKnownCard }) => {
    await expect(
      page.getByTestId("acquaintance-know-confirm"),
    ).not.toBeVisible();
    const slide = page.getByTestId("acquaintance-slide");
    await expect(slide).toBeVisible();
    // Усиление сверх исходного спека: отменённое «Уже знаю» не должно
    // даже менять слот слайда — это та же карта, что была до клика.
    await expect
      .poll(async () => (await slide.getAttribute("data-card-id")) ?? "", {
        timeout: 5_000,
        intervals: [100, 200, 400],
      })
      .toBe(acqKnownCard.value ?? "");
    await expect(page.getByTestId("acquaintance-view")).toBeVisible();
  },
);

// --- Клавиатура: Пробел на экране перехода продолжает к повторению
// (тот же хендл, что у кнопки — acquaintance_view.rs §8.3) ---

When("нажимает клавишу Пробел", async ({ page }) => {
  await page.keyboard.press(" ");
});

// --- Клавиатура в тренировке: Space до раскрытия = «Показать ответ» на
// любом фронте — текстовом и аудио (единый паттерн урока,
// acquaintance_keyboard.rs). Повтор аудио на аудио-фронте — Enter. ---

When("нажимает клавишу Пробел в тренировке", async ({ page }) => {
  await expect(page.getByTestId("acquaintance-training")).toBeVisible({
    timeout: 10_000,
  });
  await page.keyboard.press(" ");
});

// --- Клавиатура в тренировке: Пробел до раскрытия = «Показать ответ»
// (acquaintance_keyboard.rs: Training + Space → Reveal). ---

Then("отображается ответ тренировки", async ({ page }) => {
  await expect(page.getByTestId("acquaintance-training-answer")).toBeVisible({
    timeout: 5_000,
  });
});

Then(
  "последняя карта круга не открывает следующий",
  async ({ acqTrainingLog }) => {
    const all = [...acqTrainingLog];
    const cards = Array.from(new Set(all));
    const size = cards.length;
    expect(size).toBeGreaterThan(1);
    // Стыки кругов: последняя позиция круга N и первая круга N+1.
    for (let seam = size; seam + 1 < all.length; seam += size) {
      expect(
        all[seam] !== all[seam + 1],
        `стык после позиции ${seam + 1}: карта не должна идти дважды подряд`,
      ).toBe(true);
    }
  },
);

When(
  "пользователь отвечает в тренировке «Помню» только по первой карте до закрытия",
  async ({ page, acqTargetCard }) => {
    const training = page.getByTestId("acquaintance-training");
    await training.waitFor({ state: "visible", timeout: 10_000 });
    acqTargetCard.value = (await training.getAttribute("data-card-id")) ?? null;
    // На целевой карте — «Помню», на остальных — «Не помню»: соседи
    // не должны закрыть Forward, иначе смена подфазы сбросит шкалы и
    // полоса потеряет закрытую карту ещё до ассерта.
    for (let i = 0; i < 40; i++) {
      const current = (await training.getAttribute("data-card-id")) ?? "";
      const recorded =
        current === acqTargetCard.value
          ? await answerTrainingRemember(page)
          : await answerTrainingForgot(page);
      expect(recorded, `ответ №${i + 1} не записался`).toBe(true);
      const closed = Number(
        (await page
          .getByTestId("acquaintance-strip")
          .getAttribute("aria-valuenow")) ?? "0",
      );
      if (closed >= 1) return;
    }
    throw new Error("первая карта не закрыла критерий за 40 ответов");
  },
);

Then("полоса руки показывает одну закрытую карту", async ({ page }) => {
  // aria-valuenow считает ячейки с заполнением текущей подфазы >= 3 —
  // ровно условие заморозки/переоткрытия карты.
  await expect
    .poll(
      async () =>
        Number(
          (await page
            .getByTestId("acquaintance-strip")
            .getAttribute("aria-valuenow")) ?? "-1",
        ),
      { timeout: 15_000, intervals: [100, 200, 400] },
    )
    .toBe(1);
});

When(
  "пользователь отвечает в тренировке «Не помню» по закрытой карте",
  async ({ page, acqTargetCard }) => {
    const training = page.getByTestId("acquaintance-training");
    // Отвечаем «Не помню», пока круг не доходит до закрытой карты:
    // у остальных карт шкалы уже в нуле, ответ их не меняет.
    for (let i = 0; i < 20; i++) {
      const current = (await training.getAttribute("data-card-id")) ?? "";
      const recorded = await answerTrainingForgot(page);
      expect(recorded, `ответ №${i + 1} не записался`).toBe(true);
      if (current === acqTargetCard.value) return;
    }
    throw new Error("закрытая карта не встретилась в круге за 20 ответов");
  },
);

Then("полоса руки не показывает закрытых карт", async ({ page }) => {
  await expect
    .poll(
      async () =>
        Number(
          (await page
            .getByTestId("acquaintance-strip")
            .getAttribute("aria-valuenow")) ?? "-1",
        ),
      { timeout: 15_000, intervals: [100, 200, 400] },
    )
    .toBe(0);
});
