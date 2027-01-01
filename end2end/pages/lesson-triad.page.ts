import { type Locator, type Page } from "@playwright/test";

/**
 * Kanji-triad locators and readings for the lesson (uwuwu #3481): the
 * meaning quiz with its contrast pair, the word-reading step and the
 * component constructor. Kept out of `LessonPage` on purpose: the
 * shots harness hashes `lesson.page.ts` into the source digest of the
 * screens whose scenarios import it (feedback-form), so triad-only
 * surface lives here and a change here stales no committed frame.
 */
const CARD_ACTION_TIMEOUT = 10_000;

export class LessonTriadPage {
  readonly lessonCard: Locator;
  // Kanji triad (uwuwu #3481): the meaning quiz with its contrast pair,
  // the word-reading step and the component constructor.
  readonly kanjiQuizGlyph: Locator;
  readonly kanjiContrast: Locator;
  readonly kanjiContrastTarget: Locator;
  readonly kanjiContrastChosen: Locator;
  readonly kanjiReadingError: Locator;
  readonly constructorCanvas: Locator;
  readonly constructorZones: Locator;
  readonly constructorBank: Locator;
  readonly constructorTiles: Locator;
  readonly constructorCheckBtn: Locator;
  readonly constructorError: Locator;
  readonly dontKnowBtn: Locator;
  readonly phraseUnderstoodBtn: Locator;

  constructor(private readonly page: Page) {
    this.lessonCard = page.getByTestId("lesson-card");
    // Kanji triad
    this.kanjiQuizGlyph = page.getByTestId("lesson-quiz-kanji");
    this.kanjiContrast = page.getByTestId("kanji-contrast");
    this.kanjiContrastTarget = page.getByTestId("kanji-contrast-target");
    this.kanjiContrastChosen = page.getByTestId("kanji-contrast-chosen");
    this.kanjiReadingError = page.getByTestId("kanji-reading-error");
    this.constructorCanvas = page.getByTestId("kanji-constructor-canvas");
    this.constructorZones = this.page.getByTestId(
      /^kanji-constructor-zone-\d+$/,
    );
    this.constructorBank = page.getByTestId("kanji-constructor-bank");
    this.constructorTiles = this.page.getByTestId(
      /^kanji-constructor-tile-\d+$/,
    );
    this.constructorCheckBtn = page.getByTestId("kanji-constructor-check");
    this.constructorError = page.getByTestId("kanji-constructor-error");
    this.dontKnowBtn = page.getByTestId("quiz-dont-know-btn");
    this.phraseUnderstoodBtn = page.getByTestId(
      "lesson-phrase-rating-understood",
    );
  }

  /** Texts of the quiz options on screen, whitespace-normalized. */
  async quizOptionTexts(): Promise<string[]> {
    return quizTexts(this.page);
  }

  /**
   * The quiz option whose label is exactly `text` (the key badge is not
   * part of the label), or `null` when no option carries it.
   */
  async quizOptionWithText(text: string): Promise<Locator | null> {
    return quizOptionByLabel(this.page, text);
  }

  /** Clicks the first quiz option whose label is not exactly `correct`. */
  async pickWrongQuizOption(correct: string): Promise<void> {
    const option = await wrongQuizOption(this.page, correct);
    await option.click({ timeout: CARD_ACTION_TIMEOUT });
  }

  /**
   * The ruby annotations of the card's heading: one entry per `<ruby>`
   * with its base text (the `rt` excluded) and the reading. A heading
   * without furigana yields an empty list.
   */
  async headingRubies(): Promise<Array<{ base: string; reading: string }>> {
    return this.lessonCard.evaluate((card) =>
      [...card.querySelectorAll("h1 ruby, h2 ruby")].map((ruby) => {
        // The hover toggle of the ruby widget is hidden text; the
        // rendered reading is subtracted from the rendered ruby.
        const element = ruby as HTMLElement;
        const rt = element.querySelector("rt") as HTMLElement | null;
        const reading = (rt?.innerText ?? "").trim();
        const base = element.innerText.replace(rt?.innerText ?? "", "").trim();
        return { base, reading };
      }),
    );
  }

