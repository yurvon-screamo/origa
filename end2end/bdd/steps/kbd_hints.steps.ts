import { expect } from "@playwright/test";

import { test, Then, When } from "../fixtures";
import { captureEvidence } from "../../helpers/evidence";
import { measureHints, type HintMeasure } from "../../helpers/kbd-hint-measure";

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
