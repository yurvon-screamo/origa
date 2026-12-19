import { Page, Locator, expect } from "@playwright/test";
import { BasePage } from "./base.page";
import {
  LEFT_EDGE_TOLERANCE_PX,
  leftEdgeDeltaPx,
} from "../helpers/left-edge.ts";
import {
  expectPlaceholderHiddenOnFocus,
  expectPlaceholderPainted,
  expectSentenceCasePlaceholder,
} from "../helpers/placeholder.ts";

type WordsFilterType = "Все" | "Новые" | "Сложные" | "В процессе" | "Изученные";

export class WordsPage extends BasePage {
  // Page structure
  readonly wordsPage: Locator;
  readonly wordsCard: Locator;
  readonly wordsTitle: Locator;
  readonly wordsActions: Locator;

  // Navigation buttons
  readonly backButton: Locator;
  readonly setsButton: Locator;
  readonly phrasesButton: Locator;
  readonly examplesButton: Locator;
  readonly addButton: Locator;
  // Empty-state CTA (uwuwu#2648): same add drawer + sets catalog link
  readonly emptyAddButton: Locator;
  readonly emptySetsButton: Locator;

  // Search
  readonly searchInput: Locator;

  // Content
  readonly wordsGrid: Locator;
  readonly emptyState: Locator;

  // Add-words drawer
  readonly drawer: Locator;
  readonly drawerTextarea: Locator;
  readonly drawerAnalyzeBtn: Locator;
  readonly drawerAddBtn: Locator;
  readonly drawerCancelBtn: Locator;
  readonly analyzedWordItems: Locator;
  readonly noResultsFeedback: Locator;
  readonly addTabs: Locator;

  // Inbox (zero-tap intake)
  readonly inboxError: Locator;
  readonly inboxOpenManuallyBtn: Locator;

  // Transcript screen (AU-2)
  readonly transcriptStage: Locator;
  readonly transcriptSentences: Locator;
  readonly transcriptAnalyzeBtn: Locator;

  // Anki import
  readonly ankiTab: Locator;
  readonly ankiDropZone: Locator;
  readonly ankiFileInput: Locator;
  readonly ankiFieldWord: Locator;
  readonly ankiFieldTranslation: Locator;
  readonly ankiNextBtn: Locator;
  readonly ankiBackBtn: Locator;
  readonly ankiImportBtn: Locator;
  readonly ankiCardCount: Locator;
  readonly ankiCardList: Locator;
  readonly ankiDone: Locator;
  readonly ankiError: Locator;
  readonly ankiRetryBtn: Locator;

  // Image/OCR import
  readonly imageTab: Locator;
  readonly imageFileInput: Locator;

  // Audio import
  readonly audioTab: Locator;
  readonly audioFileInput: Locator;
  readonly longRecordStartBtn: Locator;
  readonly longRecordStopBtn: Locator;
  readonly longRecordPanel: Locator;
  readonly audioDropZone: Locator;

  // Word detail (uwuwu#2264 — mobile actions/scales + example translation)
  readonly wordDetailFavoriteBtn: Locator;
  readonly wordDetailDeleteBtn: Locator;
  readonly wordDetailMarkKnownBtn: Locator;
  readonly wordDetailBreadcrumbs: Locator;
  readonly wordDetailExampleCard: Locator;
  readonly wordDetailExampleTranslation: Locator;
  readonly wordDetailWord: Locator;
  readonly wordDetailExamples: Locator;

  // Delete modal
  readonly deleteModal: Locator;
  readonly deleteConfirmBtn: Locator;
  readonly deleteCancelBtn: Locator;

  // Pagination
  readonly loadMoreButton: Locator;

