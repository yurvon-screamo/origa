import { descriptors } from "./inventory.generated.ts";
/**
 * The kinds a walk can meet in a lesson hand — one source for the
 * detectors (`scenarios/review-body.ts`) and for the orders of the
 * scenarios.
 */
export type LessonKind =
  | "phrase-listen"
  | "grammar-quiz"
  | "example"
  | "quiz"
  | "yesno"
  | "audio-recall"
  | "counter-bindings"
  | "normal"
  | "writing"
  /** No marker matched — the walk cannot name the card. */
  | "unknown";

/** The acquaintance part of a pin: the grammar card a seed-only pin orders. */
export interface AcquaintancePin {
  /** The card id the presentation and the training must deal first (by grammar). */
  grammarCardId: string;
}

/** What a scenario orders from the hand it opens. */
export interface LessonPin {
  /** The seed of the lesson build: `/lesson?seed=<seed>`. */
  seed: number;
  /**
   * The kind the hand must deal within `withinCards` walked cards.
   * `atCard` is the measured 1-based position of its first dealt card;
   * without it only the upper window is enforced. Absent on a seed-only
   * pin (an acquaintance scenario orders no review kind).
   */
  expect?: { kind: LessonKind; withinCards: number; atCard?: number };
  /** The acquaintance order, when the scenario pins the acquaintance hand. */
  acquaintance?: AcquaintancePin;
  /** Why this scenario needs a fixed hand. */
  note: string;
}

/** The section of `end2end/AGENTS.md` the drift error points at. */
const REPIN_PROCEDURE = "end2end/AGENTS.md, «Fixed lesson hands»";

/** The scenario's pin from the catalog — a pinned scenario cannot run without one. */
export function requiredPin(scenarioId: string): LessonPin {
  const descriptor = descriptors[scenarioId];
  if (descriptor?.lessonSeed === undefined) {
    throw new Error(`${scenarioId} requires a lesson pin`);
  }
  return descriptor.lessonSeed;
}

/**
 * The lesson route that builds the pinned hand.
 */
export function pinnedLessonRoute(pin: LessonPin): string {
  return `/lesson?seed=${pin.seed}`;
}

/**
 * The expect order of a pin, for the walks that consume one. A seed-only
 * pin (no `expect`) refuses walks loudly: acquaintance slides are not
 * lesson kinds, and a walk over them would silently misname the hand.
 */
export function requiredExpect(
  pin: LessonPin,
  scenarioId: string,
): NonNullable<LessonPin["expect"]> {
  if (pin.expect === undefined) {
    throw new Error(
      `${scenarioId} carries a seed-only pin (no expect order) — walks do not apply; re-pin (${REPIN_PROCEDURE})`,
    );
  }
  return pin.expect;
}

/**
 * Fails a walk that did not meet the ordered kind in time.
 *
 * A pinned hand is fixed; a miss means the product changed what it draws
 * from its lesson randomizer — the seed must be re-picked, not rerolled.
 */
export function expectPinnedHand(
  seenKinds: readonly LessonKind[],
  expect: LessonPin["expect"],
  scenarioId: string,
): void {
  if (expect === undefined) {
    throw new Error(
      `pinned lesson drifted: scenario ${scenarioId} carries no expect order (seed-only pin) — re-pin (${REPIN_PROCEDURE})`,
    );
  }
  const first = seenKinds.indexOf(expect.kind);
  const position =
    expect.atCard === undefined
      ? first >= 0 && first < expect.withinCards
      : first === expect.atCard - 1;
  if (position) return;
  const order =
    expect.atCard === undefined
      ? `within ${expect.withinCards} cards`
      : `on card ${expect.atCard}`;
  throw new Error(
    `pinned lesson drifted: expected ${expect.kind} ${order}, saw [${seenKinds.join(", ")}] — re-pin (${REPIN_PROCEDURE})`,
  );
}

/**
 * Fails a pinned walk that did not capture every goal of its scenario.
 * Same meaning as `expectPinnedHand`: the hand is fixed, a miss is a
 * re-pick of the seed.
 */
export function expectPinnedGoals(
  captured: ReadonlySet<string>,
  goals: ReadonlySet<string>,
  withinCards: number,
): void {
  const missing = [...goals].filter((goal) => !captured.has(goal));
  if (missing.length === 0) return;
  throw new Error(
    `pinned lesson drifted: scenario goals [${missing.join(", ")}] not captured within ${withinCards} cards — re-pin (${REPIN_PROCEDURE})`,
  );
}

/**
 * The kinds a first-frame walk frames (uwuwu#2863): the scenario's goals
 * plus the ordered kind. `null` (flag off) frames every QUESTION_SHOTS
 * card, as before.
 */
export function firstFrameKinds(
  goals: ReadonlySet<string>,
  orderedKind: LessonKind,
  enabled: boolean,
): Set<string> | null {
  return enabled ? new Set<string>([...goals, orderedKind]) : null;
}

/**
 * Whether this card is framed under a first-frame walk: its kind is a
 * framed kind not yet captured. With no restriction (`null`) every
 * QUESTION_SHOTS card is framed.
 */
export function framesFirstOfKind(
  frameKinds: ReadonlySet<string> | null,
  capturedKinds: ReadonlySet<string>,
  kind: LessonKind,
): boolean {
  return (
    frameKinds === null || (frameKinds.has(kind) && !capturedKinds.has(kind))
  );
}

/**
 * Runs `frame` only when the walk allows this card's frame, else yields
 * the fallback — the first-frame dispatch of a pinned walk (uwuwu#2863).
 */
export async function frameWhenAllowed<T>(
  allowed: boolean,
  frame: () => Promise<T>,
  fallback: T,
): Promise<T> {
  return allowed ? await frame() : fallback;
}

/**
 * The rule of a pinned walk: it goes on until the order and the goals of
 * the scenario are all captured, never past `withinCards`.
 *
 * Both walks carry a pin — the order is always part of the stop, so the
 * signature has no “goals only” mode.
 */
export function shouldStopWalk(
  passed: ReadonlySet<string>,
  stop: { expect: LessonPin["expect"]; goals: ReadonlySet<string> },
): boolean {
  if (stop.expect === undefined) {
    throw new Error(
      `shouldStopWalk refuses a seed-only pin: no expect order to stop on — re-pin (${REPIN_PROCEDURE})`,
    );
  }
  const expectMet = passed.has(stop.expect.kind);
  const goalsMet = [...stop.goals].every((goal) => passed.has(goal));
  return expectMet && goalsMet;
}
