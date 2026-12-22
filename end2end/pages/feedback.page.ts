import { Page, Locator, expect } from "@playwright/test";
import { BasePage } from "./base.page";
import { parseShadowLayers } from "../helpers/box-shadow.ts";
import { expectHeaderAxis as expectModalHeaderAxis } from "../helpers/modal-axis.ts";
import {
  colorAlpha,
  expectPlaceholderPainted,
  expectPlaceholderTransparent,
  expectSentenceCasePlaceholder,
} from "../helpers/placeholder.ts";

/**
 * Short-viewport fit probe (uwuwu#1873): the modal box, its close
 * button and the pinned action row must sit inside the visible area,
 * and the body between them must actually scroll. Self-contained for
 * the same serialization reason as `readFieldLook`.
 */
function readShortViewportFit() {
  const box = (selector: string) => {
    const el = document.querySelector(selector);
    if (!el) return null;
    const r = el.getBoundingClientRect();
    return { top: r.top, bottom: r.bottom, left: r.left, right: r.right };
  };
  // `.modal-body` carries no data-testid marker (a styled container) —
  // the class selector is the only handle, as with `.feedback-actions`.
  const body = document.querySelector(".modal-body") as HTMLElement | null;
  const submit = document.querySelector('[data-testid="feedback-submit-btn"]');
  return {
    innerWidth: window.innerWidth,
    innerHeight: window.innerHeight,
    modal: box('[data-testid="feedback-modal"]'),
    close: box('[data-testid="feedback-modal-close"]'),
    cancel: box('[data-testid="feedback-cancel-btn"]'),
    submit: box('[data-testid="feedback-submit-btn"]'),
    bodyOverflowY: body ? getComputedStyle(body).overflowY : null,
    bodyClientHeight: body?.clientHeight ?? 0,
    bodyScrollHeight: body?.scrollHeight ?? 0,
    submitInBody: submit ? submit.closest(".modal-body") !== null : null,
  };
}

/** `--modal-vv-height` as published on :root vs the live visualViewport (uwuwu#1873). */
function readVisualViewportVar() {
  const root = document.documentElement;
  return {
    varRaw: getComputedStyle(root).getPropertyValue("--modal-vv-height"),
    vvHeight: window.visualViewport?.height ?? null,
  };
}

/**
 * Sets `--modal-vv-height` by hand and reads the modal's computed cap.
 * A CSS rename of the variable in the third max-height step falls back
 * to `100dvh`, so the parsed cap must track the value set here.
 */
function readModalCapAtVar(varValue: string) {
  document.documentElement.style.setProperty("--modal-vv-height", varValue);
  const modal = document.querySelector('[data-testid="feedback-modal"]');
  if (!modal) return null;
  return {
    maxHeight: getComputedStyle(modal).maxHeight,
    height: modal.getBoundingClientRect().height,
  };
}

/**
 * Reads the comment field's focus-relevant computed look. Kept
 * self-contained and named: Playwright serializes it by source into the
 * browser context, so it must not close over anything.
 */
