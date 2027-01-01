import type { Page } from "@playwright/test";

import { descriptors } from "../inventory.generated.ts";
import { quizOptionLabel } from "../quiz-option-label.ts";
import { wrongReadingIndex, wordReadings } from "../reading-option.ts";
import { LOCAL_CDN_PORT } from "../config.ts";
import {
  expectPinnedGoals,
  expectPinnedHand,
  pinnedLessonRoute,
  requiredExpect,
  requiredPin,
} from "../pin.ts";
import type { ShotScenario } from "../scenario.ts";

/**
 * The kanji triad (uwuwu #3447) in the review body: meaning quiz with
 * look-alike options and the contrast answer, the word-reading step,
 * and the component constructor. The `due-corpus` preset makes the
 * kanji cards due, so the hand opens on a kanji review; the pin fixes
 * the seed. The walk answers the first triad it meets: a wrong meaning
 * pick (resolved from the CDN kanji dictionary) so the contrast pair
 * shows, the first reading option, then the constructor checked empty
 * (every zone wrong). Goals name the six frames, never the seed.
 */
const GOALS: ReadonlySet<string> = new Set([
  "kanji-meaning-question",
  "kanji-meaning-answer",
  "kanji-reading-question",
  "kanji-reading-answer",
  "kanji-constructor-question",
  "kanji-constructor-answer",
]);

export const lessonKanjiTriadScenario: ShotScenario = {
  ...descriptors["lesson-kanji-triad"],
  async run({ page }, sink) {
    const pin = requiredPin("lesson-kanji-triad");
    const order = requiredExpect(pin, "lesson-kanji-triad");
    await page.goto(pinnedLessonRoute(pin));
    await page
      .getByTestId("lesson-page")
      .waitFor({ state: "visible", timeout: 90_000 });

    const walk = {
      page,
      sink,
      captured: new Set<string>(),
      seen: [] as string[],
    };
    for (let card = 1; card <= order.withinCards; card += 1) {
      if (walk.captured.size >= GOALS.size) break;
      if (await walkStep(walk)) break;
    }
    expectPinnedHand(walk.seen as never, order, "lesson-kanji-triad");
    expectPinnedGoals(walk.captured, GOALS, order.withinCards);
  },
};

interface TriadWalk {
  page: Page;
  sink: { shot(name: string, options?: { marker?: string }): Promise<unknown> };
  captured: Set<string>;
  seen: string[];
}

const visible = (page: Page, testId: string): Promise<boolean> =>
  page
    .getByTestId(testId)
    .isVisible()
    .catch(() => false);

async function advance(page: Page): Promise<void> {
  await page.waitForTimeout(400);
  await page
    .getByTestId("lesson-card-next-btn")
    .click({ timeout: 4_000 })
    .catch(() => undefined);
  await page.waitForTimeout(500);
}

async function walkStep(walk: TriadWalk): Promise<boolean> {
  const { page, sink, captured, seen } = walk;
  if (await visible(page, "lesson-complete-screen")) return true;

  // Constructor step: capture, check empty, advance.
  if (await visible(page, "kanji-constructor-bank")) {
    seen.push("writing");
    if (!captured.has("kanji-constructor-question")) {
      await sink.shot("kanji-constructor-question", {
        marker: "kanji-constructor-bank",
      });
      captured.add("kanji-constructor-question");
    }
    await page.getByTestId("kanji-constructor-check").click({ timeout: 4_000 });
    await page.waitForTimeout(600);
    if (!captured.has("kanji-constructor-answer")) {
      await sink.shot("kanji-constructor-answer", {
        marker: "kanji-constructor-error",
      });
      captured.add("kanji-constructor-answer");
    }
    await advance(page);
    return false;
  }

  if (await visible(page, "quiz-option-0")) {
    seen.push("quiz");
    if (!captured.has("kanji-meaning-question")) {
      await sink.shot("kanji-meaning-question", {
        marker: "lesson-quiz-kanji",
      });
      captured.add("kanji-meaning-question");
      const wrong = await wrongMeaningOption(page);
      await page.getByTestId(`quiz-option-${wrong}`).click({ timeout: 4_000 });
      await page.waitForTimeout(600);
      const marker = (await visible(page, "kanji-contrast"))
        ? "kanji-contrast"
        : "quiz-result-body";
      await sink.shot("kanji-meaning-answer", { marker });
      captured.add("kanji-meaning-answer");
    } else if (!captured.has("kanji-reading-question")) {
      await sink.shot("kanji-reading-question", { marker: "quiz-option-0" });
      captured.add("kanji-reading-question");
      const wrongReading = await wrongReadingOption(page);
      await page
        .getByTestId(`quiz-option-${wrongReading}`)
        .click({ timeout: 4_000 });
      await page.waitForTimeout(600);
      const marker = (await visible(page, "kanji-reading-error"))
        ? "kanji-reading-error"
        : "quiz-result-body";
      await sink.shot("kanji-reading-answer", { marker });
      captured.add("kanji-reading-answer");
    } else {
      await page
        .getByTestId("quiz-option-0")
        .click({ timeout: 4_000 })
        .catch(() => undefined);
      await page.waitForTimeout(600);
    }
    await advance(page);
    return false;
  }

  // Any other card shape in the hand: reveal and advance past it.
  seen.push("normal");
  if (await visible(page, "lesson-show-answer-btn")) {
    await page
      .getByTestId("lesson-show-answer-btn")
      .click({ timeout: 4_000 })
      .catch(() => undefined);
    await page.waitForTimeout(500);
    await page
      .getByTestId("lesson-rating-btn-again")
      .click({ timeout: 4_000 })
      .catch(() => undefined);
    await page.waitForTimeout(500);
    return false;
  }
  await page.waitForTimeout(700);
  return false;
}

