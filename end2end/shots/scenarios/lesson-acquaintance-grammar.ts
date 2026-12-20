import { expect, type Page } from "@playwright/test";

import { descriptors } from "../inventory.generated.ts";
import { pinnedLessonRoute, requiredPin, type LessonPin } from "../pin.ts";
import type { ShotScenario } from "../scenario.ts";

/**
 * The answer side of a grammar slide inside the acquaintance hand.
 *
 * The seeded hand of the acquaintance-hand preset holds word, kanji, grammar and
 * counter slides; the training rotates them until each meets its
 * criterion. The walk reveals every answer and keeps the one with the
 * grammar details toggle — the «Подробнее» trigger that issue #822
 * centered (it used to be pinned left by a text-left wrapper).
 *
 * 8KdX3bW3dt: the grammar cards are voiced now (header audio button in
 * the presentation and in the training), so the walk also keeps the
 * grammar presentation slide with its button.
 */
export const lessonAcquaintanceGrammarScenario: ShotScenario = {
  ...descriptors["lesson-acquaintance-grammar"],
  async run({ page }, sink) {
    const pin = requiredPin("lesson-acquaintance-grammar");
    await page.goto(pinnedLessonRoute(pin));
    await page
      .getByTestId("lesson-page")
      .waitFor({ state: "visible", timeout: 90_000 });

    // The hand appears after the lesson data prep — allow a long window.
    const hand = page.getByTestId("acquaintance-view");
    await hand.waitFor({ state: "visible", timeout: 180_000 });

    // Presentation → «Дальше» until the training takes over. The grammar
    // slide of the hand is captured on the way — the screen the markdown
    // layout bug report (task VwvKYcJQHp) was about: example fences with
    // phantom empty lines and the nuances blob.
    const next = page.getByTestId("acquaintance-next-btn");
    let presentationShot = false;
    for (let index = 0; index < 12; index++) {
      const training = await page
        .getByTestId("acquaintance-training")
        .isVisible({ timeout: 1_000 })
        .catch(() => false);
      if (training) break;
      // The grammar slide carries the header audio button since
      // 8KdX3bW3dt (autoplay + replay of the pattern), and it is the
      // screen the markdown layout bug report (task VwvKYcJQHp) was
      // about — capture it whenever the hand shows it.
      if (
        !presentationShot &&
        (await page
          .getByTestId("acquaintance-grammar-slide")
          .isVisible()
          .catch(() => false))
      ) {
        await waitForGrammarSlideReady(page);
        // The pinned hand deals this grammar card first; a frame of
        // any other card is a drift, never a silent substitution. The
        // card id rides on the slide container (`acquaintance-slide`).
        await expectPinnedGrammarCard(
          page,
          "acquaintance-slide",
          pin,
          "lesson-acquaintance-grammar",
        );
        // Full page: the nuances list sits below the fold — the
        // structured rendering (the VwvKYcJQHp fix) must be visible
        // in the shot. The readiness wait above gates the frame: the
        // slide mounts before the dictionary resolves, and a frame
        // taken in that window shifts a line of the example block
        // (measured between seed-search runs, #2844).
        await sink.shot("grammar-presentation", {
          fullPage: true,
          marker: "acquaintance-view",
        });
        presentationShot = true;
      }
      await next.click({ timeout: 2_000 }).catch(() => undefined);
      await page.waitForTimeout(500);
    }
    if (!presentationShot) {
      console.log(
        "[shots] no grammar presentation slide captured, visible test ids:",
        JSON.stringify(await visibleTestIds(page)),
      );
    }
    expect(
      presentationShot,
      "the hand must show the grammar presentation slide",
    ).toBe(true);

    // Training rounds: reveal each answer; keep the grammar one,
    // rate «помню» to move the rotation forward. The whole training
    // body unmounts for a moment between the cards of the hand —
    // a bare «not visible» there is a transition, not the end; the
    // only real ends are the hand-closed screens. The scenario is
    // done as soon as the grammar answer is captured.
    const completed = page
      .getByTestId("acquaintance-completed")
      .or(page.getByTestId("lesson-complete-screen"));
    let grammarShot = false;
    let idleChecks = 0;
    for (let index = 0; index < 120 && !grammarShot; index++) {
      if (await completed.isVisible().catch(() => false)) {
        console.log(`[shots] round ${index}: the hand is closed`);
        break;
      }
      const training = await page
        .getByTestId("acquaintance-training")
        .isVisible()
        .catch(() => false);
      if (!training) {
        await page.waitForTimeout(800);
        if (++idleChecks > 15) {
          console.log(`[shots] round ${index}: training did not come back`);
          break;
        }
        continue;
      }
      idleChecks = 0;
      const reveal = page.getByTestId("acquaintance-reveal-btn");
      if (!(await reveal.isVisible().catch(() => false))) {
        await page.waitForTimeout(600);
        if (++idleChecks > 15) {
          console.log(`[shots] round ${index}: the reveal did not come back`);
          break;
        }
        continue;
      }
      await reveal.click({ timeout: 3_000 }).catch(() => undefined);
      const answer = page.getByTestId("acquaintance-training-answer");
      await answer
        .waitFor({ state: "visible", timeout: 4_000 })
        .catch(() => undefined);

      if (
        await page
          .getByTestId("acquaintance-grammar-details")
          .isVisible()
          .catch(() => false)
      ) {
        // The training rotation must deal the pinned grammar card
        // first as well — proved on the training container's card id
        // before any grammar frame is written.
        await expectPinnedGrammarCard(
          page,
          "acquaintance-training",
          pin,
          "lesson-acquaintance-grammar",
        );
        await waitForGrammarFrontReady(page);
        await sink.shot("grammar-answer", { marker: "acquaintance-training" });

        // The expanded «Подробнее» body: the unified section frames
        // (Примеры/Нюансы/Совет) with the single title underline.
        // The toggle is the first button of the details container —
        // the same GrammarDetailsExpand the lesson answer renders.
        const detailsToggle = page
          .getByTestId("acquaintance-grammar-details")
          .locator("button")
          .first();
        await detailsToggle.click({ timeout: 3_000 }).catch(() => undefined);
        // The capture must show the EXPANDED body: assert a section
        // frame rendered, else the shot would silently duplicate
        // the collapsed grammar-answer screen.
        await expect(
          page
            .getByTestId("acquaintance-grammar-details")
            .locator(".grammar-detail-section")
            .first(),
        ).toBeVisible({ timeout: 5_000 });
        await waitForGrammarFrontReady(page);
        await sink.shot("grammar-details", {
          fullPage: true,
          marker: "acquaintance-grammar-details",
        });
        grammarShot = true;
        break;
      }

      const rating = page.getByTestId("acquaintance-rating-remember");
      if (!(await rating.isVisible().catch(() => false))) continue;
      await rating.click({ timeout: 2_000 }).catch(() => undefined);
      await answer
        .waitFor({ state: "hidden", timeout: 3_000 })
        .catch(() => undefined);
    }

    if (!grammarShot) {
      console.log(
        "[shots] no grammar slide captured, visible test ids:",
        JSON.stringify(await visibleTestIds(page)),
      );
    }
    expect(grammarShot, "the hand must contain a grammar slide").toBe(true);
  },
};

