import assert from "node:assert/strict";
import { test } from "node:test";

import type { BrowserContext, Locator, Page } from "@playwright/test";

import { captureReviewBody } from "./review-body.ts";
import {
  clickFirstVisible,
  detectKind,
  detectKindNow,
} from "./review-body-detection.ts";
import { lessonReviewBodyScenario } from "./lesson-review-body.ts";
import { requiredPin, type LessonKind } from "../pin.ts";
import type { ShotContext, ShotSink } from "../types.ts";
import type { ShotEntry } from "../manifest.ts";

// The fake page models a lesson as a linear list of screens: every click
// on a visible element advances to the next screen. That is enough for
// the contracts under test here — stop conditions, captured counts,
// frame names and the reroll budget. The quiz test reads the page at
// the moment of sink.shot, so it pins the "frame before click" order.
// Unsupported selectors fail loudly so a new selector shape in the walk
// cannot silently pass against a broken model.

interface FakeElement {
  tag: string;
  testid?: string;
  classes?: string[];
}

type FakeScreen = FakeElement[];

/** Resolves the CSS shapes QUESTION_MARKERS and REVEALS/ADVANCES use. */
function matchesSelector(element: FakeElement, selector: string): boolean {
  const attr = selector.match(/^(?:([a-z]+))?\[data-testid(\^?)="([^"]+)"\]$/);
  if (attr) {
    const [, tag, caret, value] = attr;
    if (tag && element.tag !== tag) return false;
    const testid = element.testid ?? "";
    return caret === "^" ? testid.startsWith(value) : testid === value;
  }
  const classSel = selector.match(/^([a-z]+)\.([a-z-]+)$/);
  if (classSel) {
    const [, tag, cls] = classSel;
    return element.tag === tag && (element.classes ?? []).includes(cls);
  }
  throw new Error(`fake page: unsupported selector "${selector}"`);
}

class FakeLocator {
  private page: FakePage;
  private matches: (element: FakeElement) => boolean;

  constructor(page: FakePage, matches: (element: FakeElement) => boolean) {
    this.page = page;
    this.matches = matches;
  }

  first(): FakeLocator {
    return this;
  }

  async waitFor(_options: {
    state: string;
    timeout?: number;
  }): Promise<Locator> {
    if (this.visible()) return this as unknown as Locator;
    throw new Error("fake page: element not visible");
  }

  async click(_options?: { timeout?: number }): Promise<void> {
    if (!this.visible()) throw new Error("fake page: element not clickable");
    this.page.advance();
  }

  isVisible(): Promise<boolean> {
    return Promise.resolve(this.visible());
  }

  private visible(): boolean {
    return this.page.currentScreen().some(this.matches);
  }
}

class FakePage {
  /** Elements visible on every screen regardless of the lesson state. */
  chrome: FakeElement[] = [];

  private lessons: FakeScreen[][];
  private lessonIndex = 0;
  private screenIndex = 0;
  private loaded = false;

  constructor(lessons: FakeScreen[][]) {
    this.lessons = lessons;
  }

  /**
   * The first goto loads the initial lesson script; every next goto is
   * a reload — the views regenerate, the next script takes over.
   */
  urls: string[] = [];

  goto(url: string): Promise<unknown> {
    this.urls.push(url);
    if (this.loaded && this.lessonIndex < this.lessons.length - 1)
      this.lessonIndex += 1;
    this.loaded = true;
    this.screenIndex = 0;
    return Promise.resolve();
  }

  currentScreen(): FakeElement[] {
    const lesson =
      this.lessons[Math.min(this.lessonIndex, this.lessons.length - 1)];
    return [
      ...this.chrome,
      ...(lesson[Math.min(this.screenIndex, lesson.length - 1)] ?? []),
    ];
  }

  advance(): void {
    this.screenIndex += 1;
  }

  getByTestId(testid: string): FakeLocator {
    return new FakeLocator(this, (element) => element.testid === testid);
  }

  locator(selector: string): FakeLocator {
    return new FakeLocator(this, (element) =>
      matchesSelector(element, selector),
    );
  }

  waitForTimeout(_ms: number): Promise<void> {
    return Promise.resolve();
  }
}

/** The `ShotSink` a scenario writes its screens into. */
function fakeSink(): ShotSink & { names: string[] } {
  const names: string[] = [];
  return {
    names,
    entries: [],
    shot: async (name: string) => {
      names.push(name);
      return { screen: name, file: "fake.png" } as unknown as ShotEntry;
    },
  };
}