function readFieldLook() {
  const ta = document.querySelector(
    '[data-testid="feedback-message-input"]',
  ) as HTMLTextAreaElement | null;
  if (!ta) return null;
  const cs = getComputedStyle(ta);
  return {
    focused: document.activeElement === ta,
    outlineStyle: cs.outlineStyle,
    boxShadow: cs.boxShadow,
    borderColor: cs.borderLeftColor,
    borderWidth: cs.borderLeftWidth,
  };
}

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

  /** uwuwu#1873: a landscape/keyboard height (390x400) — the class the red capture proved. */
  async setShortViewport(): Promise<void> {
    await this.page.setViewportSize({ width: 390, height: 400 });
  }

  /**
   * uwuwu#1873: at a short visible height the whole window — header
   * with its X and the pinned action row — stays inside the visible
   * area, and the body between them scrolls. The enter animation
   * scales the box mid-flight, so the probe retries until it settles.
   */
  async expectShortViewportFit(): Promise<void> {
    await expect(async () => {
      const geo = await this.page.evaluate(readShortViewportFit);
      for (const [name, part] of [
        ["modal box", geo.modal],
        ["close button", geo.close],
        ["Cancel", geo.cancel],
        ["Submit", geo.submit],
      ] as const) {
        expect(part, `${name} present`).toBeTruthy();
        expect(
          part!.top,
          `${name} top inside the visible area`,
        ).toBeGreaterThanOrEqual(-1);
        expect(
          part!.bottom,
          `${name} bottom inside the visible area`,
        ).toBeLessThanOrEqual(geo.innerHeight + 1);
        expect(
          part!.left,
          `${name} left inside the visible area`,
        ).toBeGreaterThanOrEqual(-1);
        expect(
          part!.right,
          `${name} right inside the visible area`,
        ).toBeLessThanOrEqual(geo.innerWidth + 1);
      }
      expect(
        geo.submitInBody,
        "the action row is pinned outside the scroll body",
      ).toBe(false);
      expect(["auto", "scroll"], "the body is the scrollable region").toContain(
        geo.bodyOverflowY,
      );
      expect(
        geo.bodyScrollHeight,
        "the body content overflows the capped body at this height",
      ).toBeGreaterThan(geo.bodyClientHeight);
    }).toPass({ timeout: 10_000 });
  }

  /**
   * uwuwu#1873 keyboard-overlay dynamics: after a viewport resize the
   * tracker must republish `--modal-vv-height` from visualViewport.
   * Removing the resize/scroll listeners leaves the stale value and
   * this probe goes red.
   */
  async expectVisualViewportVarTracksResize(): Promise<void> {
    await expect(async () => {
      const probe = await this.page.evaluate(readVisualViewportVar);
      expect(probe.vvHeight, "visualViewport present").toBeTruthy();
      const published = parseFloat(probe.varRaw);
      expect(
        published,
        `published --modal-vv-height tracks visualViewport.height, got '${probe.varRaw}'`,
      ).toBeGreaterThan(0);
      expect(
        Math.abs(published - probe.vvHeight!),
        "published value follows the resized visual viewport",
      ).toBeLessThanOrEqual(2);
    }).toPass({ timeout: 10_000 });
  }

  /**
   * uwuwu#1873 consumption pin: the modal's computed max-height must
   * follow a manually published `--modal-vv-height`. The cap is
   * `var(--modal-vv-height) - safe-area - 32px`; headless safe-area
   * insets are 0, so 200px publishes a 168px cap. A rename of the
   * variable in input.css falls back to `100dvh` and this goes red.
   */
  async expectModalCapFollowsVisualViewportValue(): Promise<void> {
    await expect(async () => {
      const probe = await this.page.evaluate(readModalCapAtVar, "200px");
      expect(probe, "modal present").toBeTruthy();
      const cap = parseFloat(probe!.maxHeight);
      expect(
        cap,
        `computed max-height follows --modal-vv-height=200px, got '${probe!.maxHeight}'`,
      ).toBeGreaterThan(160);
      expect(
        cap,
        "computed max-height is 200px - 32px reserve",
      ).toBeLessThanOrEqual(170);
      expect(
        probe!.height,
        "rendered box height respects the computed cap",
      ).toBeLessThanOrEqual(cap + 2);
    }).toPass({ timeout: 10_000 });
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
        // `.feedback-actions` carries no data-testid marker (a plain styled
        // container, no behavior hooks) — the class selector is the only
        // handle.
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
      expect(geo.actionsDisplay, "actions probe present").toBeTruthy();
      expect(geo.form, "form present").toBeTruthy();
      expect(geo.cancel, "cancel present").toBeTruthy();
      expect(geo.submit, "submit present").toBeTruthy();
      const zeroBox = { x: 0, w: 0, h: 0 } as const;
      const form = { ...zeroBox, ...(geo.form ?? {}) };
      const cancel = { ...zeroBox, ...(geo.cancel ?? {}) };
      const submit = { ...zeroBox, ...(geo.submit ?? {}) };
      // Geometry first (the behavior contract), the layout mechanism last:
      // a grid→flex refactor without a behavior change must not be the
      // first thing a reader sees failing.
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
      expect(geo.actionsDisplay, "mobile actions lay out as a grid").toBe(
        "grid",
      );
    }).toPass({ timeout: 5_000 });
  }

  /**
   * UC-1, desktop side (uwuwu#1800): above the breakpoint the pair stays a
   * compact right-aligned row, and the Idle dimming must not leak up with
   * it (the Cancel keeps its full Ghost face). Same settle discipline as
   * the mobile probe.
   */
  async expectActionsDesktopCompact(): Promise<void> {
    await expect(async () => {
      const geo = await this.page.evaluate(() => {
        const box = (selector: string) => {
          const el = document.querySelector(selector);
          if (!el) return null;
          const r = el.getBoundingClientRect();
          return { x: r.x, w: r.width };
        };
        // `.feedback-actions` carries no data-testid marker (a plain styled
        // container, no behavior hooks) — the class selector is the only
        // handle.
        const actions = document.querySelector(".feedback-actions");
        const cancel = document.querySelector(
          '[data-testid="feedback-cancel-btn"]',
        );
        return {
          actionsDisplay: actions ? getComputedStyle(actions).display : null,
          cancelOpacity: cancel ? getComputedStyle(cancel).opacity : null,
          form: box('[data-testid="feedback-form"]'),
          cancel: box('[data-testid="feedback-cancel-btn"]'),
          submit: box('[data-testid="feedback-submit-btn"]'),
        };
      });
      expect(geo.form, "form present").toBeTruthy();
      expect(geo.cancel, "cancel present").toBeTruthy();
      expect(geo.submit, "submit present").toBeTruthy();
      const form = { x: 0, w: 0, ...(geo.form ?? {}) };
      const cancel = { x: 0, w: 0, ...(geo.cancel ?? {}) };
      const submit = { x: 0, w: 0, ...(geo.submit ?? {}) };
      expect(
        cancel.w,
        "desktop Cancel is narrower than 40% of the form",
      ).toBeLessThan(form.w * 0.4);
      expect(
        submit.w,
        "desktop Send is narrower than 40% of the form",
      ).toBeLessThan(form.w * 0.4);
      expect(
        Math.abs(submit.x + submit.w - (form.x + form.w)),
        "Send is flush with the form right edge",
      ).toBeLessThanOrEqual(2);
      expect(
        geo.cancelOpacity,
        "desktop Cancel keeps its full Ghost face in Idle",
      ).toBe("1");
      expect(geo.actionsDisplay, "desktop actions keep the flex row").toBe(
        "flex",
      );
    }).toPass({ timeout: 5_000 });
  }

  /** US-2 (uwuwu#1800): the X shares the title's first-line axis.
   *  Uses the same probe as every other modal (uwuwu#1875) so a wrapped
   *  feedback title cannot pass with the X between the lines. */
  async expectHeaderAxis(): Promise<void> {
    await expectModalHeaderAxis(this.page, "feedback-modal");
  }

  private cancelOpacity(): Promise<string | null> {
    return this.page.evaluate(() => {
      const ghost = document.querySelector(
        '[data-testid="feedback-cancel-btn"]',
      );
      return ghost ? getComputedStyle(ghost).opacity : null;
    });
  }

  /** NFT-1 (uwuwu#1800): in Idle the disabled Send cannot dominate, so the Cancel quiets with it. */
  async expectCancelDimmed(): Promise<void> {
    const opacity = await this.cancelOpacity();
    expect(opacity, "cancel opacity probe").toBeTruthy();
    expect(parseFloat(opacity!), "Cancel dims in Idle").toBeLessThan(1);
  }

  async expectCancelNotDimmed(): Promise<void> {
    await expect(async () => {
      expect(
        await this.cancelOpacity(),
        "Cancel keeps its Ghost face once Send is enabled",
      ).toBe("1");
    }).toPass({ timeout: 5_000 });
  }

  /** uwuwu#2993 (supersedes the opaque plate of uwuwu#1800): the veil is translucent paper — the lesson behind reads through, dimmed. */
  async expectBackdropTranslucent(): Promise<void> {
    await expect(async () => {
      const probe = await this.page.evaluate(() => {
        const el = document.querySelector(
          '[data-testid="feedback-modal-backdrop"]',
        );
        if (!el) return null;
        const cs = getComputedStyle(el);
        return { opacity: cs.opacity, background: cs.backgroundColor };
      });
      expect(probe, "backdrop element present").toBeTruthy();
      expect(probe!.opacity, "backdrop rests at full opacity").toBe("1");
      const alpha = colorAlpha(probe!.background);
      expect(
        alpha > 0.5 && alpha < 1,
        `backdrop color must be translucent, got ${probe!.background} (alpha ${alpha})`,
      ).toBe(true);
    }).toPass({ timeout: 5_000 });
  }

  /** The field's resting border (color and width) — the baseline the focused state must not change. */
  async fieldBorder(): Promise<{ color: string; width: string }> {
    const probe = await this.page.evaluate(readFieldLook);
    expect(probe, "comment field present").toBeTruthy();
    expect(
      probe!.focused,
      "the baseline is taken without focus — otherwise the repaint comparison turns into a tautology",
    ).toBe(false);
    return { color: probe!.borderColor, width: probe!.borderWidth };
  }

  /**
   * US-1 (uwuwu#1800): exactly one focus indicator — a single hard-offset
   * shadow layer (blur 0, non-zero offset), no outline frame, and the
   * border itself unchanged from its resting look. `box-shadow` carries a
   * transition, so the probe settles like the geometry ones.
   */
  async expectSingleFocusIndicator(baseline: {
    color: string;
    width: string;
  }): Promise<void> {
    await expect(async () => {
      const probe = await this.page.evaluate(readFieldLook);
      expect(probe, "comment field present").toBeTruthy();
      expect(probe!.focused, "the field really holds focus").toBe(true);
      expect(probe!.outlineStyle, "no second focus frame (outline)").toBe(
        "none",
      );
      const layers = parseShadowLayers(probe!.boxShadow);
      expect(
        layers.length,
        `exactly one shadow layer, got ${JSON.stringify(layers)}`,
      ).toBe(1);
      const layer = layers[0];
      expect(layer.blur, "the indicator is a hard offset (blur 0)").toBe(0);
      expect(Math.abs(layer.x), "the offset is real (x ≠ 0)").toBeGreaterThan(
        0,
      );
      expect(Math.abs(layer.y), "the offset is real (y ≠ 0)").toBeGreaterThan(
        0,
      );
      expect(probe!.borderColor, "focus does not repaint the border").toBe(
        baseline.color,
      );
      expect(probe!.borderWidth, "focus does not resize the border").toBe(
        baseline.width,
      );
    }).toPass({ timeout: 5_000 });
  }

  /** US-2 (uwuwu#1800): one shared placeholder probe for #1800 and #1874. */
  private static readonly messageInputTestId = "feedback-message-input";

  /** US-2 (uwuwu#1800): the placeholder is sentence case — no CSS uppercasing. */
  async expectPlaceholderSentenceCase(): Promise<void> {
    await expectSentenceCasePlaceholder(
      this.page,
      FeedbackPage.messageInputTestId,
    );
  }

  /** US-2 (uwuwu#1800): the placeholder is painted before the field takes focus. */
  async expectPlaceholderPainted(): Promise<void> {
    await expectPlaceholderPainted(this.page, FeedbackPage.messageInputTestId);
  }

  /**
   * US-2 (uwuwu#1800): while the field is focused the placeholder is fully
   * transparent, so the caret never overlaps the hint text. The click itself
   * belongs to the When step — this reads only the focused state.
   */
  async expectPlaceholderHidesOnFocus(): Promise<void> {
    await expectPlaceholderTransparent(
      this.page,
      FeedbackPage.messageInputTestId,
    );
  }
}
