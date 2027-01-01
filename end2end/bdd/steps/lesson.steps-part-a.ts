// Part of `lesson.steps.ts`, extracted without behavior change (uwuwu#3493).
import { expect, type Page } from "@playwright/test";
import { Given, When, Then } from "../fixtures";
import { measureWordLines, SMALL_KANA } from "../../helpers/kinsoku.ts";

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
