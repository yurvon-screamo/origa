import { expect, type Page } from "@playwright/test";
import { When, Then } from "../fixtures";
import { FeedbackPage, LessonPage } from "../../pages";

// ═══════════════════════════════════════════════════════════════════════
// Lesson header report button (ADR-055)
// ═══════════════════════════════════════════════════════════════════════

// The alert-triangle button opens the feedback form in every card phase
// (ADR-055): on the question side the subject carries only the question
// surface (spoiler guard), so an early report cannot spoil the answer.

When("пользователь нажимает кнопку проблемы на уроке", async ({ page }) => {
  const lessonPage = new LessonPage(page);
  await expect(lessonPage.reportButton).toBeEnabled();
  await lessonPage.reportButton.click();
});

// Opened modal must carry the card as the subject: the Japanese surface of
// the card being studied is visible in the subject block.
Then(
  "открылась форма обратной связи с предметом карточки",
  async ({ page }) => {
    const feedbackPage = new FeedbackPage(page);
    await feedbackPage.expectOpen();
    await expect(feedbackPage.subject).toBeVisible();
    const subjectText = (await feedbackPage.subject.textContent()) ?? "";
    expect(
      subjectText.trim().length,
      "subject must carry the card surface",
    ).toBeGreaterThan(0);
  },
);

// ═══════════════════════════════════════════════════════════════════════
// Modal form
// ═══════════════════════════════════════════════════════════════════════

When(
  "пользователь заполняет текст проблемы {string}",
  async ({ page }, text: string) => {
    const feedbackPage = new FeedbackPage(page);
    await feedbackPage.fillMessage(text);
  },
);

When("пользователь отправляет форму обратной связи", async ({ page }) => {
  const feedbackPage = new FeedbackPage(page);
  await feedbackPage.submit();
});

// The e2e build compiles without SENTRY_DSN (see ci.yml e2e-build), so a
// submission surfaces the informational "release builds only" state — not
// an error (ADR-055: empty compile-time DSN is the single legit trigger).
Then(
  "отображается подсказка о доступности в релизных сборках",
  async ({ page }) => {
    const feedbackPage = new FeedbackPage(page);
    await expect(feedbackPage.unavailableInfo).toBeVisible();
    await expect(feedbackPage.errorAlert).not.toBeVisible();
  },
);

Then("кнопка отправки формы обратной связи неактивна", async ({ page }) => {
  const feedbackPage = new FeedbackPage(page);
  await expect(feedbackPage.submitButton).toBeVisible();
  await expect(feedbackPage.submitButton).toBeDisabled();
});

Then("кнопка отправки формы обратной связи активна", async ({ page }) => {
  const feedbackPage = new FeedbackPage(page);
  await expect(feedbackPage.submitButton).toBeVisible();
  await expect(feedbackPage.submitButton).toBeEnabled();
});

// Quick reasons (uwuwu#1800, US-3): the report can be filed by reason
// alone, the comment stays optional.
const REASON_TEST_IDS: Record<string, string> = {
  опечатка: "feedback-reason-typo",
  "неверный перевод": "feedback-reason-translation",
  "нет звука": "feedback-reason-noaudio",
};

When(
  "пользователь выбирает быструю причину {string}",
  async ({ page }, reason: string) => {
    const testId = REASON_TEST_IDS[reason];
    if (!testId) {
      throw new Error(`unknown quick reason: ${reason}`);
    }
    const feedbackPage = new FeedbackPage(page);
    await expect(feedbackPage.reasonsGroup).toBeVisible();
    await feedbackPage.pickReason(testId);
  },
);

// ═══════════════════════════════════════════════════════════════════════
// Mobile UX and typography pins (uwuwu#1800: UC-1, NFT-1, US-2)
// ═══════════════════════════════════════════════════════════════════════

When("пользователь устанавливает мобильный экран урока", async ({ page }) => {
  const feedbackPage = new FeedbackPage(page);
  await feedbackPage.setMobileViewport();
});

When("пользователь устанавливает короткий экран урока", async ({ page }) => {
  const feedbackPage = new FeedbackPage(page);
  await feedbackPage.setShortViewport();
});

Then(
  "окно формы целиком в видимой области, а тело прокручивается",
  async ({ page }) => {
    const feedbackPage = new FeedbackPage(page);
    await feedbackPage.expectShortViewportFit();
  },
);

When("пользователь уменьшает экран урока до короткого", async ({ page }) => {
  const feedbackPage = new FeedbackPage(page);
  await feedbackPage.setShortViewport();
});

Then("переменная видимой высоты следует за ресайзом окна", async ({ page }) => {
  const feedbackPage = new FeedbackPage(page);
  await feedbackPage.expectVisualViewportVarTracksResize();
});

