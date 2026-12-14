import { expect } from "@playwright/test";
import { When, Then } from "../fixtures";
import { HomePage, LoginPage } from "../../pages";
import { expectCustomFont } from "../../helpers/font_probe";

// EN-копия для точечных проверок локали (locales/en.json: login.subtitle,
// home.words/home.phrases). Текст здесь — сам объект проверки, поэтому
// допустим текстовый ассерт вместо data-testid.
const EN_LOGIN_SUBTITLE = /study japanese/i;

When("переключает язык интерфейса на английский", async ({ page }) => {
  const loginPage = new LoginPage(page);
  await loginPage.englishToggle.waitFor({ state: "visible", timeout: 10_000 });
  await loginPage.englishToggle.click();
});

Then("подзаголовок страницы входа на английском", async ({ page }) => {
  const loginPage = new LoginPage(page);
  await expect(loginPage.subtitle).toHaveText(EN_LOGIN_SUBTITLE, {
    timeout: 10_000,
  });
});

// EN positive of the font probe map (uwuwu#2118): the declared stack alone
// proves nothing — the subtitle must be painted by the loaded Noto Sans.
Then("подзаголовок входа отрисован Noto Sans", async ({ page }) => {
  await expectCustomFont(page, '[data-testid="login-subtitle"]', "Noto Sans");
});

Then("боковая навигация на английском", async ({ page }) => {
  const homePage = new HomePage(page);
  await expect(homePage.sidebar).toBeVisible({ timeout: 30_000 });
  await expect(homePage.sidebar).toContainText("Words");
});
