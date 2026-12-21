import { expect, type Page } from "@playwright/test";

import { descriptors } from "../inventory.generated.ts";
import type { ShotScenario } from "../scenario.ts";
import { clickFirstVisible } from "./review-body.ts";

const OPTIONS = [
  "grammar-practice-option-0",
  "grammar-practice-option-1",
  "grammar-practice-option-2",
  "grammar-practice-option-3",
];
const DELETE_BUTTONS = [
  "grammar-detail-actions-delete-btn",
  "grammar-detail-actions-mobile-delete-btn",
];
const MAX_ANSWERS = 30;

/** Brings a marker to the top of the frame before the screenshot. */
async function framePractice(page: Page, testId: string): Promise<void> {
  const marker = page.getByTestId(testId);
  await marker.evaluate((element) => {
    const top = element.getBoundingClientRect().top + window.scrollY - 24;
    window.scrollTo({ top });
  });
  await expect(marker).toBeInViewport();
}

/** The answer frame waits for the options to reach their final colours. */
async function optionsSettled(page: Page): Promise<void> {
  await expect
    .poll(
      async () =>
        page
          .locator('[data-testid^="grammar-practice-option-"]')
          .evaluateAll((elements) =>
            elements.every((element) => {
              const style = getComputedStyle(element);
              // The badge is an absolutely positioned ::after: each
              // option must own its positioning context, otherwise the
              // badges pile up in the section-card corner.
              if (style.position !== "relative") return false;
              if (element.classList.contains("quiz-option-dimmed")) {
                return Math.abs(Number(style.opacity) - 0.5) < 0.01;
              }
              if (
                element.classList.contains("quiz-option-correct") ||
                element.classList.contains("quiz-option-wrong")
              ) {
                const variable = element.classList.contains(
                  "quiz-option-correct",
                )
                  ? "--success"
                  : "--error";
                const hex = getComputedStyle(document.documentElement)
                  .getPropertyValue(variable)
                  .trim();
                const expected = `rgb(${parseInt(hex.slice(1, 3), 16)}, ${parseInt(hex.slice(3, 5), 16)}, ${parseInt(hex.slice(5, 7), 16)})`;
                return style.color === expected;
              }
              return false;
            }),
          ),
      { timeout: 5_000 },
    )
    .toBe(true);
}

/** The question frame waits for the mobile tab underline to stop moving. */
async function tabsSettled(page: Page): Promise<void> {
  await expect
    .poll(
      async () =>
        page.evaluate(() => {
          const scale = (testId: string) => {
            const element = document.querySelector(
              '[data-testid="' + testId + '"]',
            );
            if (!element) return null;
            const transform = getComputedStyle(element, "::after").transform;
            const matrix = transform.match(/matrix\(([^)]+)\)/);
            return matrix ? Number(matrix[1].split(",")[0]) : null;
          };
          const active = scale("grammar-detail-tabs-practice");
          const inactive = scale("grammar-detail-tabs-overview");
          return (
            active !== null &&
            inactive !== null &&
            Math.abs(active - 1) < 0.01 &&
            Math.abs(inactive) < 0.01
          );
        }),
      { timeout: 5_000 },
    )
    .toBe(true);
}

/** Opens the first grammar rule from the list and waits for the detail. */
async function openFirstDetail(page: Page): Promise<void> {
  await page.getByTestId("grammar-card-item").first().click();
  await expect(page.getByTestId("grammar-detail-container")).toBeVisible({
    timeout: 30_000,
  });
}

function anyRubyText(elements: Element[]): boolean {
  return elements.some((el) => (el.textContent ?? "").trim().length > 0);
}

/** Any ruby reading anywhere on the page (dictionary smoke signal). */
async function anyRubyPresent(page: Page): Promise<boolean> {
  return page.locator(".furigana-ruby .furigana-rt").evaluateAll(anyRubyText);
}

/**
 * Ruby inside the «Примеры» block's own container, in the visible
 * layout only: on mobile the desktop twin stays mounted but CSS-hidden
 * (input.css), and a hidden card must not satisfy the marker — the
 * card's own client rects tell the layouts apart. The card carries no
 * testid (grammar_detail.rs), so the selector scopes by its section
 * title; ru-RU is this scenario's locale.
 */
async function examplesRubyPresent(page: Page): Promise<boolean> {
  return page
    .locator(
      '.grammar-detail-section-card:has(> .grammar-detail-section-title:text-is("Примеры"))',
    )
    .evaluateAll((cards) =>
      cards.some(
        (card) =>
          card.getClientRects().length > 0 &&
          [...card.querySelectorAll(".furigana-ruby .furigana-rt")].some(
            (el) => (el.textContent ?? "").trim().length > 0,
          ),
      ),
    );
}

/**
 * Warm-up: the furigana dictionary and the precompute view are installed
 * asynchronously after the profile loads, and MarkdownText renders once
 * (Memo) — a block rendered before that install stays without ruby until
 * the detail is reopened (uwuwu#2862: a capture round shipped the
 * «Примеры» block plain while neighbouring blocks already had readings).
 * The precompute view's readiness has no DOM signal of its own, so after
 * the page-wide smoke poll this reopens the detail through SPA
 * back-navigation (no reload: a reload restarts the same install race)
 * until the block itself renders ruby. The loud readiness gate before
 * the practice frames in run() stays the final word — a block that
 * never readies fails there, never ships plain.
 */
