import type { Page } from "@playwright/test";

import { descriptors } from "../inventory.generated.ts";
import { LOCAL_CDN_PORT } from "../config.ts";
import {
  expectPinnedGoals,
  expectPinnedHand,
  pinnedLessonRoute,
  requiredExpect,
  requiredPin,
  type LessonKind,
} from "../pin.ts";
import type { ShotScenario } from "../scenario.ts";
import { detectKind } from "./review-body.ts";

/**
 * The kanji reading quiz (multi-select) in the review body, answered
 * LENIENTLY on purpose (issue #822): the correct options are resolved
 * from the CDN kanji dictionary and a strict subset (≥50%, none wrong)
 * is selected, so the capture shows the «зачтено, но не все чтения»
 * message with the missed list and the kanji name box — the exact states
 * the issue is about.
 *
 * The `due-corpus` preset makes the kanji cards due (everything else is
 * pushed out), so the lesson body is kanji only. Which view a kanji gets
 * is the lesson randomizer's draw (reading quiz / meaning quiz / yesno / writing
 * / normal), and the writing card cannot be advanced past — so the hand
 * is pinned: the scenario's `lessonSeed` fixes the hand, one walk
 * takes the lenient quiz and then goes on to the writing card, and a
 * hand that lacks either fails as a drift (no rerolls). A quiz without
 * a lenient state (a single-reading kanji, a dictionary over-match) is
 * not an error: it is answered and the walk goes on.
 */
const PIN_GOALS: ReadonlySet<string> = new Set(["lenient-quiz", "writing"]);

export const lessonReadingQuizScenario: ShotScenario = {
  ...descriptors["lesson-reading-quiz"],
  async run({ page }, sink) {
    const pin = requiredPin("lesson-reading-quiz");
    const order = requiredExpect(pin, "lesson-reading-quiz");
    await page.goto(pinnedLessonRoute(pin));
    await page
      .getByTestId("lesson-page")
      .waitFor({ state: "visible", timeout: 90_000 });

    const walk: KanjiWalk = {
      page,
      sink,
      captured: new Set<string>(),
      seen: [],
    };
    for (let card = 1; card <= order.withinCards; card += 1) {
      if (await walkStep(walk)) break;
    }
    expectPinnedHand(walk.seen, order, "lesson-reading-quiz");
    expectPinnedGoals(walk.captured, PIN_GOALS, order.withinCards);
  },
};

/** What one walk of the kanji hand carries between its cards. */
interface KanjiWalk {
  page: Page;
  sink: { shot(name: string, options?: { marker?: string }): Promise<unknown> };
  captured: Set<string>;
  seen: LessonKind[];
}

/**
 * Answers a card with one control and, when they differ, a second on the
 * answer side. A held feedback screen has one control only: clicking it
 * twice would wait out the second click on a button that is not there.
 */
async function answerWith(
  page: Page,
  revealId: string,
  advanceId: string,
): Promise<void> {
  await page
    .getByTestId(revealId)
    .click({ timeout: 4_000 })
    .catch(() => undefined);
  await page.waitForTimeout(600);
  if (advanceId !== revealId) {
    await page
      .getByTestId(advanceId)
      .click({ timeout: 4_000 })
      .catch(() => undefined);
    await page.waitForTimeout(400);
  }
}

/** The markers of the other formats and the control on their answer side. */
async function formatControl(
  page: Page,
): Promise<readonly [string, string] | null> {
  const pairs = [
    ["quiz-option-0", "lesson-card-next-btn"],
    ["yesno-no-btn", "lesson-card-next-btn"],
    ["audio-recall-reveal-btn", "audio-recall-know-btn"],
    ["lesson-show-answer-btn", "lesson-rating-btn-again"],
    ["lesson-card-next-btn", "lesson-card-next-btn"],
  ] as const;
  for (const pair of pairs) {
    if (
      await page
        .getByTestId(pair[0])
        .isVisible()
        .catch(() => false)
    )
      return pair;
  }
  return null;
}

/**
 * Answers one card of the kanji hand. Returns true when the walk must
 * stop: the writing card has no advance, and the lesson is over.
 */
