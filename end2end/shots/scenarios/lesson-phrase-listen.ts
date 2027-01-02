import { expect, type Page } from "@playwright/test";
import { fileURLToPath } from "node:url";

import { descriptors } from "../inventory.generated.ts";
import { assertNoLoosePhraseCards } from "../presets/phrase-listen.ts";
import {
  expectPinnedHand,
  pinnedLessonRoute,
  requiredExpect,
  requiredPin,
  type LessonKind,
} from "../pin.ts";
import type { ShotScenario } from "../scenario.ts";
import type { ShotSink } from "../types.ts";
import { ADVANCES, REVEALS } from "./review-body.ts";
import { clickFirstVisible, settledKind } from "./review-body-detection.ts";

/**
 * A phrase card in the listen mode — the audio player is the
 * discriminator.
 *
 * The `phrase-listen` preset moves every corpus phrase outside the
 * seeded pair into a future review state; the pair is the only phrase
 * hand the lesson builder can deal. The hand is opened on the scenario's
 * seed and `atCard` pins the position of the listen view — a hand that
 * deals it on another card fails as a drift (no rerolls).
 *
 * The player gets a real corpus clip served as a fixture: the local
 * corpus has no `phrases/audio/`, so an unrouted request would leave the
 * player on its spinner. The frame must show the face a user sees with a
 * working source, not one forced by an empty `data:` URL.
 */

/**
 * The spinner of the player button. Raw class selector: the audio player
 * sets no test id on its button or its loading icon.
 */
const PLAYER_SPINNER = '[data-testid="phrase-audio-player"] .animate-spin';
/**
 * The answer-side block of sentences. Raw class selector: the block of
 * `TranslatorText` lines has no test id (`phrase_card.rs`), and it is the
 * only `flex flex-col gap-1` inside the card.
 */
const ANSWER_SENTENCES =
  '[data-testid="lesson-card-root"] div.flex.flex-col.gap-1';
/**
 * The dictionary spinner inside the answer card. Raw selector scoped to
 * the card: its test id is on the translator, not on the sentence block.
 */
const DICT_LOADING =
  '[data-testid="lesson-card-root"] [data-testid="translator-dict-loading"]';

/** Full texts of the two seeded phrases (corpus p0000) — no first-sentence shortcut. */
const PAIRED_TEXTS = [
  "今年の夏は！海！",
  "分かんないの、分かんないんだよ",
] as const;

/** The player's CDN request; the local corpus does not carry phrase audio. */
const AUDIO_PATTERN = "**/phrases/audio/*.opus";
/**
 * A real corpus clip (the first seeded phrase's audio, copied from the
 * production CDN). The lesson also asks for clips of cards outside the
 * pair, so the route answers every phrase-audio key with this one file:
 * the screen under test is the player's face, not the audio content.
 */
const AUDIO_FIXTURE = fileURLToPath(
  new URL("../fixtures/audio/phrase-listen.opus", import.meta.url),
);

/** Serves real audio through the app's own prefetch → blob → play path. */
export async function installPhraseAudio(page: Page): Promise<void> {
  await page.route(AUDIO_PATTERN, (route) =>
    route.fulfill({ path: AUDIO_FIXTURE, contentType: "audio/ogg" }),
  );
}

async function visible(page: Page, selector: string): Promise<boolean> {
  return await page
    .locator(selector)
    .first()
    .isVisible()
    .catch(() => false);
}

/**
 * Waits for the player's own idle face — the play button. The real clip is
 * routed in before navigation, so the player settles through the same
 * prefetch → `blob:` → play path the user takes: autoplay is either played
 * out or refused, and both end in the idle face. No `src` is rewritten —
 * an empty `data:` URL would show a state no user has.
 *
 * Fails when the face never comes: a frame with a spinner proves loading,
 * not listening, and the real source is what failed.
 */
export async function settlePlayer(page: Page): Promise<void> {
  const spinner = page.locator(PLAYER_SPINNER);
  await spinner
    .waitFor({ state: "detached", timeout: 20_000 })
    .catch(() => undefined);
  if (await spinner.isVisible().catch(() => false)) {
    throw new Error("the listen player never left its loading face");
  }
  // The clip is short but real: wait for playback to finish so the frame
  // always shows the idle play button, not a timing-dependent pause icon.
  await page
    .waitForFunction(
      () =>
        Array.from(
          document.querySelectorAll(
            '[data-testid="phrase-audio-player"] audio',
          ),
        ).every((audio) => (audio as HTMLAudioElement).paused),
      null,
      { timeout: 20_000 },
    )
    .catch(() => {
      throw new Error("the listen player never settled into its idle face");
    });
}

