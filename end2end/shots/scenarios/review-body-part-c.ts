// Part of `review-body.ts`, extracted without behavior change (uwuwu#3493).
import { type Locator, type Page } from "@playwright/test";
import {
  expectPinnedGoals,
  expectPinnedHand,
  firstFrameKinds,
  frameWhenAllowed,
  framesFirstOfKind,
  shouldStopWalk,
  type LessonKind,
  type LessonPin,
} from "../pin.ts";
import type { ShotSink } from "../types.ts";
import {
  clickFirstVisible,
  isVisible,
  waitForKanjiDiagram,
} from "./review-body-part-a.ts";
import {
  PHRASE_LISTEN_MARKER,
  QUESTION_MARKERS,
  REVEALS,
  ADVANCES,
  firstVisible,
  CARD_SETTLE_MS,
  UNKNOWN_PROBES,
  QUESTION_SHOTS,
  advanceStep,
  advancePastReveal,
} from "./review-body-part-b.ts";
import type { CardStep } from "./review-body";

export async function kindFromMarkers(
  matches: (selector: string) => Promise<boolean>,
): Promise<LessonKind> {
  for (const [name, selector] of QUESTION_MARKERS) {
    if (!(await matches(selector))) continue;
    if (name !== "quiz") return name;
    return (await matches(PHRASE_LISTEN_MARKER)) ? "phrase-listen" : "quiz";
  }
  return "unknown";
}

export async function detectKind(page: Page): Promise<LessonKind> {
  return await kindFromMarkers(
    async (selector) => (await firstVisible(page, selector)) !== null,
  );
}

export async function detectKindNow(page: Page): Promise<LessonKind> {
  return await kindFromMarkers(async (selector) =>
    page
      .locator(selector)
      .first()
      .isVisible()
      .catch(() => false),
  );
}

export async function frameQuestion(
  page: Page,
  sink: ShotSink,
  kind: LessonKind,
  card: number,
): Promise<boolean> {
  // Kinds outside QUESTION_SHOTS carry no row proof — no frame.
  const questionMarker = QUESTION_SHOTS[kind];
  if (questionMarker === undefined) return false;
  await page.waitForTimeout(700);
  await waitForKanjiDiagram(page);
  const entry = await sink.shot(`review-body-${kind}-${card}`, {
    marker: questionMarker,
  });
  return entry.file !== "";
}

export async function stepThroughCard(
  page: Page,
  sink: ShotSink,
  card: number,
  frameKind: (kind: LessonKind) => boolean,
): Promise<CardStep | null> {
  const completeShown = await page
    .getByTestId("lesson-complete-screen")
    .waitFor({ state: "visible", timeout: 2_000 })
    .then(() => true)
    .catch(() => false);
  if (completeShown) return null;

  const kind = await detectKind(page);
  console.log(`[shots] card ${card}: kind ${kind}`);
  // The kanji constructor (kind "writing") reveals by CHECKING the
  // placement: click the check button, then the next-card button —
  // the generic reveal probe can never pass it, so it is advanced
  // here directly, before the probe. No frame: the constructor has
  // its own scenario (lesson-kanji-triad).
  if (kind === "writing") {
    console.log(`[shots] card ${card}: kanji constructor, checking it`);
    await page
      .getByTestId("kanji-constructor-check")
      .click({ timeout: 4_000 })
      .catch(() => undefined);
    await page.waitForTimeout(500);
    await page
      .getByTestId("lesson-card-next-btn")
      .click({ timeout: 4_000 })
      .catch(() => undefined);
    await page.waitForTimeout(400);
    return { kind, framed: false, stop: false };
  }
  const framed = await frameWhenAllowed(
    frameKind(kind),
    () => frameQuestion(page, sink, kind, card),
    false,
  );
  // A card kind whose controls this walk does not know stops the walk,
  // not the capture — the exam grades what was collected (a pinned
  // walk reports it as a drift below).
  const advanced = await advancePastReveal(page, card);
  return { kind, framed, stop: advanced === "stop" };
}