  /** The label of the card's heading without any ruby readings. */
  async headingText(): Promise<string> {
    return this.lessonCard.evaluate((card) => {
      const heading = card.querySelector("h1, h2");
      if (!heading) return "";
      // The rendered text, skipping every ruby annotation (<rt>/<rp>).
      const walk = (node: Node, parts: string[]): void => {
        if (node.nodeType === Node.TEXT_NODE) {
          parts.push(node.textContent ?? "");
          return;
        }
        if (node instanceof HTMLElement) {
          if (node.tagName === "RT" || node.tagName === "RP") return;
          node.childNodes.forEach((child) => walk(child, parts));
        }
      };
      const parts: string[] = [];
      heading.childNodes.forEach((child) => walk(child, parts));
      return parts.join("").replace(/\s+/g, " ").trim();
    });
  }

  /** Elements of the zones in DOM order; `?` for an unnamed tile. */
  async constructorZoneElements(): Promise<string[]> {
    return this.constructorZones.evaluateAll((zones) =>
      zones.map((zone) => (zone as HTMLElement).dataset.zoneElement ?? ""),
    );
  }

  /** Machine state of every zone: "", "correct" or "wrong". */
  async constructorZoneStates(): Promise<string[]> {
    return this.constructorZones.evaluateAll((zones) =>
      zones.map((zone) => (zone as HTMLElement).dataset.zoneState ?? ""),
    );
  }

  /** Whether every zone holds a tile. */
  async constructorZonesPlaced(): Promise<boolean[]> {
    return this.constructorZones.evaluateAll((zones) =>
      zones.map((zone) => (zone as HTMLElement).dataset.placed === "true"),
    );
  }

  /** Number of stroke paths on the canvas. */
  async constructorStrokeCount(): Promise<number> {
    return this.constructorCanvas
      .locator("[data-testid='kanji-constructor-strokes'] path")
      .count();
  }

  /** Elements of the bank tiles in bank order. */
  async constructorTileElements(): Promise<string[]> {
    return this.constructorTiles.evaluateAll((tiles) =>
      tiles.map((tile) => (tile as HTMLElement).dataset.tileElement ?? ""),
    );
  }

  /** The bank tile labelled exactly `element`. */
  constructorTile(element: string): Locator {
    return this.constructorTiles
      .and(this.page.locator(`[data-tile-element="${element}"]`))
      .first();
  }

  /** A named bank tile that is no tile of the kanji (a distractor); its
   * element label, `null` when the bank holds none. */
  async constructorDistractor(): Promise<string | null> {
    const zones = new Set(await this.constructorZoneElements());
    const elements = await this.constructorTileElements();
    return (
      elements.find((element) => element !== "?" && !zones.has(element)) ??
      null
    );
  }
}

const QUIZ_OPTION_LABEL = /^quiz-option-\d+$/;

type QuizOptionLabel = { index: number; label: string };

const HIDE_KEY_HINT =
  "[data-testid^='quiz-option-'] .kbd-hint { visibility: hidden !important; }";

async function quizOptionLabels(page: Page): Promise<QuizOptionLabel[]> {
  // The key badge is a span inside the option; hidden, it leaves the
  // label alone in the rendered text.
  await page.addStyleTag({ content: HIDE_KEY_HINT });
  const labels = await page.getByTestId(QUIZ_OPTION_LABEL).allInnerTexts();
  return labels.map((label, index) => ({
    index,
    label: label.replace(/\s+/g, " ").trim(),
  }));
}

async function quizTexts(page: Page): Promise<string[]> {
  return (await quizOptionLabels(page)).map((option) => option.label);
}

async function quizOptionByLabel(
  page: Page,
  text: string,
): Promise<Locator | null> {
  const labels = await quizOptionLabels(page);
  const hit = labels.find((option) => option.label === text);
  return hit ? page.getByTestId(`quiz-option-${hit.index}`) : null;
}

async function wrongQuizOption(page: Page, correct: string): Promise<Locator> {
  const labels = await quizOptionLabels(page);
  const wrong = labels.find((option) => option.label !== correct);
  if (!wrong) throw new Error(`every quiz option is labelled «${correct}»`);
  return page.getByTestId(`quiz-option-${wrong.index}`);
}
