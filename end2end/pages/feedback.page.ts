import { Page, Locator, expect } from "@playwright/test";
import { BasePage } from "./base.page";

/**
 * Feedback modal (issue #414, ADR-055). Opened contextually from the
 * translator token popup or the lesson header button — never navigated to.
 */
export class FeedbackPage extends BasePage {
  readonly modal: Locator;
  readonly subject: Locator;
  readonly messageInput: Locator;
  readonly submitButton: Locator;
  readonly cancelButton: Locator;
  readonly retryButton: Locator;
  readonly unavailableInfo: Locator;
  readonly errorAlert: Locator;
  readonly successBlock: Locator;
  readonly reasonsGroup: Locator;
  readonly closeButton: Locator;
  readonly titleHeading: Locator;

  constructor(page: Page) {
    super(page);
    this.modal = page.getByTestId("feedback-modal");
    this.subject = page.getByTestId("feedback-subject");
    this.messageInput = page.getByTestId("feedback-message-input");
    this.submitButton = page.getByTestId("feedback-submit-btn");
    this.cancelButton = page.getByTestId("feedback-cancel-btn");
    this.retryButton = page.getByTestId("feedback-retry-btn");
    this.unavailableInfo = page.getByTestId("feedback-unavailable");
    this.errorAlert = page.getByTestId("feedback-error");
    this.successBlock = page.getByTestId("feedback-success");
    this.reasonsGroup = page.getByTestId("feedback-reasons");
    this.closeButton = page.getByTestId("feedback-modal-close");
    this.titleHeading = page.locator(".feedback-modal h3.drawer-header");
  }

  async expectOpen(): Promise<void> {
    await expect(this.modal).toBeVisible();
    await expect(this.messageInput).toBeVisible();
  }

  async expectClosed(): Promise<void> {
    await expect(this.modal).not.toBeVisible();
  }

  async fillMessage(text: string): Promise<void> {
    await this.messageInput.fill(text);
  }

  async pickReason(testId: string): Promise<void> {
    await this.page.getByTestId(testId).click();
  }

  async submit(): Promise<void> {
    await this.submitButton.click();
  }

  // ── Mobile UX / typography pins (uwuwu#1800: UC-1, US-2, NFT-1) ──

  /** The phone viewport of the shot matrix (ADR-073). */
  async setMobileViewport(): Promise<void> {
    await this.page.setViewportSize({ width: 390, height: 844 });
  }

  /**
   * UC-1 (uwuwu#1800): on <640px the action pair spans the window 50/50
   * with thumb-sized targets and no horizontal scroll. The Ghost Cancel
   * paints no visible box — the geometry, not the paint, is the contract.
   * The modal enter animation scales the box mid-flight, so the whole
   * probe retries until the layout settles (the suite waits for states,
   * not clocks).
   */
  async expectActions5050FullWidth(): Promise<void> {
    await expect(async () => {
      const geo = await this.page.evaluate(() => {
        const box = (selector: string) => {
          const el = document.querySelector(selector);
          if (!el) return null;
          const r = el.getBoundingClientRect();
          return { x: r.x, w: r.width, h: r.height };
        };
        const actions = document.querySelector(".feedback-actions");
        return {
          actionsDisplay: actions ? getComputedStyle(actions).display : null,
          form: box('[data-testid="feedback-form"]'),
          cancel: box('[data-testid="feedback-cancel-btn"]'),
          submit: box('[data-testid="feedback-submit-btn"]'),
          scrollWidth: document.scrollingElement?.scrollWidth ?? 0,
          innerWidth: window.innerWidth,
        };
      });
      expect(geo.actionsDisplay, "mobile actions lay out as a grid").toBe(
        "grid",
      );
      expect(geo.form, "form present").toBeTruthy();
      expect(geo.cancel, "cancel present").toBeTruthy();
      expect(geo.submit, "submit present").toBeTruthy();
      const cell = { x: 0, w: 0, h: 0 };
      const form = { ...cell, ...(geo.form ?? {}) };
      const cancel = { ...cell, ...(geo.cancel ?? {}) };
      const submit = { ...cell, ...(geo.submit ?? {}) };
      expect(
        Math.abs(cancel.w - submit.w),
        "columns are 50/50 (equal widths)",
      ).toBeLessThanOrEqual(2);
      expect(cancel.w, "each column spans half the form").toBeGreaterThan(
        form.w * 0.4,
      );
      expect(cancel.h, "thumb-sized target ≥44px").toBeGreaterThanOrEqual(44);
      expect(submit.h, "thumb-sized target ≥44px").toBeGreaterThanOrEqual(44);
      expect(
        Math.abs(cancel.x - form.x),
        "Cancel is flush with the form left edge",
      ).toBeLessThanOrEqual(2);
      expect(
        Math.abs(submit.x + submit.w - (form.x + form.w)),
        "Send is flush with the form right edge",
      ).toBeLessThanOrEqual(2);
      expect(geo.scrollWidth, "no horizontal scroll").toBeLessThanOrEqual(
        geo.innerWidth,
      );
    }).toPass({ timeout: 5_000 });
  }

