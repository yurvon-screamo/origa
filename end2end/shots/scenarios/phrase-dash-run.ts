import type { Page } from "@playwright/test";

import { descriptors } from "../inventory.generated.ts";
import { pinnedLessonRoute, requiredPin } from "../pin.ts";
import type { ShotScenario } from "../scenario.ts";
import { waitForAppReady, waitForSyncToastToDisappear } from "./simple-page.ts";
import { ADVANCES } from "./review-body.ts";
import { walkPinnedHand } from "./lesson-view-walk.ts";

/** The sanitized question text of the prod phrase behind #914. */
const QUESTION_TEXT = "実は少し";

/** Dash runs are dirt from the CDN chunk; the question must be clean. */
const DASH_RUN = /[─―—]{2,}/u;

/** The phrase front of the pinned hand is the scenario's goal. */
const GOALS: ReadonlySet<string> = new Set(["phrase-question"]);

/** Good advances the word; the shared list would click Again and re-queue it. */
const WALK_ADVANCES = ["lesson-rating-btn-good", ...ADVANCES];

/**
 * Recognizes the phrase question front on the live lesson card.
 *
 * Both class selectors are deliberate: the question wrapper and the ruby
 * segments carry no test id in lesson_card_question.rs / furigana_hover.rs.
 *
 * A pinned hand that deals the PhraseListen view to the phrase is a rejected
 * candidate of the re-pin, on the same footing as the #1760 regression: the
 * seed decides the view, so the message names both.
 */
async function phraseQuestionSeen(page: Page): Promise<boolean> {
  await page
    .getByTestId("lesson-card-root")
    .waitFor({ state: "visible", timeout: 1_000 })
    .catch(() => false);

  const root = page.getByTestId("lesson-card-root");
  if (
    await page
      .getByTestId("phrase-audio-player")
      .isVisible()
      .catch(() => false)
  ) {
    throw new Error(
      "phrase-dash-run: the pinned hand dealt PhraseListen to the phrase instead of the question front (#1760) — re-pin (end2end/AGENTS.md, «Fixed lesson hands»)",
    );
  }

  // No test id on the question wrapper; the furigana ruby splits the text
  // with rt/rp nodes, so compare the base text without them.
  const question = root.locator(".lesson-question");
  if (!(await question.isVisible().catch(() => false))) return false;
  const baseText = await question.evaluate((element) => {
    const clone = element.cloneNode(true) as HTMLElement;
    clone.querySelectorAll("rt, rp").forEach((node) => node.remove());
    return (clone.textContent ?? "").trim();
  });
  if (baseText !== QUESTION_TEXT) return false;

  await question
    .locator(".furigana-ruby")
    .first()
    .waitFor({ state: "visible", timeout: 120_000 });
  const rootText = (await root.textContent()) ?? "";
  if (DASH_RUN.test(rootText)) {
    throw new Error(
      "phrase-dash-run: dirty dash run rendered on the lesson question",
    );
  }
  return await page.getByTestId("lesson-show-answer-btn").isVisible();
}

/**
 * The progress fills animate width/left over 0.5 s; a settled frame needs
 * their computed geometry to match the inline target, not a fixed timer.
 * The fills carry no test id in lesson_progress.rs.
 */
async function waitForProgressSettled(page: Page): Promise<void> {
  await page.waitForFunction(
    () => {
      const track = document.querySelector<HTMLElement>(
        ".progress-track-lesson",
      );
      if (!track) return false;
      const fills = Array.from(
        track.querySelectorAll<HTMLElement>(
          ".progress-fill-core, .progress-fill-phrase",
        ),
      );
      // clientWidth is the content box; the track has a 1 px border on each side.
      const trackWidth = track.clientWidth;
      return fills.every((fill) => {
        const style = getComputedStyle(fill);
        const targetWidth =
          ((parseFloat(fill.style.width) || 0) * trackWidth) / 100;
        if (Math.abs(parseFloat(style.width) - targetWidth) > 1) return false;
        if (!fill.style.left) return true;
        const targetLeft =
          ((parseFloat(fill.style.left) || 0) * trackWidth) / 100;
        return Math.abs(parseFloat(style.left) - targetLeft) <= 1;
      });
    },
    null,
    { timeout: 10_000 },
  );
}

/**
 * The prod phrase behind #914 (`実は少し`) on the lesson question card.
 *
 * The preset leaves the anchor word and the phrase in the core; the lesson
 * places the phrase after its anchor word, so the pinned hand is short. The
 * phrase front is the `Normal` view of the phrase card (the `PhraseListen`
 * variant is a re-pin candidate) — the seed orders it instead of the old
 * three attempts over a bounded card walk.
 */
export const phraseDashRunScenario: ShotScenario = {
  ...descriptors["phrase-dash-run"],
  async run({ page }, sink) {
    // ── Surface 1: the phrases list card ──
    await page.goto("/phrases");
    const card = page.getByTestId("phrases-card-item").first();
    const cardText = card.getByTestId("phrases-card-text");
    await cardText.waitFor({ state: "visible", timeout: 60_000 });
    // The ruby has no test id; the kanji-bearing card grows it asynchronously.
    await card.locator(".furigana-ruby").first().waitFor({
      state: "visible",
      timeout: 120_000,
    });
    if (DASH_RUN.test((await cardText.textContent()) ?? "")) {
      throw new Error(
        "phrase-dash-run: dirty dash run rendered in the phrases list",
      );
    }
    await waitForAppReady(page);
    await waitForSyncToastToDisappear(page);
    await sink.shot("phrases-list-clean", { marker: "phrases-card-text" });

    // ── Surface 2: the lesson question card (the bug's surface) ──
    const { completeAcquaintanceHandIfPresent } = await import(
      "../../helpers/lesson-acquaintance.ts"
    );
    const pin = requiredPin("phrase-dash-run");
    await page.goto(pinnedLessonRoute(pin));
    await page
      .getByTestId("lesson-page")
      .waitFor({ state: "visible", timeout: 90_000 });
    await completeAcquaintanceHandIfPresent(page);
    await walkPinnedHand(page, "phrase-dash-run", pin, {
      goals: GOALS,
      advances: WALK_ADVANCES,
      visit: async (current) => {
        if (!(await phraseQuestionSeen(current))) return [];
        await waitForAppReady(current);
        await waitForSyncToastToDisappear(current);
        await waitForProgressSettled(current);
        const frame = await sink.shot("lesson-phrase-question-clean", {
          marker: "lesson-show-answer-btn",
        });
        return frame.file === "" ? [] : ["phrase-question"];
      },
    });
  },
};
