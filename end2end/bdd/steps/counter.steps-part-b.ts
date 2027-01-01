// Part of `counter.steps.ts`, extracted without behavior change (uwuwu#3493).
import { expect } from "@playwright/test";
import { When, Then, Given } from "../fixtures";
import { awaitHandVisible } from "../../helpers/lesson";
import {
  countReviewedCounterBindings,
  readPersistedUser,
  reviewedCounterBindingNumbers,
} from "../../helpers/indexeddb";

Then(
  "в показе руки знакомства нет слайда счётного суффикса",
  async ({ page }) => {
    await awaitHandVisible(page);
    const counterSlide = page.getByTestId("acquaintance-counter-slide");
    const nextBtn = page.getByTestId("acquaintance-next-btn");
    // Проходим показ до конца: контр-слайда не должно встретиться ни на одном
    // слайде (пул маленький — 1–2 слова, показ короткий).
    for (let i = 0; i < 20; i++) {
      expect(
        await counterSlide.isVisible().catch(() => false),
        "counter slide must not appear for prose words",
      ).toBe(false);
      await nextBtn.click({ timeout: 3_000 }).catch(() => null);
      const training = await page
        .getByTestId("acquaintance-training")
        .waitFor({ state: "visible", timeout: 500 })
        .then(() => true)
        .catch(() => false);
      if (training) break;
    }
    expect(await counterSlide.isVisible().catch(() => false)).toBe(false);
  },
);

When(
  "пользователь жмёт {string} отвечая {string}",
  async ({ page }, key: string, _answer: string) => {
    // Рейтинг — ТОЛЬКО хоткей: у слота своя клавиатура, клики по кнопкам
    // здесь не нужны (нет интерференции с общим обработчиком урока).
    // Самодостаточность: дождаться слота (WASM-гидрация может длиться
    // секунды), затем если ответ не раскрыт — сначала пробел.
    await page
      .getByTestId("counter-bindings-card")
      .waitFor({ timeout: 30_000 });
    const front = page.getByTestId("counter-binding-front");
    if (await front.isVisible({ timeout: 5_000 }).catch(() => false)) {
      await page.keyboard.press(" ");
      await page
        .getByTestId("counter-binding-answer")
        .waitFor({ timeout: 10_000 });
    }
    // Пачка — одна карта общего счётчика (uwuwu#2995), поэтому переход
    // к следующей связке виден по лицевой стороне: цифра меняется.
    const frontText = page.getByTestId("counter-binding-front");
    const before = await frontText
      .textContent({ timeout: 2_000 })
      .catch(() => null);
    // Сколько связок уже несут память — база для ожидания записи ниже.
    const reviewedBefore = countReviewedCounterBindings(
      await readPersistedUser(page).catch(() => null),
    );
    await page.keyboard.press(key);
    // Пачка переходит локально мгновенно, а запись оценки асинхронна
    // (spawn_local → save): дожидаемся перехода по лицевой стороне и
    // флеша сохранения, иначе быстрый goto перезахода проигрывает запись.
    // Последняя связка пачки замораживается: лицевая сторона скрывается
    // (остаётся ответ), слот завершается.
    if (before === null) {
      return;
    }
    await expect
      .poll(
        async () =>
          await frontText.textContent({ timeout: 2_000 }).catch(() => null),
        { timeout: 10_000 },
      )
      .not.toBe(before);
    // Флеш сохранения: оценка связки уходит в локальное хранилище
    // асинхронно (spawn_local → save), а следующий шаг перезаходит в урок
    // (полная перезагрузка). Ждём СОСТОЯНИЕ хранилища: у отвеченной
    // связки появляется память (у новой связки её не было). Семантическая
    // память карты тут не показатель — рейтинг связки её не трогает.
    await expect
      .poll(
        async () =>
          countReviewedCounterBindings(
            await readPersistedUser(page).catch(() => null),
          ),
        // The store row is read as a whole — poll it twice a second,
        // not ten times.
        { timeout: 15_000, intervals: [500] },
      )
      .toBeGreaterThan(reviewedBefore);
  },
);
