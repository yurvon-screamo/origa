// Part of `counter.steps.ts`, extracted without behavior change (uwuwu#3493).
import { When, Then, Given } from "../fixtures";
import { getAppBaseUrl } from "../../config";

When("пользователь перезаходит в урок", async ({ page }) => {
  await page.goto(`${getAppBaseUrl()}/lesson`);
});

When("пользователь жмёт пробел для ответа первой связки", async ({ page }) => {
  await page.getByTestId("counter-bindings-card").waitFor({ timeout: 30_000 });
  await page.keyboard.press(" ");
  await page.getByTestId("counter-binding-answer").waitFor({ timeout: 10_000 });
});