async function walkStep(walk: KanjiWalk): Promise<boolean> {
  const { page } = walk;
  const visible = (testId: string): Promise<boolean> =>
    page
      .getByTestId(testId)
      .isVisible()
      .catch(() => false);
  const advance = async (): Promise<void> => {
    await page.waitForTimeout(400);
    await page
      .getByTestId("lesson-card-next-btn")
      .click({ timeout: 4_000 })
      .catch(() => undefined);
    await page.waitForTimeout(400);
  };

  if (await visible("lesson-complete-screen")) return true;

  // The target: the multi-select reading quiz.
  if (await visible("quiz-submit-btn")) {
    walk.seen.push("quiz");
    console.log(`[shots] card: kind=quiz`);
    if (await captureReadingQuiz(page, walk.sink)) {
      walk.captured.add("lenient-quiz");
      await advance();
    }
    return false;
  }

  // The writing card (stroke practice): capture it once — the corner
  // stroke-progress label and the drawing canvas are lesson-card UI
  // this catalog otherwise misses (variation:lesson-review-body-writing,
  // task #1768). The canvas carries data-testid="writing-practice-canvas"
  // (the writing card's practice prefix). No advance past it: the walk
  // ends here.
  if (
    await page
      .getByTestId("writing-practice-canvas")
      .isVisible()
      .catch(() => false)
  ) {
    walk.seen.push("writing");
    console.log(`[shots] card: kind=writing, the walk ends here`);
    await page.waitForTimeout(700);
    await assertLargeWritingCanvas(page);
    await walk.sink.shot("writing-card", {
      marker: "writing-practice-canvas",
    });
    walk.captured.add("writing");
    return true;
  }

  const kind = await detectKind(page);
  walk.seen.push(kind);
  console.log(`[shots] card: kind=${kind}`);

  // Every other format is a pair of controls: a marker and the button
  // that takes the walk past the card. One detector chooses the pair.
  const control = await formatControl(page);
  if (control) {
    await answerWith(page, control[0], control[1]);
    return false;
  }
  await page.waitForTimeout(700);
  return false;
}

/**
 * uwuwu#2253 acceptance geometry, pinned at capture time: on a desktop
 * viewport the lesson writing canvas must fill the card instead of the
 * old 320px square in 65-80% emptiness. One agreed triple (task body,
 * slice 2): side >= 430px at 1280x800, height share >= 60% and area
 * share >= 25% of the card's INNER area (outer rect minus the computed
 * paddings of `lesson-card-root`). Mobile is exempt: there the canvas
 * legitimately equals the card content width (~319px).
 */
