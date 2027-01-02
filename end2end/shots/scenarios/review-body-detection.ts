/**
 * Card-kind detection for the pinned lesson walks: the question-side
 * markers in probe order, the first-visible helpers, and the
 * settled-kind detector every walk shares.
 */
import { type Locator, type Page } from "@playwright/test";

import type { LessonKind } from "../pin.ts";

/** Clicks the first of the given test ids that is on screen. */
export async function clickFirstVisible(
  page: Page,
  testIds: readonly string[],
  timeout = 1_500,
): Promise<string | null> {
  for (const id of testIds) {
    const locator = page.getByTestId(id);
    // isVisible() returns immediately (ignores timeouts) — a mounting
    // card would read as absent. waitFor actually waits.
    const visible = await locator
      .waitFor({ state: "visible", timeout })
      .then(() => true)
      .catch(() => false);
    if (visible) {
      // WASM can re-render the card between the visibility probe and
      // the click. A lost click is a miss, not a failed capture — the
      // caller moves on to the next control.
      try {
        await locator.click({ timeout: 3_000 });
        return id;
      } catch {
        continue;
      }
    }
  }
  return null;
}

/**
 * The marker of the PhraseListen card. Checked inside an already matched
 * `quiz` — the card carries quiz option buttons too, and a first-position
 * probe would cost every other card the full miss timeout.
 */
const PHRASE_LISTEN_MARKER = '[data-testid="phrase-audio-player"]';

/** The question kinds of the review body, in the order the walk checks them. */
export const QUESTION_MARKERS: ReadonlyArray<readonly [LessonKind, string]> = [
  // A grammar quiz renders the same quiz option buttons as a plain quiz;
  // its base-word line is the discriminator, so it must be probed first.
  ["grammar-quiz", '[data-testid="lesson-grammar-base-word"]'],
  // The example recall card owns its reveal control and advances with its
  // own binary self-assessment — no other kind carries these markers.
  ["example", '[data-testid="lesson-example-reveal"]'],
  ["quiz", 'button[data-testid^="quiz-option-"]'],
  ["yesno", '[data-testid="yesno-yes-btn"]'],
  ["audio-recall", '[data-testid="audio-recall-play-btn"]'],
  ["counter-bindings", '[data-testid="counter-binding-front"]'],
  ["normal", '[data-testid="lesson-show-answer-btn"]'],
  // Last: a known interactive kind must win when selectors overlap, so
  // every non-writing card pays no extra probe — a writing card alone
  // waits out the seven misses above (~14 s) before its own hit. Class
  // selector: the drawing practice mounts without a test_id
  // (KanjiDrawingPractice defaults to an empty test_id and
  // WritingCard passes none), so the canvas carries no testid — the
  // same marker lesson-reading-quiz uses.
  ["writing", '[data-testid="kanji-constructor-bank"]'],
];

/** Waits for a locator to be visible; a miss is not an assertion failure. */
export async function isVisible(
  locator: Locator,
  timeout: number,
): Promise<boolean> {
  try {
    await locator.waitFor({ state: "visible", timeout });
    return true;
  } catch {
    return false;
  }
}

async function firstVisible(
  page: Page,
  selector: string,
  timeout = 2_000,
): Promise<Locator | null> {
  const locator = page.locator(selector).first();
  const visible = await locator
    .waitFor({ state: "visible", timeout })
    .then(() => true)
    .catch(() => false);
  return visible ? locator : null;
}

/**
 * The kind of a card by its markers — one rule for every detector: the
 * first marker of `QUESTION_MARKERS` that matches names the kind, and a
 * matched `quiz` is a `phrase-listen` when the listen player is on screen
 * too (the card carries quiz option buttons).
 */
async function kindFromMarkers(
  matches: (selector: string) => Promise<boolean>,
): Promise<LessonKind> {
  for (const [name, selector] of QUESTION_MARKERS) {
    if (!(await matches(selector))) continue;
    if (name !== "quiz") return name;
    return (await matches(PHRASE_LISTEN_MARKER)) ? "phrase-listen" : "quiz";
  }
  return "unknown";
}

/**
 * The kind of the current card, "unknown" when no marker matches. Waits
 * out a missing marker (2 s each) — for a card known to be mounted.
 */
export async function detectKind(page: Page): Promise<LessonKind> {
  return await kindFromMarkers(
    async (selector) => (await firstVisible(page, selector)) !== null,
  );
}

/**
 * The kind on screen right now, "unknown" when nothing matched — no
 * waiting: for walks that settle the card themselves and cannot afford
 * a miss timeout per marker.
 */
export async function detectKindNow(page: Page): Promise<LessonKind> {
  return await kindFromMarkers(async (selector) =>
    page
      .locator(selector)
      .first()
      .isVisible()
      .catch(() => false),
  );
}

/** The settle time before a fresh card is probed: it mounts a moment after the advance click. */
export const CARD_SETTLE_MS = 700;
/** Probes for a card that has not named itself yet: an unmounted card reads "unknown". */
const UNKNOWN_PROBES = 3;

/**
 * The kind of the mounted card; "unknown" only after the card had time to
 * mount. The shared detector of every pinned walk — a card that mounts a
 * moment after the advance click reads "unknown" for the first probe.
 */
export async function settledKind(page: Page): Promise<LessonKind> {
  for (let probe = 0; probe < UNKNOWN_PROBES; probe += 1) {
    await page.waitForTimeout(CARD_SETTLE_MS);
    const kind = await detectKindNow(page);
    if (kind !== "unknown") return kind;
  }
  return "unknown";
}