interface KanjiDictEntry {
  kanji: string;
  description_ru?: string[];
}

let kanjiDict: KanjiDictEntry[] | null = null;
/**
 * The furigana dictionary lines of one word, `word|reading|segments`, from
 * the CDN the page reads. Only those lines leave the page: the whole file
 * is twelve megabytes, and shipping it through the driver stalled the
 * capture.
 */
async function loadFuriganaLines(page: Page, word: string): Promise<string> {
  const prefix = `${word}|`;
  for (const base of [
    `http://localhost:${LOCAL_CDN_PORT}`,
    "https://s3.origa.jp",
  ]) {
    const lines = await page.evaluate(
      async ({ url, prefix }) => {
        try {
          const res = await fetch(url);
          if (!res.ok) return null;
          const text = (await res.text()).replace(/^\uFEFF/, "");
          return text
            .split("\n")
            .filter((line) => line.startsWith(prefix))
            .join("\n");
        } catch {
          return null;
        }
      },
      { url: `${base}/dictionaries/JmdictFurigana.txt`, prefix },
    );
    if (lines !== null) return lines;
  }
  throw new Error("the furigana dictionary is not reachable from the page");
}

/**
 * The word of the reading card on screen: the text of its heading without
 * the ruby annotations. A single DOM read — the reading card carries no
 * marker of its own, and a locator wait on a missing element never ends
 * under the capture config (no action timeout).
 */
async function quizzedWord(page: Page): Promise<string | null> {
  return page.evaluate(() => {
    const card = document.querySelector('[data-testid="lesson-card-root"]');
    const heading = card?.querySelector("h1, h2");
    if (!heading) return null;
    const parts: string[] = [];
    const walk = (node: Node): void => {
      if (node.nodeType === Node.TEXT_NODE) {
        parts.push(node.textContent ?? "");
        return;
      }
      if (node instanceof HTMLElement) {
        if (node.tagName === "RT" || node.tagName === "RP") return;
        node.childNodes.forEach(walk);
      }
    };
    heading.childNodes.forEach(walk);
    return parts.join("").replace(/\s+/g, " ").trim() || null;
  });
}

/**
 * Index of a wrong reading option for the word on screen: the first tile
 * that is not a reading of the word in the furigana dictionary. The last
 * tile when the dictionary does not resolve it (three of four tiles are
 * wrong, and the walk needs a miss to frame the reading error).
 */
async function wrongReadingOption(page: Page): Promise<number> {
  const options = await page
    .locator('[data-testid^="quiz-option-"]')
    .allTextContents()
    .catch(() => [] as string[]);
  // The last tile whenever the word is not resolved: three of four tiles
  // are wrong, and the first is the tile the walk used to click blind.
  const lastTile = options.length - 1;
  const word = await quizzedWord(page);
  if (!word || lastTile < 0) return Math.max(lastTile, 0);
  const lines = await loadFuriganaLines(page, word.trim());
  const readings = wordReadings(lines, word.trim());
  return wrongReadingIndex(options, readings) ?? lastTile;
}

async function loadKanjiDict(page: Page): Promise<KanjiDictEntry[]> {
  if (kanjiDict) return kanjiDict;
  for (const base of [
    `http://localhost:${LOCAL_CDN_PORT}`,
    "https://s3.origa.jp",
  ]) {
    const entries = await page.evaluate(async (url) => {
      try {
        const res = await fetch(url);
        if (!res.ok) return null;
        return (await res.json()).kanji as KanjiDictEntry[];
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

/**
 * Index of a wrong meaning option for the kanji on screen: the first tile
 * whose label differs from the dictionary meaning of the glyph. A tile
 * carries its keyboard digit after the label, so the label is read without
 * it — otherwise the right answer dealt first passes for a wrong one.
 * (The last tile on drift: no glyph or no dictionary entry.)
 */
async function wrongMeaningOption(page: Page): Promise<number> {
  const glyph = await page
    .getByTestId("lesson-quiz-kanji")
    .textContent()
    .catch(() => null);
  const options = await page
    .locator('[data-testid^="quiz-option-"]')
    .allTextContents()
    .catch(() => [] as string[]);
  // The last tile whenever the glyph or its meaning is not resolved:
  // three of four tiles are wrong, and the first is the tile the walk used
  // to click blind.
  const lastTile = options.length - 1;
  if (!glyph || lastTile < 0) return Math.max(lastTile, 0);
  const dict = await loadKanjiDict(page);
  const entry = dict.find((e) => e.kanji === glyph.trim());
  const correct = entry?.description_ru?.join(", ");
  if (correct === undefined) return lastTile;
  const wrongIndex = options.findIndex(
    (text) => quizOptionLabel(text) !== correct,
  );
  return wrongIndex >= 0 ? wrongIndex : lastTile;
}