  constructor(page: Page) {
    super(page);

    // Page structure
    this.wordsPage = page.getByTestId("words-page");
    this.wordsCard = page.getByTestId("words-card");
    this.wordsTitle = page.getByTestId("words-title");
    // Actions wrapper of the PageHeader (tab strip + add button). The
    // deliberate two-row grid below 768px is asserted through it:
    // `max-md:basis-full` makes the wrapper's flex-basis 100%.
    this.wordsActions = page.getByTestId("words-actions");

    // Navigation buttons
    this.backButton = page.getByTestId("words-back-btn");
    this.setsButton = page.getByTestId("words-sets-btn");
    this.phrasesButton = page.getByTestId("words-phrases-btn");
    this.examplesButton = page.getByTestId("words-examples-btn");
    this.addButton = page.getByTestId("words-add-btn");
    this.emptyAddButton = page.getByTestId("words-empty-add-btn");
    this.emptySetsButton = page.getByTestId("words-empty-sets-btn");

    // Search
    this.searchInput = page.getByTestId("words-search-input");

    // Content
    this.wordsGrid = page.getByTestId("words-grid");
    this.emptyState = page.getByTestId("words-empty-state");

    // Add-words drawer
    this.drawer = page.getByTestId("words-add-drawer");
    this.drawerTextarea = page.getByTestId("words-drawer-textarea");
    this.drawerAnalyzeBtn = page.getByTestId("words-drawer-analyze-btn");
    this.drawerAddBtn = page.getByTestId("words-drawer-add-btn");
    this.drawerCancelBtn = page.getByTestId("words-drawer-cancel-btn");
    this.analyzedWordItems = this.drawer.getByTestId("words-drawer-item");
    this.noResultsFeedback = this.drawer.getByTestId("words-no-results");
    this.addTabs = page.getByTestId("words-add-tabs");

    // Inbox (zero-tap intake)
    this.inboxError = page.getByTestId("words-inbox-error");
    this.inboxOpenManuallyBtn = page.getByTestId(
      "words-inbox-open-manually-btn",
    );

    // Transcript screen (AU-2)
    this.transcriptStage = page.getByTestId("words-transcript-stage");
    this.transcriptSentences = page.getByTestId("words-transcript-sentence");
    this.transcriptAnalyzeBtn = page.getByTestId(
      "words-transcript-analyze-btn",
    );

    // Anki import
    this.ankiTab = this.drawer.getByText("Anki");
    this.ankiDropZone = page.getByTestId("anki-import-drop-zone");
    this.ankiFileInput = page.getByTestId("anki-import-file-input");
    this.ankiFieldWord = page.getByTestId("anki-import-field-word");
    this.ankiFieldTranslation = page.getByTestId(
      "anki-import-field-translation",
    );
    this.ankiNextBtn = page.getByTestId("anki-import-next-btn");
    this.ankiBackBtn = page.getByTestId("anki-import-back-btn");
    this.ankiImportBtn = page.getByTestId("anki-import-import-btn");
    this.ankiCardCount = page.getByTestId("anki-import-card-count");
    this.ankiCardList = page.getByTestId("anki-import-card-list");
    this.ankiDone = page.getByTestId("anki-import-done");
    this.ankiError = page.getByTestId("anki-import-error");
    this.ankiRetryBtn = page.getByTestId("anki-import-retry-btn");

    // Image/OCR import
    this.imageTab = this.drawer.getByTestId("words-add-tabs-image");
    this.imageFileInput = this.drawer.locator(
      'input[type="file"][accept*="image"]',
    );

    // Audio import
    this.audioTab = this.drawer.getByTestId("words-add-tabs-audio");
    this.audioFileInput = this.drawer.locator(
      'input[type="file"][accept*="audio"]',
    );
    this.longRecordStartBtn = page.getByTestId("words-long-record-start-btn");
    this.longRecordStopBtn = page.getByTestId("words-long-record-stop-btn");
    this.longRecordPanel = page.getByTestId("words-long-record-panel");
    this.audioDropZone = page.getByTestId("words-audio-drop-zone");

    // Word detail (uwuwu#2264)
    this.wordDetailFavoriteBtn = page.getByTestId(
      "word-detail-actions-favorite-btn",
    );
    this.wordDetailDeleteBtn = page.getByTestId(
      "word-detail-actions-delete-btn",
    );
    this.wordDetailMarkKnownBtn = page.getByTestId(
      "word-detail-actions-mark-known-btn",
    );
    this.wordDetailBreadcrumbs = page.getByTestId("word-detail-breadcrumbs");
    this.wordDetailExampleCard = page.getByTestId("word-detail-example");
    this.wordDetailExampleTranslation = page.getByTestId(
      "word-detail-example-translation",
    );
    this.wordDetailWord = page.getByTestId("word-detail-word");
    this.wordDetailExamples = page.getByTestId("word-detail-examples");

    // Delete modal
    this.deleteModal = page.getByTestId("words-delete-modal");
    this.deleteConfirmBtn = page.getByTestId("words-delete-modal-confirm");
    this.deleteCancelBtn = page.getByTestId("words-delete-modal-cancel");

    // Pagination
    this.loadMoreButton = page.getByTestId("words-load-more-btn");
  }