async function warmUpExamples(page: Page): Promise<void> {
  await expect
    .poll(() => anyRubyPresent(page), { timeout: 120_000 })
    .toBe(true);
  await expect(
    page
      .locator(
        '.grammar-detail-section-card:has(> .grammar-detail-section-title:text-is("Примеры"))',
      )
      .first(),
  ).toBeAttached({ timeout: 30_000 });
  for (let attempt = 0; attempt < 8; attempt += 1) {
    // expect.poll().toBe(true) resolves undefined on success — map both
    // outcomes to an explicit boolean so the early exit can fire.
    const ready = await expect
      .poll(() => examplesRubyPresent(page), { timeout: 10_000 })
      .toBe(true)
      .then(
        () => true,
        () => false,
      );
    if (ready) break;
    await page.goBack();
    await expect(page.getByTestId("grammar-card-item").first()).toBeVisible({
      timeout: 30_000,
    });
    await openFirstDetail(page);
  }
}

/**
 * A grammar rule detail: overview, the practice session and the delete
 * confirmation. The practice preset seeds a quiz-capable rule plus one
 * known verb — the same pair the BDD grammar steps use, without the
 * minutes of UI seeding on every viewport.
 */
export const grammarDetailScenario: ShotScenario = {
  ...descriptors["grammar-detail"],
  async run({ page }, sink) {
    await page.goto("/grammar");
    await expect(page.getByTestId("grammar-card-item").first()).toBeVisible({
      timeout: 60_000,
    });
    await openFirstDetail(page);
    await warmUpExamples(page);
    await expect(page.getByTestId("grammar-detail-breadcrumbs")).toBeVisible({
      timeout: 30_000,
    });
    await sink.shot("grammar-detail-overview", {
      marker: "grammar-detail-breadcrumbs",
    });

    // Positive readiness marker inside the «Примеры» block's own container
    // (end2end/AGENTS.md, «Screen readiness before a frame»), checked
    // while the overview is still the active tab: on mobile the practice
    // tab unmounts the overview, and the CSS-hidden desktop twin must not
    // satisfy the marker. A page-wide ruby poll is satisfied by the
    // explanation/tip blocks and cannot see this block shipping plain
    // (uwuwu#2862). Check the text, not rt visibility (known-kanji rubies
    // stay visually hidden by design); the card's client rects above
    // distinguish the visible layout.
    await expect
      .poll(() => examplesRubyPresent(page), { timeout: 120_000 })
      .toBe(true);

    const practiceTab = page.getByTestId("grammar-detail-tabs-practice");
    if (await practiceTab.isVisible().catch(() => false)) {
      await practiceTab.click();
      await tabsSettled(page);
    }
    await expect(
      page
        .getByTestId("grammar-practice-progress")
        .or(page.getByTestId("grammar-practice-complete"))
        .or(page.getByTestId("grammar-practice-no-words")),
    ).toBeVisible({ timeout: 15_000 });
    if (
      await page
        .getByTestId("grammar-practice-complete")
        .isVisible()
        .catch(() => false)
    ) {
      await page.getByTestId("grammar-practice-again-btn").click();
    }
    await expect(page.getByTestId("grammar-practice-progress")).toBeVisible({
      timeout: 15_000,
    });
    await framePractice(page, "grammar-practice-progress");
    await sink.shot("grammar-practice-question", {
      marker: "grammar-practice-progress",
    });

    // The verdict of a practice question is random (the generator uses
    // entropy), and the preset seeds one question only. Cycles through
    // «Ответ → Следующий → Ещё раз» give each round a fresh draw; both
    // verdicts are captured, and the last round is deliberately wrong
    // so the completion frame reads deterministically (uwuwu#1939).
    const captured = new Set<string>();
    const nextButton = page.getByTestId("grammar-practice-next-btn");
    const complete = page.getByTestId("grammar-practice-complete");
    let finishedWithWrongAnswer = false;
    for (let round = 0; round < MAX_ANSWERS; round += 1) {
      await clickFirstVisible(page, OPTIONS);
      await optionsSettled(page);
      const verdict = await page
        .locator('[data-testid^="grammar-practice-option-"]')
        .evaluateAll((elements) =>
          elements.some((element) =>
            element.classList.contains("quiz-option-wrong"),
          )
            ? "wrong"
            : "correct",
        );
      const screen =
        verdict === "wrong"
          ? "grammar-practice-answer"
          : "grammar-practice-answer-correct";
      if (!captured.has(screen)) {
        await expect(nextButton).toBeVisible({ timeout: 10_000 });
        await framePractice(page, "grammar-practice-progress");
        await sink.shot(screen, { marker: "grammar-practice-progress" });
        captured.add(screen);
      }
      await nextButton.click({ timeout: 5_000 });
      await expect(complete).toBeVisible({ timeout: 10_000 });
      if (verdict === "wrong" && captured.size === 2) {
        finishedWithWrongAnswer = true;
        break;
      }
      await page.getByTestId("grammar-practice-again-btn").click();
      await expect(page.getByTestId("grammar-practice-progress")).toBeVisible({
        timeout: 10_000,
      });
    }
    expect(
      captured.has("grammar-practice-answer") &&
        captured.has("grammar-practice-answer-correct") &&
        finishedWithWrongAnswer,
      "both verdict frames and a wrong-answer completion must be reached within the budget",
    ).toBe(true);
    await framePractice(page, "grammar-practice-complete");
    await sink.shot("grammar-practice-complete", {
      marker: "grammar-practice-complete",
    });

    await clickFirstVisible(page, DELETE_BUTTONS);
    const modal = page.getByTestId("grammar-detail-delete-modal");
    await expect(modal).toBeVisible({ timeout: 10_000 });
    await expect
      .poll(
        async () =>
          modal.evaluate((element) =>
            Number(getComputedStyle(element).opacity),
          ),
        { timeout: 5_000 },
      )
      .toBeGreaterThan(0.95);
    await sink.shot("grammar-delete-modal", {
      marker: "grammar-detail-delete-modal",
    });
  },
};