/**
 * The base text of the whole answer-side sentence block: every line is
 * read, furigana markup is dropped, and the result must equal one of the
 * two seeded phrases. The dictionary loads in phases after the answer
 * button mounts, so its spinner is waited out first — otherwise a
 * healthy card reads as a drift. The wait is loud (no `catch`): a
 * swallowed timeout would let the run continue blind (origa#2836).
 * Its budget sits above the product dictionary budget (30 s), so an
 * expired warm-up fails on the token gate below instead of racing the
 * spinner count — absence of the spinner alone also passes on the
 * plain fallback, whose base text matches the seeded phrase while the
 * frame shows no furigana. Tokens exist only in the ready branch.
 *
 * The spinner gate is a count gate, not `waitFor({ state:
 * "detached" })`: the seeded phrase splits into two sentences, each
 * its own `TranslatorText` (`phrase_card.rs`), so up to two spinners
 * stand in the card at once — and `locator.waitFor` runs in strict
 * mode, throwing on the second element instead of waiting. The count
 * gate is safe for any number of spinners.
 */
async function phraseAnswerBaseText(page: Page): Promise<string> {
  await expect(page.locator(DICT_LOADING)).toHaveCount(0, {
    timeout: 45_000,
  });
  const block = page.locator(ANSWER_SENTENCES);
  await block.waitFor({ state: "visible", timeout: 30_000 });
  await block
    .locator(".token-word, .token-plain")
    .first()
    .waitFor({ state: "visible", timeout: 30_000 });
  return await block.evaluate((element) => {
    const clone = element.cloneNode(true) as HTMLElement;
    clone.querySelectorAll("rt, rp").forEach((node) => node.remove());
    return (clone.textContent ?? "").trim();
  });
}

/**
 * The lesson header and every control must lie inside the viewport
 * after the answer-side centering scroll (uwuwu#2249). Playwright
 * visibility is not enough: an element scrolled above the fold still
 * counts as visible, so the bbox is measured directly. The evaluate
 * callback is self-contained (serialized into the page).
 */
async function assertLessonHeaderInViewport(page: Page): Promise<void> {
  const boxes = await page.evaluate(() => {
    const ids = [
      "lesson-header",
      "lesson-back-btn",
      "lesson-mute-btn",
      "lesson-report-btn",
    ];
    return ids.map((id) => {
      const element = document.querySelector(`[data-testid="${id}"]`);
      if (!element) {
        return {
          id,
          top: -1,
          bottom: -1,
          width: 0,
          innerHeight: window.innerHeight,
        };
      }
      const rect = element.getBoundingClientRect();
      return {
        id,
        top: rect.top,
        bottom: rect.bottom,
        width: rect.width,
        innerHeight: window.innerHeight,
      };
    });
  });
  for (const box of boxes) {
    if (box.top < 0 || box.bottom > box.innerHeight || box.width <= 0) {
      throw new Error(
        `phrase-listen: lesson header control "${box.id}" outside the viewport after centering the next button: top=${box.top.toFixed(1)} bottom=${box.bottom.toFixed(1)} innerHeight=${box.innerHeight} width=${box.width.toFixed(1)}`,
      );
    }
  }
}

/**
 * Opens the answer side with a fixed control and proves that the card
 * carries one of the seeded phrases. A quiz option would be shuffled
 * over profile-dependent distractors; "Не знаю" is the same verdict on
 * every profile.
 */
