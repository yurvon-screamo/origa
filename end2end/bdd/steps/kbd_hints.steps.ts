import { expect } from "@playwright/test";

import { test, Then, When } from "../fixtures";
import { captureEvidence } from "../../helpers/evidence";

interface HintMeasure {
  buttonTestId: string | null;
  hintText: string;
  inButton: boolean;
  corner: boolean;
  gap: number | null;
  gapThreshold: number | null;
  hintBelowLabel: boolean;
  rightInset: number | null;
  contrast: number;
  fontSize: number | null;
}

/**
 * Measure every visible `.kbd-hint` on the page through geometry and
 * computed styles (uwuwu#2254): the gap between the button label and the
 * hint bracket (Range over the real text nodes before the hint), and the
 * WCAG contrast of the hint blended with its effective background —
 * element opacity is composited in sRGB space because the computed
 * `color` alone stays green exactly where opacity is the defect.
 * Thresholds are fixed by formula before the first run: gap >= 0.25 of
 * the button font-size, contrast >= 4.5.
 */
async function measureHints(page: import("@playwright/test").Page) {
  return page.evaluate(() => {
    type Rgba = [number, number, number, number];
    type Rgb = [number, number, number];
    const parse = (value: string): Rgba => {
      const m = value.match(/[\d.]+/g) ?? [];
      return [
        Number(m[0] ?? 0),
        Number(m[1] ?? 0),
        Number(m[2] ?? 0),
        m.length > 3 ? Number(m[3]) : 1,
      ];
    };
    const blendSrgb = (fg: Rgba, bg: Rgb): Rgb => [
      fg[0] * fg[3] + bg[0] * (1 - fg[3]),
      fg[1] * fg[3] + bg[1] * (1 - fg[3]),
      fg[2] * fg[3] + bg[2] * (1 - fg[3]),
    ];
    const luminance = (rgb: Rgb): number => {
      const channel = (v: number): number => {
        const s = v / 255;
        return s <= 0.03928 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4;
      };
      return (
        0.2126 * channel(rgb[0]) +
        0.7152 * channel(rgb[1]) +
        0.0722 * channel(rgb[2])
      );
    };
    const contrastOf = (a: Rgb, b: Rgb): number => {
      const light = Math.max(luminance(a), luminance(b));
      const dark = Math.min(luminance(a), luminance(b));
      return (light + 0.05) / (dark + 0.05);
    };
    // Effective background under the hint: composite ancestor backgrounds
    // from the nearest one upwards over an opaque white base; the alpha
    // the hint itself paints with includes its own opacity chain up to
    // the ancestor that first turns opaque.
    const effective = (hint: HTMLElement) => {
      const fg = parse(getComputedStyle(hint).color);
      let alpha = fg[3];
      const layers: Rgba[] = [];
      let node: HTMLElement | null = hint;
      while (node && alpha > 0) {
        const style = getComputedStyle(node);
        alpha *= Number(style.opacity);
        if (node !== hint) {
          const bg = parse(style.backgroundColor);
          if (bg[3] > 0) layers.push(bg);
          if (bg[3] >= 1) break;
        }
        node = node.parentElement;
      }
      let bg: Rgb = [255, 255, 255];
      for (let i = layers.length - 1; i >= 0; i--) {
        bg = blendSrgb(layers[i], bg);
      }
      return contrastOf(blendSrgb([fg[0], fg[1], fg[2], alpha], bg), bg);
    };
    // Right edge of the label glyphs that precede the hint inside its
    // button on the hint's own visual line (Range over the real text
    // nodes), plus the bottom of all preceding label glyphs: at narrow
    // widths a multiline button legitimately wraps the hint onto the
    // next line, where a gap is not the right measure (uwuwu#2254 C1).
    // Nulls when no label glyph precedes the hint.
    const labelExtent = (
      button: HTMLElement,
      hint: HTMLElement,
      hintRect: DOMRect,
    ): { right: number | null; maxBottom: number | null } => {
      const preceding = Node.DOCUMENT_POSITION_FOLLOWING;
      const walker = document.createTreeWalker(button, NodeFilter.SHOW_TEXT);
      let right: number | null = null;
      let maxBottom: number | null = null;
      let textNode = walker.nextNode();
      while (textNode) {
        const isLabelGlyph =
          !hint.contains(textNode) &&
          (textNode.compareDocumentPosition(hint) & preceding) !== 0 &&
          (textNode.textContent ?? "").trim() !== "";
        if (isLabelGlyph) {
          const range = document.createRange();
          range.selectNodeContents(textNode);
          for (const rect of range.getClientRects()) {
            maxBottom =
              maxBottom === null
                ? rect.bottom
                : Math.max(maxBottom, rect.bottom);
            const onHintLine =
              rect.bottom > hintRect.top && rect.top < hintRect.bottom;
            if (onHintLine) {
              right = right === null ? rect.right : Math.max(right, rect.right);
            }
          }
        }
        textNode = walker.nextNode();
      }
      return { right, maxBottom };
    };
    const isVisible = (hint: HTMLElement): boolean => {
      const rect = hint.getBoundingClientRect();
      const style = getComputedStyle(hint);
      return (
        rect.width > 0 &&
        style.display !== "none" &&
        style.visibility !== "hidden"
      );
    };
    const measureHint = (hint: HTMLElement) => {
      const button = hint.closest("button");
      const hintRect = hint.getBoundingClientRect();
      // A long hint can itself wrap ("[2] /" + "[ПРОБЕЛ]"): the gap is
      // measured to its first line fragment, not the union box whose
      // left edge belongs to the last fragment.
      const hintRange = document.createRange();
      hintRange.selectNodeContents(hint);
      const fragments = [...hintRange.getClientRects()].sort(
        (a, b) => a.top - b.top || a.left - b.left,
      );
      const hintFirst = fragments[0] ?? hintRect;
      const style = getComputedStyle(hint);
      const corner = style.position === "absolute";
      let gap: number | null = null;
      let rightInset: number | null = null;
      let fontSize: number | null = null;
      let hintBelowLabel = false;
      if (button) {
        fontSize = Number.parseFloat(getComputedStyle(button).fontSize);
        if (corner) {
          rightInset = button.getBoundingClientRect().right - hintRect.right;
        } else {
          const extent = labelExtent(button, hint, hintFirst);
          gap = extent.right === null ? null : hintFirst.left - extent.right;
          hintBelowLabel =
            extent.maxBottom !== null && hintFirst.top >= extent.maxBottom - 1;
        }
      }
      return {
        buttonTestId: button?.getAttribute("data-testid") ?? null,
        hintText: (hint.textContent ?? "").trim(),
        inButton: button !== null,
        corner,
        gap,
        gapThreshold: fontSize === null ? null : fontSize * 0.25,
        hintBelowLabel,
        rightInset,
        contrast: effective(hint),
        fontSize,
      };
    };
    return [...document.querySelectorAll<HTMLElement>(".kbd-hint")]
      .filter(isVisible)
      .map(measureHint);
  });
}