Then(
  "высотная крышка окна следует за переменной видимой высоты",
  async ({ page }) => {
    const feedbackPage = new FeedbackPage(page);
    await feedbackPage.expectModalCapFollowsVisualViewportValue();
  },
);

Then("кнопки формы растянуты пополам на всю ширину окна", async ({ page }) => {
  const feedbackPage = new FeedbackPage(page);
  await feedbackPage.expectActions5050FullWidth();
});

Then(
  "кнопки формы на десктопе компактны и прижаты вправо, отмена не притушена",
  async ({ page }) => {
    const feedbackPage = new FeedbackPage(page);
    await feedbackPage.expectActionsDesktopCompact();
  },
);

Then(
  "крестик и заголовок формы на одной горизонтальной оси",
  async ({ page }) => {
    const feedbackPage = new FeedbackPage(page);
    await feedbackPage.expectHeaderAxis();
  },
);

Then("кнопка отправки неактивна, а отмена притушена", async ({ page }) => {
  const feedbackPage = new FeedbackPage(page);
  await expect(feedbackPage.submitButton).toBeDisabled();
  await feedbackPage.expectCancelDimmed();
});

Then("отмена перестаёт быть притушенной", async ({ page }) => {
  const feedbackPage = new FeedbackPage(page);
  await feedbackPage.expectCancelNotDimmed();
});

Then("плейсхолдер поля набран без верхнего регистра", async ({ page }) => {
  const feedbackPage = new FeedbackPage(page);
  await feedbackPage.expectPlaceholderSentenceCase();
});

Then("плейсхолдер поля отрисован", async ({ page }) => {
  const feedbackPage = new FeedbackPage(page);
  await feedbackPage.expectPlaceholderPainted();
});

When("пользователь ставит курсор в поле комментария", async ({ page }) => {
  const feedbackPage = new FeedbackPage(page);
  await feedbackPage.messageInput.click();
});

Then("плейсхолдер скрывается при фокусе", async ({ page }) => {
  const feedbackPage = new FeedbackPage(page);
  await feedbackPage.expectPlaceholderHidesOnFocus();
});

Then("вуаль за окном полупрозрачна", async ({ page }) => {
  const feedbackPage = new FeedbackPage(page);
  await feedbackPage.expectBackdropTranslucent();
});

// The resting border look, captured before the field takes focus — the
// focused state must not repaint or resize it (uwuwu#1800, one-indicator
// contract). Cross-step state: the capture and the assert are two steps of
// one scenario on one page, keyed by the page instance.
const fieldBorderBaseline = new WeakMap<
  Page,
  { color: string; width: string }
>();

Then("эталон рамки поля снят", async ({ page }) => {
  const feedbackPage = new FeedbackPage(page);
  fieldBorderBaseline.set(page, await feedbackPage.fieldBorder());
});

Then("у поля один индикатор фокуса", async ({ page }) => {
  const baseline = fieldBorderBaseline.get(page);
  expect(baseline, "border baseline captured before the click").toBeTruthy();
  const feedbackPage = new FeedbackPage(page);
  await feedbackPage.expectSingleFocusIndicator(baseline!);
});

// ═══════════════════════════════════════════════════════════════════════
// Translator token popup entry (A1, ADR-055)
// ═══════════════════════════════════════════════════════════════════════

When("открывает попап перевода первого токена фразы", async ({ page }) => {
  // Vocabulary/grammar tokens render as clickable .token-word spans on
  // phrase cards (TranslatorText); the popup mounts right below the token.
  // Generous timeout: the phrases page lazy-loads every card's chunk +
  // precompute blob (a user coming out of onboarding has thousands of
  // ready phrases — 6-connection limit makes the fetch queue long).
  const token = page.locator(".token-word .token-surface").first();
  await token.waitFor({ state: "visible", timeout: 90_000 });
  await token.click();
  await page
    .getByTestId("token-popup-report")
    .waitFor({ state: "visible", timeout: 10_000 });
});

When("нажимает кнопку неверного перевода в попапе", async ({ page }) => {
  // Deterministic after the phrase-card stacking fix (hover lift via
  // `top`, not transform): the popup stays on top of neighbouring cards.
  await page.getByTestId("token-popup-report").click();
});

Then("открылась форма обратной связи с предметом токена", async ({ page }) => {
  const feedbackPage = new FeedbackPage(page);
  await feedbackPage.expectOpen();
  const subjectText = (await feedbackPage.subject.textContent()) ?? "";
  expect(
    subjectText,
    `subject must contain a CJK token, got: ${subjectText}`,
  ).toMatch(/[぀-ヿ㐀-䶿一-鿿]/u);
  // The popup must be closed by the report action (modal renders above it).
  await expect(page.getByTestId("token-popup-report")).not.toBeVisible();
});