async function capturePairedAnswer(page: Page, sink: ShotSink): Promise<void> {
  await page.getByTestId("quiz-dont-know-btn").click();
  // The answer side remounts the player: settle it on the real source
  // again, so the answer frame has the same idle face as the question.
  await settlePlayer(page);
  const next = page.getByTestId("lesson-card-next-btn");
  await next.waitFor({ state: "visible", timeout: 30_000 });
  // The answer side is taller than the viewport: center the marker so
  // its whole control is in the frame. Centering must not scroll the
  // lesson header out of the frame (uwuwu#2249): the header sticks to
  // the top (header.rs), and the bbox assert below fails the capture
  // if any header control leaves the viewport.
  await next.evaluate((element) => element.scrollIntoView({ block: "center" }));
  await assertLessonHeaderInViewport(page);
  // uwuwu#2251: the result side must not repeat the question
  // instruction, and the translation (the answer block's translation of
  // the right option, uwuwu#2994) must appear exactly once in the card.
  const cardText = await page
    .locator('[data-testid="lesson-card-root"]')
    .innerText();
  expect(
    cardText,
    "the choose-answer instruction must not repeat on the result",
  ).not.toContain("Выберите правильный ответ:");
  await page
    .getByTestId("quiz-result-body")
    .waitFor({ state: "visible", timeout: 10_000 });
  expect(
    await page.getByTestId("quiz-feedback-strip").isVisible(),
    "no verdict strip below the card",
  ).toBe(false);
  const normalize = (value: string): string =>
    value
      .split(/\s+/)
      .filter((part) => part !== "")
      .join(" ");
  const translation = normalize(
    (await page.locator('[data-testid="phrase-translation"]').innerText()) ??
      "",
  );
  expect(translation, "the result body carries the translation").not.toBe("");
  expect(
    normalize(cardText).split(translation).length - 1,
    "the translation is shown exactly once",
  ).toBe(1);
  const answerText = await phraseAnswerBaseText(page);
  if (!(PAIRED_TEXTS as readonly string[]).includes(answerText)) {
    throw new Error(
      `phrase-listen: answer text "${answerText}" is not one of the seeded phrases — re-pin (end2end/AGENTS.md, «Fixed lesson hands»)`,
    );
  }
  await sink.shot("phrase-listen-answer", {
    marker: "lesson-card-next-btn",
  });
}

/** Names a mounted card and logs the timing of the first one. */
async function probeCard(
  page: Page,
  card: number,
  entered: number,
): Promise<LessonKind> {
  const kind = await settledKind(page);
  console.log(`[shots] card ${card}: kind ${kind}`);
  if (card === 1) {
    console.log(
      `[shots] phrase-listen: first card settled in ${Date.now() - entered} ms`,
    );
  }
  return kind;
}

/** Reveals and advances a card that has no frame in this scenario. */
async function advanceCard(page: Page): Promise<boolean> {
  const revealed = await clickFirstVisible(page, REVEALS, 3_000).catch(
    () => null,
  );
  const advanced = revealed
    ? await clickFirstVisible(page, ADVANCES, 3_000).catch(() => null)
    : await clickFirstVisible(page, ADVANCES, 2_000).catch(() => null);
  return advanced !== null;
}

/** The walk itself: the scenario calls it with its sink. */
export async function captureListenHand(
  page: Page,
  sink: ShotSink,
): Promise<void> {
  const pin = requiredPin("lesson-phrase-listen");
  const order = requiredExpect(pin, "lesson-phrase-listen");
  // The seed is proved from the stored record, not from what the preset
  // believes it wrote — a stale or partial seed fails before any frame.
  await assertNoLoosePhraseCards(page);
  // The route must be installed before the first navigation: the player
  // prefetches its clip on mount, so a late route leaves a spinner behind.
  await installPhraseAudio(page);
  const entered = Date.now();
  await page.goto(pinnedLessonRoute(pin));
  await page
    .getByTestId("lesson-page")
    .waitFor({ state: "visible", timeout: 90_000 });

  const seen: LessonKind[] = [];
  for (let card = 1; card <= order.withinCards; card += 1) {
    if (await visible(page, '[data-testid="lesson-complete-screen"]')) break;
    const kind = await probeCard(page, card, entered);
    seen.push(kind);
    if (kind === "phrase-listen") {
      // Do not frame a hand the catalog did not order. The final
      // `expectPinnedHand` reports the drift with the measured card.
      if (order.atCard !== undefined && card !== order.atCard) break;
      await settlePlayer(page);
      await sink.shot("phrase-listen-question", {
        marker: "phrase-audio-player",
      });

      await capturePairedAnswer(page, sink);
      break;
    }
    // The writing card reveals by drawing strokes — no walk gets past it.
    if (kind === "writing") break;
    if (!(await advanceCard(page))) break;
  }
  expectPinnedHand(seen, order, "lesson-phrase-listen");
}

export const lessonPhraseListenScenario: ShotScenario = {
  ...descriptors["lesson-phrase-listen"],
  async run({ page }, sink) {
    await captureListenHand(page, sink);
  },
};