async function assertLargeWritingCanvas(page: Page): Promise<void> {
  const viewport = page.viewportSize();
  if (!viewport || viewport.width < 1024) {
    console.log(
      `[shots] writing canvas geometry skipped: viewport ${viewport ? `${viewport.width}x${viewport.height}` : "unknown"} is below the desktop width — not checked, not passed`,
    );
    return;
  }
  // Error branch (art unavailable) renders a taller card without
  // controls — measuring it would skew the shares and hide a broken
  // corpus contour. Fail loud instead; the BDD gate carries the same
  // check for CI. uwuwu#2253.
  const errorVisible = await page
    .getByTestId("writing-practice-progress")
    .isVisible()
    .catch(() => false);
  if (errorVisible) {
    throw new Error(
      "writing canvas geometry (#2253): kanji art unavailable (error branch) — " +
        "the corpus mirror must serve the pinned writing kanji SVG " +
        "(kanji_animations/食.svg in end2end/cdn-manifest.txt for CI)",
    );
  }
  const probe = await page.evaluate(() => {
    const canvas = document.querySelector(
      '[data-testid="writing-practice-canvas"]',
    );
    const card = document.querySelector('[data-testid="lesson-card-root"]');
    if (!canvas || !card) return null;
    const c = canvas.getBoundingClientRect();
    const r = card.getBoundingClientRect();
    const pad = getComputedStyle(card);
    const innerWidth =
      r.width -
      Number.parseFloat(pad.paddingLeft) -
      Number.parseFloat(pad.paddingRight);
    const innerHeight =
      r.height -
      Number.parseFloat(pad.paddingTop) -
      Number.parseFloat(pad.paddingBottom);
    return {
      width: c.width,
      height: c.height,
      innerWidth,
      innerHeight,
    };
  });
  if (!probe) {
    throw new Error(
      "writing canvas geometry: writing-practice-canvas or lesson-card-root not rendered",
    );
  }
  // Width and height are measured separately: the squashed-canvas
  // regression (explicit height overriding aspect-ratio, plan slice 2)
  // keeps the width while the height collapses — deriving every share
  // from the width squared would pass it green.
  const minSide = Math.min(probe.width, probe.height);
  const heightShare = probe.height / probe.innerHeight;
  const areaShare =
    (probe.width * probe.height) / (probe.innerWidth * probe.innerHeight);
  // The 430px floor was derived at 1280x800 from the 54svh ceiling;
  // derive the expectation from the ACTUAL viewport height instead of
  // assuming the harness height, and say so when it differs.
  const expectedSide = Math.min(460, Math.round(0.54 * viewport.height));
  if (viewport.height !== 800) {
    console.log(
      `[shots] writing canvas geometry: viewport height ${viewport.height} != 800 — deriving the side threshold from it (expected >= ${expectedSide}px)`,
    );
  }
  const context =
    `canvas ${probe.width.toFixed(1)}x${probe.height.toFixed(1)}px in ` +
    `${probe.innerWidth.toFixed(0)}x${probe.innerHeight.toFixed(0)} inner card ` +
    `at ${viewport.width}x${viewport.height}`;
  const fail = (what: string, value: number, threshold: number | string) => {
    throw new Error(
      `writing canvas geometry (#2253): ${what} is ${value.toFixed(1)}, ` +
        `violates the ${threshold} acceptance threshold (${context})`,
    );
  };
  if (Math.abs(probe.width - probe.height) > 2) {
    fail(
      "canvas squareness |width-height| (px)",
      Math.abs(probe.width - probe.height),
      "<= 2 (the canvas is square; a squashed height is the known regression)",
    );
  }
  if (minSide < expectedSide - 2) {
    fail("canvas min side (px)", minSide, `>= ${expectedSide - 2}`);
  }
  if (viewport.height === 800 && minSide < 430) {
    fail("canvas min side at 800px viewport height (px)", minSide, ">= 430");
  }
  if (heightShare < 0.6)
    fail("height share (height/innerHeight)", heightShare, ">= 0.60");
  if (areaShare < 0.25) fail("area share", areaShare, ">= 0.25");
  console.log(
    `[shots] writing canvas geometry ok: ${probe.width.toFixed(0)}x${probe.height.toFixed(0)}px ` +
      `heightShare=${heightShare.toFixed(2)} areaShare=${areaShare.toFixed(2)} at ${viewport.width}x${viewport.height}`,
  );
}

interface KanjiEntry {
  kanji: string;
  on_readings: string[];
  kun_readings: string[];
}

let kanjiDict: KanjiEntry[] | null = null;

async function loadKanjiDict(page: Page): Promise<KanjiEntry[]> {
  if (kanjiDict) return kanjiDict;
  // The same corpus the bundle reads: the local server on the
  // configured corpus port (config.ts LOCAL_CDN_PORT — a developer
  // machine may run its own service on the default 8080, hence the
  // E2E_CDN_PORT override), the production CDN otherwise.
  for (const base of [
    `http://localhost:${LOCAL_CDN_PORT}`,
    "https://s3.origa.uwuwu.net",
  ]) {
    const entries = await page.evaluate(async (url) => {
      try {
        const res = await fetch(url);
        if (!res.ok) return null;
        return (await res.json()).kanji as KanjiEntry[];
      } catch {
        return null;
      }
    }, `${base}/dictionary/kanji.json`);
    if (entries) {
      kanjiDict = entries;
      return entries;
    }
  }
  throw new Error("the kanji dictionary is not reachable from the page");
}