/**
 * Proves the stage deals the pin's grammar card: the card id rides on
 * the stage container (`data-card-id` of `acquaintance-slide` in the
 * presentation, of `acquaintance-training` in the training). A seed
 * whose first grammar card is any other card is a drift — the seed
 * must be re-picked, never the card substituted silently.
 */
async function expectPinnedGrammarCard(
  page: Page,
  stageTestId: string,
  pin: LessonPin,
  scenarioId: string,
): Promise<void> {
  const expected = pin.acquaintance?.grammarCardId;
  if (expected === undefined) {
    throw new Error(
      `${scenarioId} carries no acquaintance pin — re-pin (end2end/AGENTS.md, «Fixed lesson hands»)`,
    );
  }
  const actual = await page
    .getByTestId(stageTestId)
    .getAttribute("data-card-id");
  if (actual !== expected) {
    throw new Error(
      `pinned lesson drifted: ${scenarioId} ${stageTestId} deals card ${actual ?? "(none)"}, pin orders ${expected} — re-pin (end2end/AGENTS.md, «Fixed lesson hands»)`,
    );
  }
}

/**
 * The presentation counterpart of the training-front gate below: the
 * grammar slide is MarkdownText, not TranslatorText — no tokens and
 * no spinner test id inside it. Its furigana lands block by block
 * after the dictionary resolves, and a full-page frame taken
 * mid-transition is the same screen at a different height between
 * runs (measured, #2844: one example line plain, the next already
 * ruby-annotated). The ready branch is positive: ruby markup exists
 * only once furigana applied. The frame waits for ruby in the FIRST
 * paragraph of the examples block — the settle measured between
 * runs leaves exactly that paragraph plain while later lines are
 * already annotated, so a slide-wide count cannot tell the states
 * apart — then for the ruby count inside the slide to settle (the
 * content is static, so a stable count is the settled layout).
 * Assumption, named: the pinned card's first example paragraph
 * carries furigana-able text (true for the pinned card, measured);
 * a re-pin onto a card without kanji there fails at the first-ruby
 * wait below with the assumption named in the error — not at the
 * settle deadline, which is reachable only once a first ruby is
 * already visible. The settle loop is deadline-bounded (60 s): an
 * oscillating count fails loudly instead of spinning to the capture
 * budget. Under load the 45 s ruby waits can time out before any
 * frame — recapture on a quiet machine (same remedy as the training
 * gate's budget above the product's 30 s).
 * Raw CSS selectors for p/ruby, same sanction as the token
 * selectors below (no test ids on ruby markup).
 */