/**
 * A pinned target of the walk: the order it must meet and the frames it
 * must capture inside the window.
 */
function pinned(
  kind: LessonKind,
  withinCards = 6,
  goals: string[] = [],
): {
  scenarioId: string;
  expect: { kind: LessonKind; withinCards: number };
  goals: Set<string>;
} {
  return {
    scenarioId: "review-body-test",
    expect: { kind, withinCards },
    goals: new Set(goals),
  };
}

const el = (testid: string): FakeElement => ({ tag: "div", testid });
const revealScreen: FakeScreen = [el("lesson-show-answer-btn")];
const yesnoScreen: FakeScreen = [el("yesno-yes-btn"), el("yesno-no-btn")];
const ratingScreen: FakeScreen = [
  el("lesson-rating-btn-again"),
  el("lesson-card-next-btn"),
];
const completeScreen: FakeScreen = [el("lesson-complete-screen")];
const writingScreen: FakeScreen = [
  el("kanji-constructor-bank"),
  el("kanji-constructor-check"),
  el("lesson-card-next-btn"),
];

function normalLesson(cards = 2): FakeScreen[] {
  const screens: FakeScreen[] = [];
  for (let i = 0; i < cards; i++) screens.push(revealScreen, ratingScreen);
  return [...screens, completeScreen];
}

test("a constructor card holding the first screen is checked and walked past", async () => {
  // One lesson: the constructor opens the review body; the walk checks
  // it empty and advances — unlike the removed sensor-writing card it
  // has a check control and a way past.
  const page = new FakePage([[writingScreen, revealScreen]]);
  const sink = fakeSink();

  const kinds = await captureReviewBody(
    page as unknown as Page,
    sink,
    pinned("writing"),
  );

  assert.deepEqual(kinds, new Set(["normal"]));
  assert.deepEqual(sink.names, ["review-body-normal-2"]);
});

test("the walk stops on the first captured card once the order is met", async () => {
  // The pinned hand is ordered by the catalog: a fixed window and a met
  // order mean the rest of the hand is not sampled.
  const page = new FakePage([normalLesson(2)]);
  const sink = fakeSink();

  const kinds = await captureReviewBody(
    page as unknown as Page,
    sink,
    pinned("normal"),
  );

  assert.deepEqual(kinds, new Set(["normal"]));
  assert.deepEqual(sink.names, ["review-body-normal-1"]);
});

test("a constructor card deeper in the lesson is walked past with the frames already collected", async () => {
  const page = new FakePage([[...normalLesson(2).slice(0, 4), writingScreen]]);
  const sink = fakeSink();

  const kinds = await captureReviewBody(
    page as unknown as Page,
    sink,
    pinned("writing", 6, ["normal"]),
  );

  assert.deepEqual(kinds, new Set(["normal"]));
  assert.deepEqual(sink.names, [
    "review-body-normal-1",
    "review-body-normal-2",
  ]);
});

test("a genuinely unknown first card must still fail loudly", async () => {
  const page = new FakePage([[[el("some-future-widget")]]]);
  const sink = fakeSink();

  await assert.rejects(
    captureReviewBody(page as unknown as Page, sink, pinned("normal")),
    /did not reveal its first card/,
  );
});

test("a quiz frame is taken while the options are still on screen", async () => {
  const quizScreen: FakeScreen = [
    { tag: "button", testid: "quiz-option-0" },
    el("quiz-submit-btn"),
  ];
  const page = new FakePage([[quizScreen, completeScreen]]);
  const screensAtShot: string[][] = [];
  const sink = fakeSink();
  sink.shot = async (name: string) => {
    screensAtShot.push(
      page.currentScreen().map((element) => element.testid ?? ""),
    );
    sink.names.push(name);
    return { screen: name, file: "fake.png" } as unknown as ShotEntry;
  };

  const kinds = await captureReviewBody(
    page as unknown as Page,
    sink,
    pinned("quiz"),
  );

  assert.deepEqual(kinds, new Set(["quiz"]));
  assert.deepEqual(sink.names, ["review-body-quiz-1"]);
  assert.ok(screensAtShot[0]?.includes("quiz-option-0"));
});