  async goto(): Promise<void> {
    await this.navigate("/words");
  }

  async expectWordsVisible(): Promise<void> {
    await this.page.waitForURL(/\/words$/, { timeout: 10000 });
  }

  async searchWords(query: string): Promise<void> {
    await this.searchInput.fill(query);
  }

  /**
   * Locator for cards whose text contains the word's characters in
   * order, tolerating the furigana ruby split: the card renders 打ち付ける
   * as ruby segments, so its textContent reads 打(ウ)ち付(ツ)ける and a
   * plain getByText(word) never matches. The grid is already narrowed by
   * the app's substring search before this matcher runs — the in-order
   * regex only has to survive the ruby insertions, it is not a filter.
   */
  cardMatchingWord(word: string): Locator {
    if (word.length === 0) {
      throw new Error("cardMatchingWord: an empty word would match every card");
    }
    const pattern = word
      .split("")
      .map((ch) => ch.replace(/[.*+?^${}()|[\]\\]/g, "\\$&"))
      .join("[\\s\\S]*");
    return this.wordsGrid
      .getByTestId("words-card-item")
      .filter({ hasText: new RegExp(pattern) });
  }

  async clickBack(): Promise<void> {
    await this.backButton.click();
  }

  async clickSets(): Promise<void> {
    await this.setsButton.click();
  }

  async clickPhrases(): Promise<void> {
    await this.phrasesButton.click();
  }

  async clickExamples(): Promise<void> {
    await this.examplesButton.click();
  }

  async openAddModal(): Promise<void> {
    await this.addButton.click();
    await expect(this.drawer).toBeVisible({ timeout: 5000 });
  }

  async clickEmptyAddButton(): Promise<void> {
    await this.emptyAddButton.click();
  }

  async clickEmptySetsButton(): Promise<void> {
    await this.emptySetsButton.click();
  }

  async enterText(text: string): Promise<void> {
    await this.drawerTextarea.waitFor({ state: "visible", timeout: 5000 });
    await this.drawerTextarea.fill(text);
  }

  async analyzeText(): Promise<void> {
    await this.drawerAnalyzeBtn.click();
    await this.waitForAnalysisComplete();
  }

  /**
   * Locale-neutral analysis-complete signal: the first result row
   * (`words-drawer-item`) renders only once analysis produced words, in
   * every UI locale (ru/en/ko/vi). Waiting on the localized result line
   * ("Найдено …" / "Found …") hangs the run in any other locale
   * (uwuwu#2171). The zero-word path stays separate:
   * `analyzeTextNoResults()`.
   */
  async waitForAnalysisComplete(timeout = 10_000): Promise<void> {
    await this.analyzedWordItems.first().waitFor({ state: "visible", timeout });
  }

  async analyzeTextNoResults(): Promise<void> {
    await this.drawerAnalyzeBtn.click();
    // When analysis returns 0 words, the "No words found" Alert with
    // testid "words-no-results" appears, plus the input controls remain
    // available (no dead-end).
    await expect(this.noResultsFeedback).toBeVisible({ timeout: 10_000 });
  }

  /** Analysis must collapse script and inflection variants into one result. */
  async expectSingleAnalyzedWord(): Promise<void> {
    await this.analyzedWordItems
      .first()
      .waitFor({ state: "visible", timeout: 5000 });
    expect(await this.analyzedWordItems.count()).toBe(1);
  }

