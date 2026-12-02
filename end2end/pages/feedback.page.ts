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

  /** US-2 (uwuwu#1800): the X shares the title's horizontal axis. */
  async expectHeaderAxis(): Promise<void> {
    await expect(async () => {
      const delta = await this.page.evaluate(() => {
        const centerY = (selector: string) => {
          const el = document.querySelector(selector);
          if (!el) return null;
          const r = el.getBoundingClientRect();
          return r.y + r.height / 2;
        };
        // The title has no data-testid marker — the drawer-header class is
        // the only handle.
        const title = centerY(".feedback-modal h3.drawer-header");
        const close = centerY('[data-testid="feedback-modal-close"]');
        return title !== null && close !== null
          ? Math.abs(title - close)
          : null;
      });
      expect(delta, "axis probe found both nodes").not.toBeNull();
      expect(
        delta as number,
        "the X sits on the title's horizontal axis",
      ).toBeLessThanOrEqual(4);
    }).toPass({ timeout: 5_000 });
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

  /** US-1 (uwuwu#1800): the veil is a fully opaque plate — the lesson behind it must not read through. */
  async expectBackdropOpaque(): Promise<void> {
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
      expect(
        this.colorAlpha(probe!.background),
        `backdrop color is opaque, got ${probe!.background}`,
      ).toBe(1);
    }).toPass({ timeout: 5_000 });
  }

  /** The field's resting border (color and width) — the baseline the focused state must not change. */
  async fieldBorder(): Promise<{ color: string; width: string }> {
    const probe = await this.page.evaluate(() => {
      const ta = document.querySelector(
        '[data-testid="feedback-message-input"]',
      ) as HTMLTextAreaElement | null;
      if (!ta) return null;
      const cs = getComputedStyle(ta);
      return { color: cs.borderLeftColor, width: cs.borderLeftWidth };
    });
    expect(probe, "comment field present").toBeTruthy();
    return probe!;
  }

  /**
   * US-1/US-2 (uwuwu#1800): exactly one focus indicator — a single
   * hard-offset shadow layer (blur 0, non-zero offset), no outline frame,
   * and the border itself unchanged from its resting look. `box-shadow`
   * carries a transition, so the probe settles like the geometry ones.
   */
  async expectSingleFocusIndicator(baseline: {
    color: string;
    width: string;
  }): Promise<void> {
    await expect(async () => {
      const probe = await this.page.evaluate(() => {
        const ta = document.querySelector(
          '[data-testid="feedback-message-input"]',
        ) as HTMLTextAreaElement | null;
        if (!ta) return null;
        const cs = getComputedStyle(ta);
        // Split box-shadow into layers on top-level commas only — color
        // functions carry their own commas.
        const shadow = cs.boxShadow;
        const layers: string[] = [];
        let depth = 0;
        let current = "";
        for (const ch of shadow) {
          if (ch === "(") depth += 1;
          if (ch === ")") depth -= 1;
          if (ch === "," && depth === 0) {
            layers.push(current.trim());
            current = "";
          } else {
            current += ch;
          }
        }
        if (current.trim()) layers.push(current.trim());
        // A computed shadow layer reads "<color> <x> <y> <blur> <spread?>".
        const metrics = layers.map((layer) => {
          const px = (layer.match(/-?[\d.]+px/g) ?? []).map(parseFloat);
          return { x: px[0] ?? NaN, y: px[1] ?? NaN, blur: px[2] ?? NaN };
        });
        return {
          focused: document.activeElement === ta,
          outlineStyle: cs.outlineStyle,
          layers: metrics,
          borderColor: cs.borderLeftColor,
          borderWidth: cs.borderLeftWidth,
        };
      });
      expect(probe, "comment field present").toBeTruthy();
      expect(probe!.focused, "the field really holds focus").toBe(true);
      expect(probe!.outlineStyle, "no second focus frame (outline)").toBe(
        "none",
      );
      expect(
        probe!.layers.length,
        `exactly one shadow layer, got ${JSON.stringify(probe!.layers)}`,
      ).toBe(1);
      const layer = probe!.layers[0];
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

  private placeholderColor(): Promise<string | null> {
    return this.page.evaluate(() => {
      const ta = document.querySelector(
        '[data-testid="feedback-message-input"]',
      ) as HTMLTextAreaElement | null;
      return ta ? getComputedStyle(ta, "::placeholder").color : null;
    });
  }

  private colorAlpha(color: string): number {
    // `rgba(r, g, b, a)` — alpha is the last number; `oklch(...)` /
    // `color(srgb ... / a)` — alpha follows the slash; no slash = opaque.
    if (color.startsWith("rgba")) {
      const nums = color.match(/[\d.]+/g);
      return nums ? parseFloat(nums[nums.length - 1]) : NaN;
    }
    const afterSlash = color.split("/")[1];
    if (afterSlash) {
      const nums = afterSlash.match(/[\d.]+/g);
      return nums ? parseFloat(nums[0]) : NaN;
    }
    return 1;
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

  /** US-2 (uwuwu#1800): the placeholder is painted before the field takes focus. */
  async expectPlaceholderPainted(): Promise<void> {
    const color = await this.placeholderColor();
    expect(color, "placeholder has a computed color").toBeTruthy();
    expect(
      this.colorAlpha(color!),
      "placeholder is painted before focus (alpha > 0)",
    ).toBeGreaterThan(0);
  }

  /**
   * US-2 (uwuwu#1800): while the field is focused the placeholder is fully
   * transparent, so the caret never overlaps the hint text. The click itself
   * belongs to the When step — this reads only the focused state.
   */
  async expectPlaceholderHidesOnFocus(): Promise<void> {
    const color = await this.placeholderColor();
    expect(color, "placeholder has a computed color").toBeTruthy();
    expect(
      this.colorAlpha(color!),
      "placeholder is fully transparent while focused",
    ).toBe(0);
  }
}