test("an unsettled marker does not count the kind, but the walk goes on", async () => {
  // The marker wait rejected the frame (entry.file === ""): the kind
  // must not be reported as captured — yet the walk still reveals and
  // advances past the card instead of dying on a missing proof.
  const page = new FakePage([[revealScreen, ratingScreen, completeScreen]]);
  const sink = fakeSink();
  sink.shot = async (name: string) => {
    sink.names.push(name);
    return { screen: name, file: "" } as unknown as ShotEntry;
  };

  const kinds = await captureReviewBody(
    page as unknown as Page,
    sink,
    pinned("normal"),
  );

  assert.deepEqual(kinds, new Set());
  assert.deepEqual(sink.names, ["review-body-normal-1"]);
});

test("a yes/no frame is taken while the ДА/НЕТ row is still on screen", async () => {
  const page = new FakePage([[yesnoScreen, ratingScreen, completeScreen]]);
  const screensAtShot: string[][] = [];
  const sink = fakeSink();
  sink.shot = async (name: string) => {
    screensAtShot.push(
      page.currentScreen().map((element) => element.testid ?? ""),
    );
    sink.names.push(name);
    return { screen: name, file: "fake.png" } as unknown as ShotEntry;
  };

  const kinds = await captureReviewBody(
    page as unknown as Page,
    sink,
    pinned("yesno"),
  );

  assert.deepEqual(kinds, new Set(["yesno"]));
  assert.deepEqual(sink.names, ["review-body-yesno-1"]);
  // The kind marker (the row source) must be on screen at the moment
  // of the shot — the row documents the question side (uwuwu#1768).
  assert.ok(screensAtShot[0]?.includes("yesno-yes-btn"));
});

test("a control-less screen with a next button advances instead of breaking the walk", async () => {
  // A quiz result screen (modeled as the card the walk lands on after
  // a submit) carries no reveal control — only the next button. The
  // fallback advance keeps the walk in the lesson instead of shedding
  // the rest of the hand after every quiz.
  const resultScreen: FakeScreen = [el("lesson-card-next-btn")];
  const page = new FakePage([
    [resultScreen, revealScreen, ratingScreen, completeScreen],
  ]);
  const sink = fakeSink();

  const kinds = await captureReviewBody(
    page as unknown as Page,
    sink,
    pinned("normal"),
  );

  assert.deepEqual(kinds, new Set(["normal"]));
  assert.deepEqual(sink.names, ["review-body-normal-2"]);
});

test("an unknown kind is advanced past without a frame", async () => {
  // A card no detector names but whose advance control the walk knows:
  // the walk moves on, keeps no frame (there is no row to prove), and
  // does not mistake the next card for a miss.
  const page = new FakePage([
    [[el("lesson-card-next-btn")], revealScreen, ratingScreen, completeScreen],
  ]);
  const sink = fakeSink();

  const kinds = await captureReviewBody(
    page as unknown as Page,
    sink,
    pinned("normal"),
  );

  assert.deepEqual(kinds, new Set(["normal"]));
  assert.deepEqual(sink.names, ["review-body-normal-2"]);
});

test("an example card is named by the walk and framed on its question side", async () => {
  const exampleScreen: FakeScreen = [
    el("lesson-example-reveal"),
    el("lesson-example-understood"),
  ];
  const page = new FakePage([[exampleScreen, ratingScreen, completeScreen]]);
  const screensAtShot: string[][] = [];
  const sink = fakeSink();
  sink.shot = async (name: string) => {
    screensAtShot.push(
      page.currentScreen().map((element) => element.testid ?? ""),
    );
    sink.names.push(name);
    return { screen: name, file: "fake.png" } as unknown as ShotEntry;
  };

  const kinds = await captureReviewBody(
    page as unknown as Page,
    sink,
    pinned("example"),
  );

  assert.deepEqual(kinds, new Set(["example"]));
  assert.deepEqual(sink.names, ["review-body-example-1"]);
  assert.ok(screensAtShot[0]?.includes("lesson-example-reveal"));
});

test("a grammar quiz is named grammar-quiz, not quiz", async () => {
  const grammarQuizScreen: FakeScreen = [
    el("lesson-grammar-base-word"),
    { tag: "button", testid: "quiz-option-0" },
    el("quiz-submit-btn"),
  ];
  const page = new FakePage([
    [grammarQuizScreen, ratingScreen, completeScreen],
  ]);
  const screensAtShot: string[][] = [];
  const sink = fakeSink();
  sink.shot = async (name: string) => {
    screensAtShot.push(
      page.currentScreen().map((element) => element.testid ?? ""),
    );
    sink.names.push(name);
    return { screen: name, file: "fake.png" } as unknown as ShotEntry;
  };

  const kinds = await captureReviewBody(
    page as unknown as Page,
    sink,
    pinned("grammar-quiz"),
  );

  assert.deepEqual(kinds, new Set(["grammar-quiz"]));
  assert.deepEqual(sink.names, ["review-body-grammar-quiz-1"]);
  assert.ok(screensAtShot[0]?.includes("lesson-grammar-base-word"));
});

