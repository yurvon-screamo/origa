// Part of `measure-precache-storm.ts`, extracted without behavior change (uwuwu#3493).
import { expect, chromium, type CDPSession, type Page } from "@playwright/test";
import { getAppBaseUrl } from "../config";
import type { RequestRecord, Sample } from "./measure-precache-storm";

export const APP_BASE = getAppBaseUrl();

export function tally(records: RequestRecord[]): Sample["inWindow"] {
  const sum = { svg: 0, opus: 0, other: 0, bytes: 0 };
  for (const record of records) {
    sum[record.cls] += 1;
    sum.bytes += record.bytes;
  }
  return sum;
}

export async function playCards(page: Page, cards: number): Promise<void> {
  for (let i = 0; i < cards; i++) {
    const reveal = page.getByTestId("lesson-show-answer-btn");
    const option = page.getByTestId("quiz-option-0");
    const good = page.getByTestId("lesson-rating-btn-good");
    const next = page.getByTestId("lesson-card-next-btn");
    const deadline = Date.now() + 20_000;
    while (Date.now() < deadline) {
      if (await reveal.isVisible().catch(() => false)) {
        await reveal.click({ timeout: 3000 }).catch(() => {});
      } else if (await good.isVisible().catch(() => false)) {
        await good.click({ timeout: 3000 }).catch(() => {});
        break;
      } else if (await option.isVisible().catch(() => false)) {
        await option.click({ timeout: 3000 }).catch(() => {});
      } else if (await next.isVisible().catch(() => false)) {
        await next.click({ timeout: 3000 }).catch(() => {});
        break;
      }
      await page.waitForTimeout(200);
    }
  }
}