async function waitForGrammarSlideReady(page: Page): Promise<void> {
  const slide = page.getByTestId("acquaintance-grammar-slide");
  await expect(slide).toBeVisible({ timeout: 30_000 });
  const examples = slide.getByTestId("acquaintance-grammar-examples");
  try {
    await examples
      .locator("p")
      .first()
      .locator("ruby")
      .first()
      .waitFor({ state: "visible", timeout: 45_000 });
  } catch {
    throw new Error(
      "the grammar slide examples carry no ruby in the first paragraph within 45s — either the pinned card has no furigana-able text there (re-pin assumption, see the gate comment) or the dictionary warm-up is slow under load; recapture on a quiet machine before widening the gate",
    );
  }
  const deadline = Date.now() + 60_000;
  let lastCount = -1;
  let stablePolls = 0;
  while (stablePolls < 4) {
    if (Date.now() > deadline) {
      throw new Error(
        "the grammar slide ruby count never settled within 60s — furigana still landing or oscillating; recapture on a quiet machine",
      );
    }
    const count = await slide.locator("ruby").count();
    if (count === lastCount && count > 0) {
      stablePolls += 1;
    } else {
      stablePolls = 0;
      lastCount = count;
    }
    if (stablePolls < 4) {
      await page.waitForTimeout(250);
    }
  }
}

/**
 * Waits out the dictionary inside the grammar training front before a
 * frame: the front mounts before the token translator resolves, so it
 * shows the "Загрузка словарей…" spinner (or its plain fallback) while
 * the answer side is already revealed. A frame taken after a blind
 * pause proves that placeholder, not the screen (origa#2836).
 *
 * The spinner budget sits above the product dictionary budget (30 s),
 * so an expired warm-up fails on the token gate instead of racing the
 * spinner count: absence of the spinner alone also passes on the
 * plain fallback, and tokens exist only in the ready branch. A raw
 * CSS selector is sanctioned here: the tokens carry no data-testid,
 * and the front's `TranslatorText` call passes no test id either.
 */
async function waitForGrammarFrontReady(page: Page): Promise<void> {
  const front = page.getByTestId("acquaintance-training-front");
  // Anchor the front first: until it mounts, the nested spinner
  // locator matches nothing and the count gate would pass vacuously
  // without spending any of its budget.
  await expect(front).toBeVisible({ timeout: 30_000 });
  await expect(front.getByTestId("translator-dict-loading")).toHaveCount(0, {
    timeout: 45_000,
  });
  await expect(front.locator(".token-word, .token-plain").first()).toBeVisible({
    timeout: 30_000,
  });
}

/** The test ids the page currently renders. */
async function visibleTestIds(page: Page): Promise<string[]> {
  return await page.evaluate(() =>
    Array.from(document.querySelectorAll("[data-testid]"))
      .map((element) => element.getAttribute("data-testid") ?? "")
      .filter(Boolean)
      .slice(0, 60),
  );
}
