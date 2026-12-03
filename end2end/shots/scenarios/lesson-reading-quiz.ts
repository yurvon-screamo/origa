import type { Page } from "@playwright/test";

import { descriptors } from "../catalog.ts";
import { LOCAL_CDN_PORT } from "../config.ts";
import {
  expectPinnedGoals,
  expectPinnedHand,
  pinnedLessonRoute,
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
 * is the scheduler's draw (reading quiz / meaning quiz / yesno / writing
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
    const pin = this.lessonSeed;
    if (pin === undefined) {
      throw new Error("lesson-reading-quiz requires a lesson pin");
    }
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
    for (let card = 1; card <= pin.expect.withinCards; card += 1) {
      if (await walkStep(walk)) break;
    }
    expectPinnedHand(walk.seen, pin.expect);
    expectPinnedGoals(walk.captured, PIN_GOALS, pin.expect.withinCards);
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
  // this catalog otherwise misses. Class selector: the writing card
  // mounts the practice without a test_id, so the canvas carries no
  // testid — the same marker the coverage row names as its source
  // (variation:lesson-review-body-writing, task #1768). No advance
  // past it: the walk ends here.
  if (
    await page
      .locator("canvas.kanji-drawing-canvas")
      .isVisible()
      .catch(() => false)
  ) {
    walk.seen.push("writing");
    console.log(`[shots] card: kind=writing, the walk ends here`);
    await page.waitForTimeout(700);
    await walk.sink.shot("writing-card", {
      marker: "css=canvas.kanji-drawing-canvas",
    });
    walk.captured.add("writing");
    return true;
  }

  const kind = (await detectKind(page)) ?? "unknown";
  walk.seen.push(kind);
  console.log(`[shots] card: kind=${kind}`);

  // Meaning quiz (single-select): answer, take the Next.
  if (await visible("quiz-option-0")) {
    await page
      .getByTestId("quiz-option-0")
      .click({ timeout: 4_000 })
      .catch(() => undefined);
    await page.waitForTimeout(600);
    await page
      .getByTestId("lesson-card-next-btn")
      .click({ timeout: 4_000 })
      .catch(() => undefined);
    await page.waitForTimeout(400);
    return false;
  }

  // Yes/no card.
  if (await visible("yesno-no-btn")) {
    await page
      .getByTestId("yesno-no-btn")
      .click({ timeout: 4_000 })
      .catch(() => undefined);
    await page.waitForTimeout(600);
    await advance();
    return false;
  }

  // Audio recall.
  if (await visible("audio-recall-reveal-btn")) {
    await page
      .getByTestId("audio-recall-reveal-btn")
      .click({ timeout: 4_000 })
      .catch(() => undefined);
    await page.waitForTimeout(600);
    await page
      .getByTestId("audio-recall-know-btn")
      .click({ timeout: 4_000 })
      .catch(() => undefined);
    await page.waitForTimeout(400);
    return false;
  }

  // Normal card: reveal, rate.
  if (await visible("lesson-show-answer-btn")) {
    await page
      .getByTestId("lesson-show-answer-btn")
      .click({ timeout: 4_000 })
      .catch(() => undefined);
    await page.waitForTimeout(600);
    await page
      .getByTestId("lesson-rating-btn-again")
      .click({ timeout: 4_000 })
      .catch(() => undefined);
    await page.waitForTimeout(400);
    return false;
  }

  // Held on the feedback card — advance.
  if (await visible("lesson-card-next-btn")) {
    await advance();
    return false;
  }
  await page.waitForTimeout(700);
  return false;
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
  // ledger strip (task 3SekkMiYYW) shows «Нестрогий зачёт» with the
  // missed readings as dashed rows. A dictionary over-match (the
  // generator caps the correct options, so a distractor can share a
  // dict reading) yields a partial state instead — that run is not
  // the state this scenario documents: advance and go on.
  const stripText =
    (await page
      .getByTestId("quiz-feedback-strip")
      .textContent()
      .catch(() => "")) ?? "";
  if (!stripText.includes("Нестрогий зачёт")) {
    console.log(
      `[shots] not a lenient state (${stripText.slice(0, 40)}...), moving on`,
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
