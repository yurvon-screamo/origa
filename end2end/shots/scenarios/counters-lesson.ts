import { expect } from "@playwright/test";
import type { Page } from "@playwright/test";

import { descriptors } from "../inventory.generated.ts";
import type { ShotScenario } from "../scenario.ts";
import { ADVANCES, REVEALS, advanceStep, settledKind } from "./review-body.ts";
import { waitForSyncToastToDisappear } from "./simple-page.ts";

/** Ratings first, Good ahead of Again (the shared list clicks Again). */
const ADVANCES_GOOD_FIRST = ["lesson-rating-btn-good", ...ADVANCES];

/** Steps of one lesson: two due slots, a four-binding pack and any
 * companions the builder attaches stay far below this ceiling. */
const MAX_STEPS = 60;

async function textOf(page: Page, testId: string): Promise<string> {
  return (
    (await page.getByTestId(testId).textContent({ timeout: 15_000 })) ?? ""
  );
}

function firstInt(text: string): number {
  const match = text.match(/-?\d+/);
  if (!match) throw new Error(`no number in: ${text}`);
  return Number.parseInt(match[0], 10);
}

/**
 * The total of a progress label. Plain form is «done/total»; the split
 * form with a phrase tail is «core_done/core + phrase_done/phrase_total»
 * (lesson_progress.rs), whose last integer is only the phrase section —
 * the total is the sum of both denominators.
 */
export function progressTotal(text: string): number {
  const ints = (text.match(/\d+/g) ?? []).map((n) => Number.parseInt(n, 10));
  if (ints.length === 2) return ints[1];
  if (ints.length === 4) return ints[1] + ints[3];
  throw new Error(`progress label has no readable total: ${text}`);
}

/**
 * The four counters of uwuwu#2487 on one seeded lesson: home debt
 * before, the lesson progress bar, the completion «Пройдено» and home
 * debt + «Изучали сегодня» after. The preset deals exactly two due
 * cards — a word and a counter pack — so every figure is known:
 * debt 2 → 0, studied today gains both cards, and «Пройдено» equals
 * the bar total (the pack counts per binding, not as one slot).
 */
export const countersLessonScenario: ShotScenario = {
  ...descriptors["counters-lesson"],
  async run({ page }, sink) {
    // Home before: the debt widget must read exactly the seeded pair.
    const dueBefore = page.getByTestId("home-today-overview-due-count");
    await dueBefore.waitFor({ state: "visible", timeout: 120_000 });
    expect(
      firstInt((await dueBefore.textContent()) ?? ""),
      "home debt before the lesson is the seeded word + counter",
    ).toBe(2);
    // The sync toast overlaps the studied-today caption on mobile —
    // frame only after it leaves (examiner text-overlap, shard 1).
    await waitForSyncToastToDisappear(page);
    // Identity (в) is measured live: the preset stamps the pair with
    // yesterday, so neither seeded card is in studied-today before
    // the lesson — their post-lesson presence below is the increment.
    const studiedBefore = page.getByTestId("home-recent-study");
    await studiedBefore.waitFor({ state: "visible", timeout: 120_000 });
    const studiedBeforeText = (await studiedBefore.textContent()) ?? "";
    expect(
      studiedBeforeText,
      "the due word is not studied today yet",
    ).not.toContain("猫");
    expect(
      studiedBeforeText,
      "the due counter is not studied today yet",
    ).not.toContain("本");
    await page.waitForTimeout(700);
    await sink.shot("home-before", {
      marker: "home-today-overview-due-count",
    });

    // The lesson: reveal + advance every slot (cards and pack bindings)
    // until the completion screen replaces the progress bar.
    await page.goto("/lesson");
    await page
      .getByTestId("lesson-page")
      .waitFor({ state: "visible", timeout: 90_000 });
    await page
      .locator("#origa-boot-splash")
      .waitFor({ state: "detached", timeout: 180_000 })
      .catch(() => undefined);

    let lastProgress = "";
    for (let step = 1; step <= MAX_STEPS; step += 1) {
      const complete = await page
        .getByTestId("lesson-complete-screen")
        .isVisible()
        .catch(() => false);
      if (complete) break;
      const progress = page.getByTestId("lesson-progress-text");
      if (await progress.isVisible().catch(() => false)) {
        lastProgress = (await progress.textContent().catch(() => "")) ?? "";
      }
      const kind = await settledKind(page);
      console.log(`[shots] counters-lesson step ${step}: kind ${kind}`);
      const advanced = await advanceStep(
        page,
        step,
        { reveals: REVEALS, advances: ADVANCES_GOOD_FIRST },
        3_000,
      );
      if (advanced === "stop") {
        const done = await page
          .getByTestId("lesson-complete-screen")
          .isVisible()
          .catch(() => false);
        if (!done) {
          throw new Error(
            `counters-lesson: the walk stopped at step ${step} (kind ${kind})`,
          );
        }
        break;
      }
    }
    await page
      .getByTestId("lesson-complete-screen")
      .waitFor({ state: "visible", timeout: 30_000 });
    await page.waitForTimeout(700);
    await sink.shot("lesson-complete", { marker: "lesson-complete-screen" });

    // Bar total vs «Пройдено»: one lesson, one number (uwuwu#2487).
    const passed = firstInt(await textOf(page, "lesson-complete-stats"));
    expect(
      passed,
      `«Пройдено» (${passed}) must equal the final bar total from "${lastProgress}"`,
    ).toBe(progressTotal(lastProgress));

    // Home after: both cards were studied today, the debt is gone.
    await page.getByTestId("lesson-home-btn").click();
    const studied = page.getByTestId("home-recent-study");
    await studied.waitFor({ state: "visible", timeout: 120_000 });
    const studiedText = (await studied.textContent()) ?? "";
    expect(studiedText, "the due word lands in studied today").toContain("猫");
    expect(
      studiedText,
      "the rated counter pack lands in studied today",
    ).toContain("本");
    // The docstring's debt claim, asserted: after the lesson the due
    // badge is gone (or reads zero), never the pre-lesson 2.
    const dueAfter = page.getByTestId("home-today-overview-due-count");
    await expect
      .poll(
        async () => {
          if (!(await dueAfter.isVisible().catch(() => false))) return 0;
          return firstInt((await dueAfter.textContent()) ?? "0");
        },
        { timeout: 30_000 },
      )
      .toBe(0);
    // The widget container is taller than the viewport and sits below
    // the fold — frame its caption line instead (the same widget, the
    // marker settles in view after the scroll).
    await page
      .getByTestId("home-studied-today-caption")
      .scrollIntoViewIfNeeded();
    await waitForSyncToastToDisappear(page);
    await page.waitForTimeout(700);
    await sink.shot("home-after", {
      marker: "home-studied-today-caption",
    });
  },
};