  async expectAnalyzedWordsContain(word: string): Promise<void> {
    await this.analyzedWordItems
      .first()
      .waitFor({ state: "visible", timeout: 5000 });
    // The drawer renders furigana in parentheses inside the word surface.
    const texts = (await this.analyzedWordItems.allTextContents()).map((text) =>
      text.replace(/\([^)]*\)/g, ""),
    );
    expect(
      texts.some((text) => text.startsWith(word)),
      `missing ${word}: ${texts}`,
    ).toBe(true);
  }

  async selectFirstWord(): Promise<void> {
    const firstItem = this.analyzedWordItems.first();
    await firstItem.waitFor({ state: "visible", timeout: 5000 });

    // analyze_text() pre-selects every detected word. To pick ONLY the
    // first one, deselect all currently-checked items first, then click
    // the first to (re)select it.
    const count = await this.analyzedWordItems.count();
    for (let i = 0; i < count; i++) {
      const item = this.analyzedWordItems.nth(i);
      const checkbox = item.locator('input[type="checkbox"]');
      if (await checkbox.isChecked()) {
        // Disabled rows (already added or no translation) are never
        // pre-selected since uwuwu#1797, so reaching a checked one here
        // means a live row — but keep the guard: a disabled row can't
        // be toggled and must not break the sweep.
        const isDisabled = await item
          .evaluate((el) => el.classList.contains("cursor-not-allowed"))
          .catch(() => false);
        if (isDisabled) continue;

        await item.click();
        await expect(checkbox).not.toBeChecked({ timeout: 2000 });
      }
    }

    await firstItem.click();
    await expect(firstItem.locator('input[type="checkbox"]')).toBeChecked({
      timeout: 2000,
    });
  }

  async addSelectedWords(): Promise<void> {
    await this.drawerAddBtn.click({ timeout: 5000 });
    await expect(this.drawer).not.toBeVisible({ timeout: 15_000 });
  }

  /** Every analyzed row must render unchecked (uwuwu#1797: known words
   * are not pre-selected after analysis). */
  async expectAnalyzedWordsUnchecked(): Promise<void> {
    const count = await this.analyzedWordItems.count();
    expect(count).toBeGreaterThan(0);
    for (let i = 0; i < count; i++) {
      const checkbox = this.analyzedWordItems
        .nth(i)
        .locator('input[type="checkbox"]');
      await expect(checkbox).not.toBeChecked({ timeout: 5000 });
    }
  }

  async cancelAddModal(): Promise<void> {
    await this.drawerCancelBtn.click();
  }

  /**
   * Delivers a text payload through the inbox test seam. The seam is
   * registered by the app only when the e2e opt-in flag is set (see
   * fixtures.ts); a missing hook is a hard failure instead of a silent
   * no-op that would surface as an unrelated assertion later.
   */
  async shareText(text: string): Promise<void> {
    await this.expectInboxSeamAvailable();
    await this.page.evaluate(
      (payload) => {
        (
          window as unknown as Record<string, (p: unknown) => void>
        ).__ORIGA_TEST_INBOX__(payload);
      },
      { kind: "text", text },
    );
  }

  /**
   * Delivers a file payload through the inbox test seam. The app
   * constructs the `File` in page context from the name/MIME pair — byte
   * content is irrelevant because format validation keys on the name and
   * type and fires before any read.
   */
  async shareFile(fileName: string, mime: string): Promise<void> {
    await this.expectInboxSeamAvailable();
    await this.page.evaluate(
      (payload) => {
        (
          window as unknown as Record<string, (p: unknown) => void>
        ).__ORIGA_TEST_INBOX__(payload);
      },
      { kind: "file", fileName, mime },
    );
  }

  async shareTranscript(sentenceCount: number): Promise<void> {
    await this.expectInboxSeamAvailable();
    const sentences = [
      "私は本を読みます。",
      "本は面白いです。",
      "彼は行きます。",
    ].slice(0, sentenceCount);
    await this.page.evaluate(
      (payload) => {
        (
          window as unknown as Record<string, (p: unknown) => void>
        ).__ORIGA_TEST_INBOX__(payload);
      },
      { kind: "transcript", sentences },
    );
  }

  async expectTranscriptStage(): Promise<void> {
    await expect(this.transcriptStage).toBeVisible({ timeout: 10_000 });
  }

  async transcriptCheckedCount(): Promise<number> {
    const sentences = this.transcriptSentences;
    const count = await sentences.count();
    let checked = 0;
    for (let i = 0; i < count; i++) {
      // The test id IS the checkbox input.
      if (await sentences.nth(i).isChecked()) {
        checked++;
      }
    }
    return checked;
  }

  async uncheckTranscriptSentence(index: number): Promise<void> {
    const checkbox = this.transcriptSentences.nth(index);
    if (await checkbox.isChecked()) {
      await this.transcriptSentences.nth(index).click();
    }
    await expect(checkbox).not.toBeChecked({ timeout: 2000 });
  }

  async analyzeSelectedSentences(): Promise<void> {
    await this.transcriptAnalyzeBtn.click({ timeout: 5000 });
    await this.analyzedWordItems
      .first()
      .waitFor({ state: "visible", timeout: 15_000 });
  }

  private async expectInboxSeamAvailable(): Promise<void> {
    const registered = await this.page.evaluate(
      () =>
        typeof (window as unknown as Record<string, unknown>)
          .__ORIGA_TEST_INBOX__ === "function",
    );
    if (!registered) {
      const diagnostics = await this.page.evaluate(() => ({
        flag: window.localStorage.getItem("__origa_e2e_seam"),
        origin: window.location.origin,
        wordsMounted: Boolean(
          document.querySelector('[data-testid="words-page"]'),
        ),
      }));
      expect(
        registered,
        `inbox e2e seam is not registered — diagnostics: ${JSON.stringify(diagnostics)}`,
      ).toBe(true);
    }
  }

  /** The drawer is open and already showing analyzed words — no tabs. */
  async expectInboxPreview(): Promise<void> {
    await expect(this.drawer).toBeVisible({ timeout: 10_000 });
    await this.analyzedWordItems
      .first()
      .waitFor({ state: "visible", timeout: 10_000 });
  }

  async expectInboxTabsHidden(): Promise<void> {
    await expect(this.addTabs).not.toBeVisible();
  }

  async expectInboxTabsVisible(): Promise<void> {
    await expect(this.addTabs).toBeVisible({ timeout: 5000 });
  }

  async expectInboxError(): Promise<void> {
    await expect(this.inboxError).toBeVisible({ timeout: 10_000 });
  }

  async returnToManualInput(): Promise<void> {
    await this.inboxOpenManuallyBtn.click();
  }

  async switchToAnkiTab(): Promise<void> {
    await this.ankiTab.click();
  }

  async uploadAnkiFile(filePath: string): Promise<void> {
    await this.ankiFileInput.setInputFiles(filePath);
  }

  async switchToImageTab(): Promise<void> {
    await this.imageTab.click();
  }

  async uploadImageFile(filePath: string): Promise<void> {
    await this.imageFileInput.setInputFiles(filePath);
  }

  async switchToAudioTab(): Promise<void> {
    await this.audioTab.click();
  }

  async uploadAudioFile(filePath: string): Promise<void> {
    await this.audioFileInput.setInputFiles(filePath);
  }

  async selectFilter(name: WordsFilterType): Promise<void> {
    // Accept both Russian (UI labels) and English (feature-file style) keys.
    const filterMap: Record<string, string> = {
      Все: "all",
      all: "all",
      Новые: "new",
      new: "new",
      Сложные: "hard",
      hard: "hard",
      "В процессе": "in-progress",
      "in-progress": "in-progress",
      in_progress: "in-progress",
      learning: "in-progress",
      Изученные: "learned",
      learned: "learned",
    };
    const suffix = filterMap[name];
    if (!suffix) {
      throw new Error(`Unknown filter name: ${name}`);
    }
    await this.page.getByTestId("words-filter-" + suffix).click();
  }

  async getCardCount(): Promise<number> {
    return this.page.getByTestId("words-card-item").count();
  }

  async deleteCardByIndex(index: number): Promise<void> {
    const card = this.page.getByTestId("words-card-item").nth(index);
    await card.getByTestId("words-card-item-delete-btn").click();
    await expect(this.deleteModal).toBeVisible({ timeout: 5000 });
    await this.deleteConfirmBtn.click();
    await expect(this.deleteModal).not.toBeVisible({ timeout: 10_000 });
  }

  async cancelDeleteCardByIndex(index: number): Promise<void> {
    const card = this.page.getByTestId("words-card-item").nth(index);
    await card.getByTestId("words-card-item-delete-btn").click();
    await expect(this.deleteModal).toBeVisible({ timeout: 5000 });
    await this.deleteCancelBtn.click();
    await expect(this.deleteModal).not.toBeVisible({ timeout: 5000 });
  }

  async markCardAsKnownByIndex(index: number): Promise<void> {
    const card = this.page.getByTestId("words-card-item").nth(index);
    await card.getByTestId("words-card-item-mark-known-btn").click();
  }

  async isLoadMoreVisible(): Promise<boolean> {
    return this.loadMoreButton.isVisible();
  }

  async clickLoadMore(): Promise<void> {
    await this.loadMoreButton.click();
  }

  // --- uwuwu#2264 audit fixes (drawer buttons, mobile detail) ---

  /**
   * A button reads as a button only if its resting box is painted: a
   * non-transparent background, or a border whose colour differs from the
   * drawer surface behind it. The Ghost variant (transparent on both) is
   * exactly the defect — a labelled text floating in the drawer padding.
   */
  async expectBoxedButton(button: Locator, name: string): Promise<void> {
    await expect(button).toBeVisible({ timeout: 5000 });
    const painted = await button.evaluate((el) => {
      const computed = getComputedStyle(el);
      const background = computed.backgroundColor;
      const transparent = (color: string) =>
        color === "transparent" || color === "rgba(0, 0, 0, 0)";
      if (!transparent(background)) return true;
      if (transparent(computed.borderTopColor)) return false;
      // A visible border must differ from the drawer surface itself.
      const drawer = el.closest('[data-testid="words-add-drawer"]');
      const surface = drawer ? getComputedStyle(drawer).backgroundColor : "";
      return computed.borderTopColor !== surface;
    });
    expect(
      painted,
      `${name}: кнопка без фона и без видимой границы (Ghost на покое)`,
    ).toBe(true);
  }

  /**
   * Guard only (green before and after the fix): same box, same grid.
   *
   * The measurement waits out the drawer slide-in first (the
   * `drawer_geometry.ts` idiom: measuring during the 0.3 s transform
   * reports the pre-animation box, and the two sequential
   * `boundingBox()` calls can straddle frames mid-flight — uwuwu#2799),
   * then polls the raw delta until it settles inside the tolerance
   * (the `modal-axis.ts` `toPass` pattern). A static shift beyond the
   * tolerance never settles, so the poll still fails it with both
   * coordinates and the last raw delta in the message.
   */
  async expectLeftEdgeAligned(
    button: Locator,
    reference: Locator,
    name: string,
  ): Promise<void> {
    await this.drawer.evaluate(async (element) => {
      await Promise.all(
        element
          .getAnimations()
          .map((animation) => animation.finished.catch(() => undefined)),
      );
    });
    await expect(async () => {
      const buttonBox = await button.boundingBox();
      const referenceBox = await reference.boundingBox();
      expect(buttonBox, `${name}: кнопка не отрендерена`).not.toBeNull();
      expect(referenceBox, `${name}: ориентир не отрендерен`).not.toBeNull();
      const delta = leftEdgeDeltaPx(buttonBox!.x, referenceBox!.x);
      expect(
        delta,
        `${name}: левый край кнопки ${buttonBox!.x.toFixed(1)}px, ориентира ${referenceBox!.x.toFixed(1)}px, разница ${delta}px`,
      ).toBeLessThanOrEqual(LEFT_EDGE_TOLERANCE_PX);
    }).toPass({ timeout: 10_000 });
  }

  /**
   * After clicking «ЗАПИСАТЬ» the long-record panel must land in a
   * handled state: recording started (stop button) or the capture
   * failure surfaced as a warning alert. The alert carries no
   * test-id in AudioInputStage, so it is located by its component
   * class — the only marker the markup offers. A panel that blanks
   * or hangs on the click fails the poll.
   */
  async expectRecordClickHandled(): Promise<void> {
    const recordErrorAlert = this.drawer.locator(".alert-warning");
    await expect
      .poll(
        async () => {
          const stop = await this.longRecordStopBtn.isVisible();
          const alert = await recordErrorAlert
            .first()
            .isVisible()
            .catch(() => false);
          return stop || alert;
        },
        { timeout: 10_000, message: "клик по «ЗАПИСАТЬ» не обработан панелью" },
      )
      .toBe(true);
    await expect(this.longRecordPanel).toBeVisible();
  }

  /** Disabled filled button keeps a product-readable opacity (uwuwu#2264). */
  async expectAnalyzeOpacityAtLeast(minimum: number): Promise<void> {
    await expect(this.drawerAnalyzeBtn).toBeVisible({ timeout: 5000 });
    await expect(this.drawerAnalyzeBtn).toBeDisabled();
    const opacity = await this.drawerAnalyzeBtn.evaluate((el) =>
      Number(getComputedStyle(el).opacity),
    );
    expect(
      opacity,
      `неактивная кнопка анализа: opacity ${opacity} ниже порога ${minimum}`,
    ).toBeGreaterThanOrEqual(minimum);
  }

  /** Opens the detail of the first word card. */
  async openFirstWordDetail(): Promise<void> {
    const card = this.page.getByTestId("words-card-item").first();
    await card.waitFor({ state: "visible", timeout: 5000 });
    await card.click();
    await expect(this.wordDetailBreadcrumbs).toBeVisible({ timeout: 10_000 });
  }

  /**
   * At whatever width the page currently has, the word detail must carry
   * its actions visibly, with every box inside the viewport
   * (the top bar squeezed past the right edge is the known failure mode).
   */
  async expectDetailActionsVisible(): Promise<void> {
    const viewport = this.page.viewportSize();
    expect(viewport, "размер вьюпорта не задан").not.toBeNull();
    const targets: Array<[string, Locator]> = [
      ["избранное", this.wordDetailFavoriteBtn],
      ["известно", this.wordDetailMarkKnownBtn],
      ["удаление", this.wordDetailDeleteBtn],
      ["хлебные крошки", this.wordDetailBreadcrumbs],
    ];
    for (const [name, locator] of targets) {
      await expect(locator, `${name}: скрыт на текущей ширине`).toBeVisible({
        timeout: 5000,
      });
      const box = await locator.boundingBox();
      expect(box, `${name}: нет bbox`).not.toBeNull();
      expect(
        box!.x + box!.width,
        `${name}: правый край ${box!.x + box!.width}px за вьюпортом ${viewport!.width}px`,
      ).toBeLessThanOrEqual(viewport!.width + 1);
      expect(box!.x, `${name}: левый край за вьюпортом`).toBeGreaterThanOrEqual(
        -1,
      );
    }
  }

  /**
   * Opens a word detail by direct navigation (the shots harness route):
   * the examples chunk keys on the route word, so a word with proven
   * examples (あさ) keeps this independent of which surface the drawer
   * happened to file the added card under.
   */
  async openWordDetailDirect(word: string): Promise<void> {
    await this.page.goto(`/words/${encodeURIComponent(word)}`);
    await expect(this.wordDetailWord).toBeVisible({ timeout: 30_000 });
  }

  /**
   * Example translation follows the card text alignment (left).
   *
   * Single pin: the computed alignment of the rendered translation.
   * The CI corpus pin (end2end/cdn-manifest.txt) now ships `examples/`,
   * so the card renders in CI and locally. A loud failure on
   * visibility is a property of the localhost contour with an
   * artifact that lacks `examples/`; the shots contour demotes to the
   * production CDN via `resolveCdnSource` (`end2end/shots/config.ts`)
   * when no local corpus exists, and the card renders from there.
   * Neither contour can go green without a rendered card.
   */
  async expectExampleTranslationLeftAligned(): Promise<void> {
    const translation = this.wordDetailExampleTranslation.first();
    await expect(translation).toBeVisible({ timeout: 30_000 });
    const alignment = await translation.evaluate((el) => {
      const computed = getComputedStyle(el);
      const card = el.closest('[data-testid="word-detail-example"]');
      return {
        translation: computed.textAlign,
        card: card ? getComputedStyle(card).textAlign : null,
      };
    });
    expect(
      alignment.translation,
      `перевод выровнен как «${alignment.translation}», карточка — «${alignment.card}»`,
    ).toBe("left");
  }

  /** uwuwu#1874: the Japanese example is a content hint, not a label. */
  async expectHintPlaceholder(): Promise<void> {
    await expect(this.drawerTextarea).toBeVisible();
    await expectPlaceholderPainted(this.page, "words-drawer-textarea");
    await expectSentenceCasePlaceholder(this.page, "words-drawer-textarea");
    await expectPlaceholderHiddenOnFocus(this.page, "words-drawer-textarea");
  }
}