async function assertHintsMeasure(page: import("@playwright/test").Page) {
  const rows: HintMeasure[] = await measureHints(page);
  await test.info().attach("kbd-hint-measures", {
    body: JSON.stringify(rows, null, 2),
    contentType: "application/json",
  });
  await captureEvidence(page, "kbd-hints");
  const inButton = rows.filter((row) => row.inButton);
  expect(
    inButton.length,
    `на экране есть подсказки внутри кнопок: ${JSON.stringify(rows)}`,
  ).toBeGreaterThan(0);
  const failures: string[] = [];
  for (const row of rows) {
    if (row.corner) {
      if (
        row.rightInset === null ||
        row.rightInset < 0 ||
        row.rightInset > 20
      ) {
        failures.push(
          `${row.buttonTestId}: угловая подсказка у края кнопки (inset=${row.rightInset})`,
        );
      }
    } else if (row.inButton && !row.hintBelowLabel) {
      if (row.gap === null) {
        failures.push(
          `${row.buttonTestId}: не найдена подпись перед подсказкой ${row.hintText}`,
        );
      } else if (row.gapThreshold !== null && row.gap < row.gapThreshold) {
        failures.push(
          `${row.buttonTestId}: зазор ${row.gap.toFixed(1)}px < порога ${row.gapThreshold.toFixed(1)}px перед ${row.hintText}`,
        );
      }
    }
    if (row.contrast < 4.5) {
      failures.push(
        `${row.buttonTestId} ${row.hintText}: контраст ${row.contrast.toFixed(2)} < 4.5`,
      );
    }
  }
  expect(failures, "подсказки хоткеев: пробел и контраст").toEqual([]);
}

Then(
  "подсказки хоткеев на экране имеют пробел перед скобкой и контраст не ниже 4.5",
  async ({ page }) => {
    await assertHintsMeasure(page);
  },
);

Then(
  "подсказки кнопки {string} сохраняют контраст при наведении",
  async ({ page }, testId: string) => {
    const button = page.getByTestId(testId);
    await button.hover();
    await expect
      .poll(() => button.evaluate((el) => el.matches(":hover")), {
        timeout: 5_000,
      })
      .toBe(true);
    const rows = (await measureHints(page)).filter(
      (row) => row.buttonTestId === testId,
    );
    await test.info().attach(`kbd-hint-hover-${testId}`, {
      body: JSON.stringify(rows, null, 2),
      contentType: "application/json",
    });
    expect(rows.length, `подсказка кнопки ${testId} в hover`).toBeGreaterThan(
      0,
    );
    expect(
      rows.filter((row) => row.contrast < 4.5),
      `контраст подсказки ${testId} при наведении: ${JSON.stringify(rows)}`,
    ).toEqual([]);
  },
);

When("эмулируется coarse-указатель как primary", async ({ page }) => {
  const session = await page.context().newCDPSession(page);
  await session.send("Emulation.setEmulatedMedia", {
    features: [{ name: "pointer", value: "coarse" }],
  });
  await session.send("Emulation.setTouchEmulationEnabled", {
    enabled: true,
    maxTouchPoints: 1,
  });
});

Then("видимых подсказок хоткеев на экране нет", async ({ page }) => {
  const rows = await measureHints(page);
  expect(
    rows,
    `при coarse-указателе подсказки скрыты правилом класса: ${JSON.stringify(rows)}`,
  ).toEqual([]);
});
