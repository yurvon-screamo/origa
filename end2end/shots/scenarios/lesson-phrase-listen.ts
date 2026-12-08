import type { Page } from "@playwright/test";
import { fileURLToPath } from "node:url";

import { descriptors } from "../catalog.ts";
import { assertNoLoosePhraseCards } from "../presets/phrase-listen.ts";
import {
  expectPinnedHand,
  pinnedLessonRoute,
  requiredPin,
  type LessonKind,
} from "../pin.ts";
import type { ShotScenario } from "../scenario.ts";
import type { ShotSink } from "../types.ts";
import {
  ADVANCES,
  REVEALS,
  clickFirstVisible,
  detectKindNow,
} from "./review-body.ts";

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
 * The player gets the real corpus clips, served as fixtures for the two
 * seeded phrase ids: the local corpus has no `phrases/audio/`, so an
 * unrouted request would leave the player on its spinner. The frame must
 * show the face a user sees with a working source, not one forced by an
 * empty `data:` URL.
 */

/** The settle time before a fresh card is probed: it mounts a moment after the advance click. */
const CARD_SETTLE_MS = 700;
/** Probes for a card that has not named itself yet: an unmounted card reads "unknown". */
const UNKNOWN_PROBES = 3;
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
 * The two real corpus clips the seeded phrases play (`<phrase_id>.opus`).
 * Bytes come from the production CDN, so the frame shows a working source
 * without depending on the network during capture. An id outside this
 * table is a drift, not a clip to fake.
 */
const AUDIO_FIXTURES: Record<string, string> = Object.fromEntries(
  [
    "00000000000011FR8YW9DXRPTJ",
    "0000000000003TJXKAQM1NCC1C",
  ].map((id) => [
    id,
    fileURLToPath(new URL(`../fixtures/audio/${id}.opus`, import.meta.url)),
  ]),
);

/** Serves the real clips through the app's own prefetch → blob → play path. */
export async function installPhraseAudio(page: Page): Promise<void> {
  await page.route(AUDIO_PATTERN, async (route) => {
    const key = route
      .request()
      .url()
      .split("/")
      .pop()
      ?.replace(/\.opus$/, "");
    const fixture = key === undefined ? undefined : AUDIO_FIXTURES[key];
    if (fixture === undefined) {
      throw new Error(
        `phrase-listen: unknown audio key "${key ?? ""}" — re-pin (end2end/AGENTS.md, «Fixed lesson hands»)`,
      );
    }
    await route.fulfill({ path: fixture, contentType: "audio/ogg" });
  });
}

async function visible(page: Page, selector: string): Promise<boolean> {
  return await page
    .locator(selector)
    .first()
    .isVisible()
    .catch(() => false);
}

/** The kind of the mounted card; "unknown" only after the card had time to mount. */
export async function settledKind(page: Page): Promise<LessonKind> {
  for (let probe = 0; probe < UNKNOWN_PROBES; probe += 1) {
    await page.waitForTimeout(CARD_SETTLE_MS);
    const kind = await detectKindNow(page);
    if (kind !== "unknown") return kind;
  }
  return "unknown";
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
}

/**
 * The base text of the whole answer-side sentence block: every line is
 * read, furigana markup is dropped, and the result must equal one of the
 * two seeded phrases. The dictionary loads in phases after the answer
 * button mounts, so its spinner is waited out first — otherwise a
 * healthy card reads as a drift.
 */
async function phraseAnswerBaseText(page: Page): Promise<string> {
  await page
    .locator(DICT_LOADING)
    .waitFor({ state: "detached", timeout: 30_000 })
    .catch(() => undefined);
  const block = page.locator(ANSWER_SENTENCES);
  await block.waitFor({ state: "visible", timeout: 30_000 });
  return await block.evaluate((element) => {
    const clone = element.cloneNode(true) as HTMLElement;
    clone.querySelectorAll("rt, rp").forEach((node) => node.remove());
    return (clone.textContent ?? "").trim();
  });
}

/**
 * Opens the answer side with a fixed control and proves that the card
 * carries one of the seeded phrases. A quiz option would be shuffled
 * over profile-dependent distractors; "Не знаю" is the same verdict on
 * every profile.
 */
async function capturePairedAnswer(page: Page, sink: ShotSink): Promise<void> {
  await page.getByTestId("quiz-dont-know-btn").click();
  // The player keeps its loading face after the reveal if the headless
  // browser never started the audio: a frame with a spinner proves
  // loading, not listening. Settle it again on the answer side.
  await settlePlayer(page);
  const next = page.getByTestId("lesson-card-next-btn");
  await next.waitFor({ state: "visible", timeout: 30_000 });
  // The answer side is taller than the viewport: center the marker so
  // its whole control is in the frame. The progress strip may stay
  // above the fold on short desktop viewports — that is product layout,
  // not a marker problem.
  await next.evaluate((element) => element.scrollIntoView({ block: "center" }));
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
  for (let card = 1; card <= pin.expect.withinCards; card += 1) {
    if (await visible(page, '[data-testid="lesson-complete-screen"]')) break;
    const kind = await probeCard(page, card, entered);
    seen.push(kind);
    if (kind === "phrase-listen") {
      // Do not frame a hand the catalog did not order. The final
      // `expectPinnedHand` reports the drift with the measured card.
      if (pin.expect.atCard !== undefined && card !== pin.expect.atCard) break;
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
  expectPinnedHand(seen, pin.expect);
}

export const lessonPhraseListenScenario: ShotScenario = {
  ...descriptors["lesson-phrase-listen"],
  async run({ page }, sink) {
    await captureListenHand(page, sink);
  },
};
