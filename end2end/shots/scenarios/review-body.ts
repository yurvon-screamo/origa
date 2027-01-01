export type { CardStep }; // used by split siblings (uwuwu#3493)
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
import { clickControl, visibleNow } from "./step-locator.ts";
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
import {
  kindFromMarkers,
  detectKind,
  detectKindNow,
  frameQuestion,
  stepThroughCard,
} from "./review-body-part-c.ts";
import { settledKind, captureReviewBody } from "./review-body-part-d.ts";
export { settledKind, captureReviewBody };

export { detectKind, detectKindNow };

export { QUESTION_MARKERS, REVEALS, ADVANCES, CARD_SETTLE_MS, advanceStep };

export { clickFirstVisible, isVisible, waitForKanjiDiagram };

/** Clicks the first of the given test ids that is on screen. */

/**
 * The marker of the PhraseListen card. Checked inside an already matched
 * `quiz` — the card carries quiz option buttons too, and a first-position
 * probe would cost every other card the full miss timeout.
 */

/** The question kinds of the review body, in the order the walk checks them. */

/** Waits for a locator to be visible; a miss is not an assertion failure. */

/**
 * The kind of a card by its markers — one rule for every detector: the
 * first marker of `QUESTION_MARKERS` that matches names the kind, and a
 * matched `quiz` is a `phrase-listen` when the listen player is on screen
 * too (the card carries quiz option buttons).
 */

/**
 * The kind of the current card, "unknown" when no marker matches. Waits
 * out a missing marker (2 s each) — for a card known to be mounted.
 */

/**
 * The kind on screen right now, "unknown" when nothing matched — no
 * waiting: for walks that settle the card themselves and cannot afford
 * a miss timeout per marker.
 */

/** The settle time before a fresh card is probed: it mounts a moment after the advance click. */

/** Probes for a card that has not named itself yet: an unmounted card reads "unknown". */

/**
 * The kind of the mounted card; "unknown" only after the card had time to
 * mount. The shared detector of every pinned walk — a card that mounts a
 * moment after the advance click reads "unknown" for the first probe.
 */

/**
 * The kinds framed on the question side, before the reveal click, with
 * the marker that must be on screen: a quiz reveals itself by clicking
 * an option, and the yesno and normal markers disappear on reveal.
 * Every other kind is revealed and advanced past without a frame:
 * audio-recall is proven by its own scenario, and an unknown card has
 * no row to prove.
 */

/**
 * uwuwu#2250: when the card carries a stroke-order container, its
 * diagram (or the text fallback) must be settled before the frame —
 * never a blank pause slot. A container absent on most cards passes
 * instantly. But a container that is present and still empty after
 * the bounded wait fails loudly (test-review Low on #2250): silently
 * framing the empty slot would bake the missing-diagram symptom
 * into a baseline. Raw selector by sanction: the animation
 * container carries no data-testid. Exported for the unit pin.
 */

/** Frames the question side of a card when its kind has a row proof; returns whether a frame landed. */

/** The control lists one step probes: the reveal side and the advance side. */
export interface StepControls {
  reveals: readonly string[];
  advances: readonly string[];
}

/**
 * Takes one step past the current card: reveal with the first live control
 * of `reveals`, then advance with the first live control of `advances`.
 *
 * - `advanced`: the hand went on to the next card;
 * - `next`: nothing to reveal here (a quiz result screen, or a card the
 *   visit already revealed) — the advance control moved the walk on;
 * - `stop`: no control moved the walk — the hand ended or its controls
 *   changed shape.
 *
 * Every caller reaches this point with the card settled (`settledKind` or
 * `detectKind` waited for it) and after the visit acted on it. The reveal
 * is therefore either on screen now or gone for good — a single-select
 * quiz the visit submitted, a card without a reveal control — so it is
 * read without waiting: a bounded probe would pay for its absence on every
 * such step. Only the answer side, which mounts after the reveal click,
 * gets a wait. A first card that cannot be revealed is a broken selector:
 * it fails loudly instead of silently shrinking the coverage.
 */

/** The sampling walk's step: every known control, the long probe budget. */

interface CardStep {
  kind: LessonKind;
  framed: boolean;
  stop: boolean;
}

/**
 * Frames and advances one card. `null` means the hand ended — the walk
 * stops without a card to record.
 *
 * A screen without a kind but with an advance control (a quiz result, an
 * unavailable example card) takes a step and is not a drift: the walk must
 * get past it. A screen without a kind and without a control ends the walk,
 * and a first card in that shape fails loudly inside `advancePastReveal`.
 */

/** What a pinned walk must meet: the ordered kind and the scenario's frames. */
export interface WalkTarget {
  /** The scenario whose pin this is — named in every drift error. */
  scenarioId: string;
  expect: NonNullable<LessonPin["expect"]>;
  goals: ReadonlySet<string>;
  /**
   * Frame only the first card of each goal kind and of the ordered kind;
   * cards of every other kind are walked past without a frame
   * (uwuwu#2863). The emitted set is then exactly the goal kinds plus the
   * ordered kind, one frame each — the inventory names them exactly.
   * Off by default: other walks keep framing every QUESTION_SHOTS card.
   */
  firstFrameOfKind?: boolean;
}

/**
 * Walks the review body of a pinned scenario: every card is revealed and
 * advanced; the question-side kinds (QUESTION_SHOTS) are also captured —
 * unless the target carries `firstFrameOfKind`, where only the first
 * card of each goal kind and of the ordered kind is framed and every
 * other kind is walked past without a frame (uwuwu#2863).
 *
 * The captures are named `review-body-<kind>-<card>` — the kind depends on
 * the lesson randomizer's draw, which is exactly the coverage the semantic
 * examiner grades (see the `review-body-*` wildcard in the exam model).
 *
 * Returns the kinds whose question-side frames settled (the marker wait
 * rejects a frame whose row source is not on screen).
 *
 * The walk goes on until the ordered kind and the scenario's goals are
 * captured, and a hand that dealt neither the order nor every goal fails as
 * a drift — a fixed hand has no rerolls. The pin is a required argument: a
 * scenario without one does not compile.
 */
