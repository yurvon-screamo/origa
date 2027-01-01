// Part of `lesson.steps.ts`, extracted without behavior change (uwuwu#3493).
import { expect, type Page } from "@playwright/test";
import { Given, When, Then } from "../fixtures";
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

export async function rewriteSeededWord(page: Page, text: string) {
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