  /** US-2 (uwuwu#1800): the X shares the title's horizontal axis. */
  async expectHeaderAxis(): Promise<void> {
    const delta = await this.page.evaluate(() => {
      const centerY = (selector: string) => {
        const el = document.querySelector(selector);
        if (!el) return null;
        const r = el.getBoundingClientRect();
        return r.y + r.height / 2;
      };
      const title = centerY(".feedback-modal h3.drawer-header");
      const close = centerY('[data-testid="feedback-modal-close"]');
      return title !== null && close !== null ? Math.abs(title - close) : null;
    });
    expect(delta, "axis probe found both nodes").not.toBeNull();
    expect(
      delta as number,
      "the X sits on the title's horizontal axis",
    ).toBeLessThanOrEqual(4);
  }

  private cancelOpacity(): Promise<string | null> {
    return this.page.evaluate(() => {
      const ghost = document.querySelector(".feedback-actions .btn-ghost");
      return ghost ? getComputedStyle(ghost).opacity : null;
    });
  }

  /** NFT-1 (uwuwu#1800): in Idle the disabled Send cannot dominate, so the Cancel dims with it. */
  async expectCancelDimmed(): Promise<void> {
    expect(await this.cancelOpacity(), "Cancel dims in Idle").toBe("0.4");
  }

  async expectCancelNotDimmed(): Promise<void> {
    await expect(async () => {
      expect(
        await this.cancelOpacity(),
        "Cancel keeps its Ghost face once Send is enabled",
      ).toBe("1");
    }).toPass({ timeout: 5_000 });
  }

  /** US-2 (uwuwu#1800): the placeholder is sentence case — no CSS uppercasing. */
  async expectPlaceholderSentenceCase(): Promise<void> {
    const probe = await this.page.evaluate(() => {
      const ta = document.querySelector(
        '[data-testid="feedback-message-input"]',
      ) as HTMLTextAreaElement | null;
      if (!ta) return null;
      return {
        placeholderTransform: getComputedStyle(ta, "::placeholder")
          .textTransform,
        placeholder: ta.placeholder,
      };
    });
    expect(probe, "comment field present").toBeTruthy();
    expect(
      probe!.placeholderTransform,
      "placeholder carries no text-transform",
    ).toBe("none");
    expect(probe!.placeholder.length, "placeholder present").toBeGreaterThan(0);
    expect(probe!.placeholder, "placeholder copy is not shouty caps").not.toBe(
      probe!.placeholder.toUpperCase(),
    );
  }

  /** US-2 (uwuwu#1800): the placeholder fades out while the field is focused, so the caret never overlaps it. */
  async expectPlaceholderHidesOnFocus(): Promise<void> {
    await this.messageInput.click();
    const hides = await this.page.evaluate(() => {
      for (const sheet of Array.from(document.styleSheets)) {
        let rules: CSSRuleList;
        try {
          rules = sheet.cssRules;
        } catch {
          continue;
        }
        for (const rule of Array.from(rules)) {
          const selector = (rule as CSSStyleRule).selectorText ?? "";
          if (
            selector.includes("textarea.feedback-comment:focus::placeholder")
          ) {
            return true;
          }
        }
      }
      return false;
    });
    expect(hides, "placeholder hides while the field is focused").toBe(true);
  }
}