test("no advance control after a frame ends the walk quietly, keeping the frame", async () => {
  const page = new FakePage([
    [[revealScreen[0], el("lesson-unknown-aftermath")], completeScreen],
  ]);
  const sink = fakeSink();

  const kinds = await captureReviewBody(
    page as unknown as Page,
    sink,
    pinned("normal"),
  );

  assert.deepEqual(kinds, new Set(["normal"]));
  assert.deepEqual(sink.names, ["review-body-normal-1"]);
});

const yesnoOrder = { kind: "yesno", withinCards: 10 } as const;
const normalGoal = new Set(["normal"]);

test("the walk stops early once the order and the goals are captured", async () => {
  // yesno on card 1, normal on card 2 — the walk must not sample the
  // rest of the hand (a full-hand walk costs minutes per attempt).
  const page = new FakePage([
    [yesnoScreen, ratingScreen, revealScreen, ratingScreen, ...normalLesson(2)],
  ]);
  const sink = fakeSink();

  const kinds = await captureReviewBody(page as unknown as Page, sink, {
    scenarioId: "review-body-test",
    expect: yesnoOrder,
    goals: normalGoal,
  });

  assert.deepEqual(kinds, new Set(["yesno", "normal"]));
  assert.deepEqual(sink.names, ["review-body-yesno-1", "review-body-normal-2"]);
});

test("a pinned walk does not stop on its goal before the order is in", async () => {
  // normal lands first: without yesno the walk must go on.
  const page = new FakePage([
    [revealScreen, ratingScreen, yesnoScreen, ratingScreen, completeScreen],
  ]);
  const sink = fakeSink();

  await captureReviewBody(page as unknown as Page, sink, {
    scenarioId: "review-body-test",
    expect: yesnoOrder,
    goals: normalGoal,
  });

  assert.deepEqual(sink.names, ["review-body-normal-1", "review-body-yesno-2"]);
});

test("a pinned hand that never dealt the order fails as a drift, frames kept", async () => {
  const page = new FakePage([normalLesson(3)]);
  const sink = fakeSink();

  await assert.rejects(
    captureReviewBody(page as unknown as Page, sink, {
      scenarioId: "review-body-test",
      expect: yesnoOrder,
      goals: normalGoal,
    }),
    /pinned lesson drifted: expected yesno within 10 cards, saw \[normal, normal, normal\]/,
  );
  assert.deepEqual(sink.names, [
    "review-body-normal-1",
    "review-body-normal-2",
    "review-body-normal-3",
  ]);
});

test("the order met on an early exit but a goal without its frame is a drift", async () => {
  // yesno on card 1, then the lesson ends: the goal "normal" never got
  // its frame — a fixed hand must not pass on a shorter walk.
  const page = new FakePage([[yesnoScreen, ratingScreen, completeScreen]]);
  const sink = fakeSink();

  await assert.rejects(
    captureReviewBody(page as unknown as Page, sink, {
      scenarioId: "review-body-test",
      expect: yesnoOrder,
      goals: normalGoal,
    }),
    /pinned lesson drifted: scenario goals \[normal\] not captured within 10 cards/,
  );
  assert.deepEqual(sink.names, ["review-body-yesno-1"]);
});

test("the order met inside the window passes even when the walk ends sooner", async () => {
  const page = new FakePage([[yesnoScreen, ratingScreen, completeScreen]]);
  const sink = fakeSink();

  await captureReviewBody(page as unknown as Page, sink, {
    scenarioId: "review-body-test",
    expect: yesnoOrder,
    goals: new Set(),
  });

  assert.deepEqual(sink.names, ["review-body-yesno-1"]);
});

test("a PhraseListen card with quiz option buttons is detected as phrase-listen, not quiz", async () => {
  const page = new FakePage([
    [[{ tag: "button", testid: "quiz-option-0" }, el("phrase-audio-player")]],
  ]);

  assert.equal(await detectKind(page as unknown as Page), "phrase-listen");
});

