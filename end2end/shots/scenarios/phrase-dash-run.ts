import type { Page } from "@playwright/test";

import { descriptors } from "../catalog.ts";
import { waitForAppReady, waitForSyncToastToDisappear } from "./simple-page.ts";
import { ADVANCES, REVEALS, clickFirstVisible } from "./review-body.ts";
import type { ShotScenario } from "../scenario.ts";

/** The sanitized question text of the prod phrase behind #914. */
const QUESTION_TEXT = "実は少し";

/** Dash runs are dirt from the CDN chunk; the question must be clean. */
const DASH_RUN = /[─―—]{2,}/u;

/** The lesson places the phrase after its anchor word; a bounded walk is enough. */
const MAX_CARDS = 8;

/** Each entry re-selects the anchor view (Normal / AudioRecall); bounded like lesson-quiz-multi. */
const LESSON_ATTEMPTS = 3;

/** Good advances the word; the shared list would click Again and re-queue it. */
const WALK_ADVANCES = ["lesson-rating-btn-good", ...ADVANCES];

/**
 * Recognizes the phrase question front on the live lesson card.
 *
 * Both class selectors are deliberate: the question wrapper and the ruby
 * segments carry no test id in lesson_card_question.rs / furigana_hover.rs.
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
      "phrase-dash-run: PhraseListen showed instead of the question front (#1760)",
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

/** Web-first wait for the next card's controls instead of a blind timeout. */
async function waitForNextCard(page: Page): Promise<boolean> {
  for (const id of [...REVEALS, "lesson-complete-screen"]) {
    const visible = await page
      .getByTestId(id)
      .waitFor({ state: "visible", timeout: 800 })
      .then(() => true)
      .catch(() => false);
    if (visible) return true;
  }
  return false;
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

/** Click through a non-target card with the shared bounded helpers. */
async function advanceCard(page: Page): Promise<boolean> {
  if (!(await clickFirstVisible(page, REVEALS, 1_500))) return false;
  if (!(await clickFirstVisible(page, WALK_ADVANCES, 1_500))) return false;
  return await waitForNextCard(page);
}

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
      "../../helpers/lesson.ts"
    );
    let found = false;
    for (let attempt = 0; attempt < LESSON_ATTEMPTS && !found; attempt++) {
      await page.goto("/lesson");
      await page
        .getByTestId("lesson-page")
        .waitFor({ state: "visible", timeout: 90_000 });
      await completeAcquaintanceHandIfPresent(page);
      for (let cardIndex = 0; cardIndex < MAX_CARDS; cardIndex++) {
        if (await phraseQuestionSeen(page)) {
          found = true;
          break;
        }
        if (
          await page
            .getByTestId("lesson-complete-screen")
            .isVisible()
            .catch(() => false)
        )
          break;
        if (!(await advanceCard(page))) break;
      }
    }
    if (!found) {
      throw new Error(
        "phrase-dash-run: the phrase question front never showed in the lesson walk",
      );
    }
    await waitForAppReady(page);
    await waitForSyncToastToDisappear(page);
    await waitForProgressSettled(page);
    await sink.shot("lesson-phrase-question-clean", {
      marker: "lesson-show-answer-btn",
    });
  },
};
