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
import { expectCenteredInLessonCard } from "../../helpers/lesson-centering.ts";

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
  await rewriteSeededWord(page, "国際オリンピック委員会");
});

Given("в карточке слова однотокенное длинное слово", async ({ page }) => {
  // The tester fail word (uwuwu#3104): one token, so no wrap opportunity
  // at display size — only the stepped-down headline keeps it on the card.
  await rewriteSeededWord(page, "朝鮮民主主義人民共和国");
});

/** Rewrite the seeded Vocabulary card before the lesson builds its hand:
 *  a one-character word can never wrap, so it cannot falsify kinsoku. */
async function rewriteSeededWord(page: Page, text: string) {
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
  card.card!.Vocabulary!.word!.text = text;
  await writeStoredUser(page, stored.key, JSON.stringify(user));
  await page.reload({ waitUntil: "domcontentloaded" });
}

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
  // uwuwu#3104: below the `sm` breakpoint (640px, the Tailwind default the
  // headline size classes key on) a long word shrinks to fit one line — the
  // tester fail on 朝鮮民主主義人民共和国, whose ruby cannot wrap at
  // display size. From `sm` up the display size stays and the word MUST
  // wrap between tokens (the original pin). Inside-the-card and kinsoku
  // checks hold for every width.
  const viewportWidth = page.viewportSize()?.width ?? 0;
  expect(
    geometry.lines.length,
    viewportWidth < 640
      ? "у слова должна быть хотя бы одна строка"
      : "на широком экране длинное слово должно переноситься",
  ).toBeGreaterThanOrEqual(viewportWidth < 640 ? 1 : 2);
  for (const line of geometry.lines) {
    expect(
      SMALL_KANA.test(line.first),
      `строка начинается с "${line.first}"`,
    ).toBe(false);
    expect(line.left).toBeGreaterThanOrEqual(geometry.container.left - 2);
    expect(line.right).toBeLessThanOrEqual(geometry.container.right + 2);
  }
});

Then("однотокенное слово целиком внутри карточки", async ({ page }) => {
  const slide = page.getByTestId("acquaintance-word-slide");
  const next = page.getByTestId("acquaintance-next-btn");
  for (let i = 0; i < 12; i++) {
    if (await slide.isVisible().catch(() => false)) break;
    await next.click({ timeout: 2_000 }).catch(() => undefined);
    await slide
      .waitFor({ state: "visible", timeout: 700 })
      .then(() => true)
      .catch(() => false);
  }
  await expect(slide, "сценарий должен дойти до слайда слова").toBeVisible({
    timeout: 10_000,
  });

  const word = slide.locator(".word-presentation").first();
  const surface = (await word.textContent())?.replace(/\([^)]*\)/g, "") ?? "";
  expect(
    surface.includes("朝鮮民主主義人民共和国"),
    `ожидалось однотокенное слово, получено "${surface}"`,
  ).toBe(true);

  const geometry = await measureWordLines(word);
  expect(
    geometry.lines.length,
    "у слова должна быть хотя бы одна строка",
  ).toBeGreaterThanOrEqual(1);
  for (const line of geometry.lines) {
    expect(line.left).toBeGreaterThanOrEqual(geometry.container.left - 2);
    expect(
      line.right,
      `строка "${line.first}" не должна выходить за правый край карточки`,
    ).toBeLessThanOrEqual(geometry.container.right + 2);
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

// Short-state centering guard (uwuwu#2262) — see expectCenteredInLessonCard.
Then(
  "экран завершения урока центрирован в карточке урока",
  async ({ page }) => {
    await expectCenteredInLessonCard(page, "lesson-complete-screen");
  },
);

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

// --- uwuwu#3349 (US-1): минус один успех вместо сброса. Целевая карта
// берётся из текущего слайда тренировки; соседи на этих шагах не нужны,
// круг отвечает по карте, когда она снова на экране. ---

When(
  "пользователь отвечает в тренировке «Помню» по первой карте два раза",
  async ({ page, acqTargetCard }) => {
    const training = page.getByTestId("acquaintance-training");
    await training.waitFor({ state: "visible", timeout: 10_000 });
    acqTargetCard.value = (await training.getAttribute("data-card-id")) ?? null;
    for (let answered = 0; answered < 2; ) {
      const current = (await training.getAttribute("data-card-id")) ?? "";
      if (current !== acqTargetCard.value) {
        // Чужая карта: «Не помню» с нуля не меняет её шкалу.
        expect(await answerTrainingForgot(page)).toBe(true);
        continue;
      }
      const recorded = await answerTrainingRemember(page);
      expect(recorded, "ответ «Помню» по целевой карте не записался").toBe(
        true,
      );
      answered += 1;
      if (answered < 2) {
        await expect
          .poll(
            async () => (await training.getAttribute("data-card-id")) ?? "",
            {
              timeout: 10_000,
            },
          )
          .not.toBe(acqTargetCard.value ?? null);
      }
    }
  },
);

When(
  "пользователь отвечает в тренировке «Не помню» по первой карте",
  async ({ page, acqTargetCard }) => {
    const training = page.getByTestId("acquaintance-training");
    for (let i = 0; i < 20; i++) {
      const current = (await training.getAttribute("data-card-id")) ?? "";
      if (current === acqTargetCard.value) {
        expect(await answerTrainingForgot(page)).toBe(true);
        return;
      }
      // До целевой карты круг идёт по соседям: их шкалы в нуле.
      expect(await answerTrainingForgot(page)).toBe(true);
    }
    throw new Error("целевая карта не встретилась в круге за 20 ответов");
  },
);

Then("ровно одна ячейка полосы руки заполнена на треть", async ({ page }) => {
  // Заполнение ячейки — ширина внутренней плашки: 1 из 3 успехов ≈ 33 %.
  // Сброс в ноль (старое поведение) оставил бы все ячейки пустыми.
  await expect
    .poll(
      async () =>
        page.evaluate(() => {
          const cells = Array.from(
            document.querySelectorAll<HTMLElement>(
              '[data-testid="acquaintance-strip"] > div > div',
            ),
          );
          const widths = cells.map((cell) =>
            Number.parseFloat(cell.style.width ?? "0"),
          );
          return {
            total: widths.length,
            third: widths.filter((w) => w > 30 && w < 36).length,
            filled: widths.filter((w) => w >= 1).length,
          };
        }),
      { timeout: 15_000, intervals: [100, 200, 400] },
    )
    .toEqual({ total: expect.any(Number), third: 1, filled: 1 });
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
