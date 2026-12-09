import { Then } from "../fixtures";
import {
  expectActionsHalfWidth,
  expectHeaderAxis,
} from "../../helpers/modal-axis.ts";

/** Action selectors keyed by the modal's data-testid (uwuwu#1875). */
const ACTIONS: Record<string, string> = {
  "counter-delete-modal":
    '[data-testid="counter-delete-modal-cancel"], [data-testid="counter-delete-modal-confirm"]',
  "onboarding-confirm":
    '[data-testid="onboarding-confirm-cancel"], [data-testid="onboarding-confirm-ok"]',
};

Then(
  "крестик в окне {string} на одной оси с первой строкой заголовка",
  async ({ page }, testId: string) => {
    await expectHeaderAxis(page, testId);
  },
);

Then(
  "кнопки окна {string} занимают две равные зоны",
  async ({ page }, testId: string) => {
    const selector = ACTIONS[testId];
    if (!selector) throw new Error(`no action selector pinned for ${testId}`);
    await expectActionsHalfWidth(page, testId, selector);
  },
);
