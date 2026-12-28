import { expect } from "@playwright/test";
import { Given, When, Then } from "../fixtures";
import { WordsPage } from "../../pages";

// uwuwu#3225: the Whisper fallback of the record session (web, Linux,
// Windows). The microphone is a WebAudio stream, so no device and no
// permission prompt are needed; a two-second capture is shorter than one
// chunk and nothing reaches Whisper.

Given("включён синтетический микрофон", async ({ page }) => {
  await page.addInitScript(() => {
    // The property shadows the prototype method.
    Object.defineProperty(navigator.mediaDevices, "getUserMedia", {
      configurable: true,
      value: async () => {
        const context = new AudioContext();
        await context.resume().catch(() => undefined);
        return context.createMediaStreamDestination().stream;
      },
    });
  });
});

When("пользователь останавливает запись", async ({ page }) => {
  const wordsPage = new WordsPage(page);
  await expect(wordsPage.recordStopBtn).toBeVisible({ timeout: 10_000 });
  await page.waitForTimeout(2_000);
  await wordsPage.recordStopBtn.click();
});

Then("панель записи вернулась к кнопке записи", async ({ page }) => {
  const wordsPage = new WordsPage(page);
  await expect(wordsPage.recordBtn).toBeVisible({ timeout: 15_000 });
  await expect(wordsPage.recordStopBtn).toHaveCount(0);
});