test("a quiz card without the listen player is detected as quiz", async () => {
  const page = new FakePage([[[{ tag: "button", testid: "quiz-option-0" }]]]);

  assert.equal(await detectKind(page as unknown as Page), "quiz");
});

test("firstFrameOfKind frames only the first card of each goal kind", async () => {
  // uwuwu#2863: with the flag on, a repeated goal kind gets no second
  // frame and a non-goal kind (grammar-quiz, framed by default) gets
  // none at all — the emitted set is exactly the goal kinds.
  const grammarScreen: FakeScreen = [
    el("lesson-grammar-base-word"),
    el("lesson-card-next-btn"),
  ];
  const quizScreen: FakeScreen = [
    { tag: "button", testid: "quiz-option-0" },
    el("quiz-submit-btn"),
  ];
  const page = new FakePage([
    [
      revealScreen,
      ratingScreen,
      revealScreen,
      ratingScreen,
      grammarScreen,
      quizScreen,
      ratingScreen,
      completeScreen,
    ],
  ]);
  const sink = fakeSink();

  const kinds = await captureReviewBody(page as unknown as Page, sink, {
    scenarioId: "review-body-test",
    expect: { kind: "quiz", withinCards: 6 },
    goals: new Set(["normal", "quiz"]),
    firstFrameOfKind: true,
  });

  assert.deepEqual(kinds, new Set(["normal", "quiz"]));
  assert.deepEqual(sink.names, ["review-body-normal-1", "review-body-quiz-4"]);
});

test("the scenario captures the order and the goal of its pin in one walk", async () => {
  const pin = lessonReviewBodyScenario.lessonSeed;
  assert.ok(pin, "lesson-review-body carries a lesson pin");
  assert.ok(pin.expect, "lesson-review-body carries an expect order");
  const quizScreen: FakeScreen = [
    { tag: "button", testid: "quiz-option-0" },
    el("quiz-submit-btn"),
  ];
  const exampleScreen: FakeScreen = [el("lesson-example-reveal")];
  const screenOf = (kind: string): FakeScreen => {
    if (kind === "normal") return revealScreen;
    if (kind === "quiz") return quizScreen;
    if (kind === "example") return exampleScreen;
    if (kind === "yesno") return yesnoScreen;
    throw new Error(`unexpected pin kind in fake hand: ${kind}`);
  };
  // The scenario's goals plus its ordered kind, one card each — the
  // first-frame contract (uwuwu#2863) emits exactly these four names.
  const kinds = ["normal", "quiz", "example", pin.expect.kind];
  const page = new FakePage([
    [
      ...kinds.flatMap((kind) => [screenOf(kind), ratingScreen]),
      completeScreen,
    ],
  ]);
  const sink = fakeSink();

  await lessonReviewBodyScenario.run(scenarioContext(page), sink);

  assert.deepEqual(page.urls, [`/lesson?seed=${pin.seed}`]);
  assert.deepEqual(
    sink.names,
    kinds.map((kind, index) => `review-body-${kind}-${index + 1}`),
  );
});

test("a scenario without a pin in the catalog cannot run as pinned", () => {
  assert.throws(() => requiredPin("home"), /home requires a lesson pin/);
});

test("the instant detector keeps the priority of the waiting one", async () => {
  const listen: FakeScreen = [
    { tag: "button", testid: "quiz-option-0" },
    el("phrase-audio-player"),
  ];
  const quiz: FakeScreen = [{ tag: "button", testid: "quiz-option-0" }];
  const page = new FakePage([[listen, quiz]]);

  assert.equal(await detectKindNow(page as unknown as Page), "phrase-listen");
  page.advance();
  assert.equal(await detectKindNow(page as unknown as Page), "quiz");
});

test("a lost click falls through to the next control", async () => {
  const clicked: string[] = [];
  const page = {
    getByTestId: (id: string) => ({
      waitFor: async () => undefined,
      click: async () => {
        clicked.push(id);
        if (id === "first-control") throw new Error("detached element");
      },
    }),
  };

  assert.equal(
    await clickFirstVisible(page as unknown as Page, [
      "first-control",
      "second-control",
    ]),
    "second-control",
  );
  assert.deepEqual(clicked, ["first-control", "second-control"]);
});

const scenarioContext = (page: FakePage) => {
  page.chrome = [el("lesson-page")];
  return {
    page: page as unknown as Page,
    context: {} as unknown as BrowserContext,
    baseURL: "http://localhost:1420",
    locale: "ru-RU",
    viewport: "desktop",
  } as unknown as ShotContext;
};