async function captureReadingQuiz(
  page: Page,
  sink: {
    shot(name: string, options?: { marker?: string }): Promise<unknown>;
  },
): Promise<boolean> {
  // The quiz renders the kanji through DisplayText with a dedicated
  // test id (`lesson-quiz-kanji`, quiz_card.rs).
  const kanji = (
    (await page.getByTestId("lesson-quiz-kanji").textContent()) ?? ""
  ).trim();
  const dict = await loadKanjiDict(page);
  const entry = dict.find((k) => k.kanji === kanji);
  // The quiz options: the correct ones are this kanji's readings; the
  // distractors are readings of OTHER kanji, excluded from the target
  // set by the generator — so the dictionary lookup is exact.
  const readings = new Set(
    entry ? [...entry.on_readings, ...entry.kun_readings] : [],
  );

  const count = await page.locator('[data-testid^="quiz-option-"]').count();
  const correctIdxs: number[] = [];
  for (let i = 0; i < count; i++) {
    const raw =
      (await page.getByTestId(`quiz-option-${i}`).textContent()) ?? "";
    const text = raw.replace(/[\s0-9[\]]/g, "");
    if (readings.has(text)) correctIdxs.push(i);
  }

  // A strict subset with ≥50% of the correct readings → the lenient
  // pass: green «зачтено», the missed list, the kanji name box. A
  // single-reading kanji has no lenient state (any correct pick is
  // perfect) — answer it and let the walk go on.
  if (correctIdxs.length < 2) {
    console.log(
      "[shots] single-reading kanji — no lenient state, answering and moving on",
    );
    await answerPerfectly(page, correctIdxs);
    return false;
  }
  const toSelect = correctIdxs.slice(0, Math.ceil(correctIdxs.length / 2));
  for (const idx of toSelect) {
    await page
      .getByTestId(`quiz-option-${idx}`)
      .click({ timeout: 5_000 })
      .catch(() => {});
    await page.waitForTimeout(150);
  }

  await page.waitForTimeout(500);
  await sink.shot("quiz-question", { marker: "lesson-page" });

  await page.getByTestId("quiz-submit-btn").click({ timeout: 8_000 });
  await page
    .getByTestId("lesson-card-next-btn")
    .waitFor({ state: "visible", timeout: 20_000 })
    .catch(() => undefined);
  await page.waitForTimeout(700);

  // The scenario's whole point is the LENIENT pass state (#822): the
  // result body (uwuwu#2994 — the marked options grid, no verdict
  // strip) shows the missed readings as dashed ✓ tiles and no struck
  // tile. A dictionary over-match (the generator caps the correct
  // options, so a distractor can share a dict reading) yields a
  // partial state instead — that run is not the state this scenario
  // documents: advance and go on.
  await page
    .getByTestId("quiz-result-body")
    .waitFor({ state: "visible", timeout: 10_000 });
  const marks = await resultMarks(page);
  const lenient =
    marks.missed > 0 && marks.struck === 0 && marks.strip === 0;
  if (!lenient) {
    console.log(
      `[shots] not a lenient state (tiles ${marks.total}, missed ${marks.missed}, struck ${marks.struck}), moving on`,
    );
    await page
      .getByTestId("lesson-card-next-btn")
      .click({ timeout: 8_000 })
      .catch(() => undefined);
    return false;
  }
  await sink.shot("quiz-answer", { marker: "lesson-page" });
  return true;
}

/** Submits the given options and advances past the result. */
async function answerPerfectly(
  page: Page,
  optionIdxs: number[],
): Promise<void> {
  for (const idx of optionIdxs) {
    await page
      .getByTestId(`quiz-option-${idx}`)
      .click({ timeout: 5_000 })
      .catch(() => {});
  }
  await page.getByTestId("quiz-submit-btn").click({ timeout: 8_000 });
  await page.waitForTimeout(700);
  await page
    .getByTestId("lesson-card-next-btn")
    .click({ timeout: 8_000 })
    .catch(() => undefined);
}

/** Result tiles by mark, plus the count of verdict strips (0 is the contract). */
async function resultMarks(page: Page): Promise<{
  total: number;
  missed: number;
  struck: number;
  strip: number;
}> {
  return await page.evaluate(() => {
    const tiles = [...document.querySelectorAll('[data-testid^="quiz-option-result-"]')];
    const withClass = (name: string): number =>
      tiles.filter((el) => el.classList.contains(name)).length;
    return {
      total: tiles.length,
      missed: withClass("quiz-option-missed"),
      struck: withClass("quiz-option-struck"),
      strip: document.querySelectorAll('[data-testid="quiz-feedback-strip"]').length,
    };
  });
}
