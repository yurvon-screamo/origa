import assert from "node:assert/strict";
import { test } from "node:test";

import type { ExamRecord, ExamVerdict } from "./examine.ts";
import { parseExamModel } from "./model.ts";
import {
  checkCanaryExpectations,
  type CanaryFixture,
} from "./static-canary.ts";
import {
  assertPngPin,
  selectFrames,
  staticState,
  type StaticFrame,
} from "./static-frames.ts";
import { renderStaticReport } from "./static-report.ts";
import { examStaticFrame } from "./static.ts";
import { classifyTiers, isHardFailure } from "./tiers.ts";

function frame(overrides: Partial<StaticFrame> = {}): StaticFrame {
  return {
    scenario: "home",
    screen: "home",
    viewport: "desktop",
    locale: "ru-RU",
    route: "/home",
    file: "/repo/end2end/documentation/features/home/screenshots/home--home--desktop--ru-RU.png",
    sha256: "abc",
    width: 1280,
    height: 800,
    fullPage: false,
    ...overrides,
  };
}

function noulVerdict(
  overrides: Partial<Extract<ExamVerdict, { kind: "noul" }>> = {},
): ExamVerdict {
  return {
    kind: "noul",
    questionId: "text-overlap",
    label: "Наложение текста или элементов",
    pTrue: 0.9,
    threshold: 0.65,
    flagged: true,
    ...overrides,
  };
}

function record(overrides: Partial<ExamRecord> = {}): ExamRecord {
  return {
    capturedAt: "2026-12-12T00:00:00.000Z",
    screen: {
      scenario: "home",
      screen: "home",
      viewport: "desktop",
      locale: "ru-RU",
      route: "/home",
      file: "/repo/end2end/documentation/features/home/screenshots/home--home--desktop--ru-RU.png",
      sha256: "abc",
      width: 1280,
      height: 800,
      fullPage: false,
    },
    examiner: {
      model: "d3:2b",
      checklist: "ck",
      numCtx: 16384,
      threshold: 0.75,
    },
    dom: { chars: 0, nodes: 0, truncatedNodes: 0 },
    usage: { inputTokens: 3000, outputTokens: 0 },
    latencyMs: 1000,
    verdicts: [noulVerdict()],
    contextOverflow: false,
    error: null,
    ...overrides,
  };
}

test("a noul finding below the hard edge is soft, at or above it is hard", () => {
  const below = classifyTiers(
    [record({ verdicts: [noulVerdict({ pTrue: 0.7, threshold: 0.65 })] })],
    { margin: 0.08 },
  );
  assert.equal(below.hard.length, 0);
  assert.equal(below.soft.length, 1);

  const above = classifyTiers(
    [record({ verdicts: [noulVerdict({ pTrue: 0.73, threshold: 0.65 })] })],
    { margin: 0.08 },
  );
  assert.equal(above.hard.length, 1);
  assert.equal(above.soft.length, 0);
  assert.ok(isHardFailure(above));
});

test("soft-only questions stay soft at any p (calibration, task #2097)", () => {
  const broken = classifyTiers([
    record({
      verdicts: [
        noulVerdict({
          questionId: "broken-state",
          label: "Пустой или сломанный экран",
          pTrue: 0.99,
          threshold: 0.75,
        }),
      ],
    }),
  ]);
  assert.equal(broken.hard.length, 0);
  assert.equal(broken.soft.length, 1);
});

test("choice mismatches are soft unless choiceHard is set", () => {
  const choice: ExamVerdict = {
    kind: "choice",
    questionId: "lesson-stage",
    label: "Стадия урока",
    expected: ["quiz-question"],
    actual: "not-lesson",
    pWinner: 0.8,
    pExpected: 0.1,
    flagged: true,
  };
  const soft = classifyTiers([record({ verdicts: [choice] })]);
  assert.equal(soft.hard.length, 0);
  assert.equal(soft.soft.length, 1);
  assert.equal(isHardFailure(soft), false);

  const hard = classifyTiers([record({ verdicts: [choice] })], {
    choiceHard: true,
  });
  assert.equal(hard.hard.length, 1);
});

test("unanswered questions and model errors are hard failures", () => {
  const unanswered = classifyTiers([
    record({ verdicts: [noulVerdict({ pTrue: null, flagged: false })] }),
  ]);
  assert.equal(unanswered.unanswered.length, 1);
  assert.ok(isHardFailure(unanswered));

  const errored = classifyTiers([record({ error: "boom", verdicts: [] })]);
  assert.ok(isHardFailure(errored));
});

test("selectFrames filters by file basename and shards by scenario", () => {
  const frames = [
    frame({
      scenario: "b-scenario",
      screen: "s1",
      file: "/x/b-scenario--s1--desktop--ru-RU.png",
    }),
    frame({
      scenario: "a-scenario",
      screen: "s1",
      file: "/x/a-scenario--s1--desktop--ru-RU.png",
    }),
    frame({
      scenario: "a-scenario",
      screen: "s2",
      file: "/x/a-scenario--s2--desktop--ru-RU.png",
    }),
    frame({
      scenario: "c-scenario",
      screen: "s1",
      file: "/x/c-scenario--s1--desktop--ru-RU.png",
    }),
  ];
  const byFile = selectFrames(frames, {
    files: [
      "end2end/documentation/features/misc/screenshots/b-scenario--s1--desktop--ru-RU.png",
    ],
  });
  assert.deepEqual(
    byFile.map((f) => f.scenario),
    ["b-scenario"],
  );

  const shard0 = selectFrames(frames, { shard: { index: 0, total: 2 } });
  const shard1 = selectFrames(frames, { shard: { index: 1, total: 2 } });
  // Balanced greedy assignment: a-scenario (2 frames) lands alone on
  // shard 0, b+c share shard 1 — sizes 2/2, not the round-robin 3/1.
  assert.deepEqual([...new Set(shard0.map((f) => f.scenario))], ["a-scenario"]);
  assert.deepEqual(
    [...new Set(shard1.map((f) => f.scenario))],
    ["b-scenario", "c-scenario"],
  );
  assert.equal(shard0.length + shard1.length, frames.length);

  // The shard filter applies on top of a file selection (matrix jobs).
  const picked0 = selectFrames(frames, {
    files: [
      "/x/b-scenario--s1--desktop--ru-RU.png",
      "/x/c-scenario--s1--desktop--ru-RU.png",
    ],
    shard: { index: 0, total: 2 },
  });
  assert.deepEqual(
    picked0.map((f) => f.scenario),
    ["b-scenario"],
  );
});

test("the sha pin refusal names the frame and both hashes", () => {
  assert.throws(
    () => assertPngPin(frame({ sha256: "expected" }), Buffer.from("png-bytes")),
    /sha256 mismatch for home\/home/,
  );
});

test("the static state carries registry facts and no DOM snapshot", () => {
  const state = staticState(frame());
  assert.ok(state.includes("Route: /home"));
  assert.ok(state.includes("Locale: ru-RU"));
  assert.ok(state.includes("Viewport: desktop"));
  assert.ok(!state.includes("Visible page elements"));
});

test("the summary lists every examined frame, not only findings", () => {
  const clean = record({
    verdicts: [noulVerdict({ pTrue: 0.1, flagged: false })],
  });
  const markdown = renderStaticReport({
    records: [record(), clean],
    skipped: [frame({ scenario: "outside", screen: "x" })],
    meta: {
      label: "probe",
      modelTag: "d3:2b",
    },
  });
  assert.ok(markdown.includes("Сводка по кадрам"));
  const summaryRows = markdown
    .split("\n")
    .filter((line) => line.startsWith("| home/home"));
  assert.equal(summaryRows.length, 2);
  assert.ok(markdown.includes("вызовов модели: 2"));
  assert.ok(markdown.includes("Вне тест-модели"));
  assert.ok(markdown.includes("outside/x"));
});

test("a frame outside the model is an explicit skip, inside it is examined", async () => {
  const examModel = parseExamModel({
    version: 1,
    defaults: { threshold: 0.75 },
    screens: { "home:home": { questions: ["text-overlap"] } },
  });
  const seen: string[] = [];
  const askD3Impl = async (options: {
    state: string;
    questions: ReadonlyMap<string, unknown>;
  }) => {
    seen.push(options.state);
    return {
      answers: new Map([
        ["text-overlap", { kind: "noul" as const, pTrue: 0.99 }],
      ]),
      usage: { inputTokens: 10, outputTokens: 0 },
    };
  };
  const skipped = await examStaticFrame(
    frame({ scenario: "nope", screen: "x" }),
    {
      examModel,
      modelTag: "d3:2b",
      ollamaUrl: "http://localhost:1",
      askD3Impl: askD3Impl as never,
    },
  );
  assert.equal(skipped, null);
  assert.equal(seen.length, 0);
});

function fixture(overrides: Partial<CanaryFixture> = {}): CanaryFixture {
  return {
    id: "overlap",
    file: "/fixtures/overlap--home--desktop--ru-RU.png",
    fileSha256: "deadbeef",
    sourceSha256: "cafe",
    scenario: "home",
    screen: "home",
    viewport: "desktop",
    locale: "ru-RU",
    route: "/home",
    expectQuestion: "text-overlap",
    width: 1280,
    height: 800,
    ...overrides,
  };
}

function fixtureRecord(
  file: string,
  verdicts: ExamRecord["verdicts"],
): ExamRecord {
  return record({
    screen: { ...record().screen, file },
    verdicts,
  });
}

test("report tier counters classify only the tier records, not canary fixtures", () => {
  const canary = fixtureRecord("/fixtures/overlap--home--desktop--ru-RU.png", [
    noulVerdict({ pTrue: 0.947 }),
  ]);
  const clean = record({
    verdicts: [noulVerdict({ pTrue: 0.1, flagged: false })],
  });
  const markdown = renderStaticReport({
    records: [canary, clean],
    skipped: [],
    meta: { label: "probe", modelTag: "d3:2b" },
    tierClassRecords: [clean],
  });
  assert.ok(markdown.includes("Жёстких находок: 0"));
  // The summary table still lists every examined frame.
  assert.ok(markdown.includes("home/home"));
});

test("canary expectations pass when each mutation flags its question", () => {
  const overlap = fixture();
  const broken = fixture({
    id: "broken",
    file: "/fixtures/broken--home--desktop--ru-RU.png",
    expectQuestion: "broken-state",
  });
  const clean = fixture({
    id: "clean",
    file: "/fixtures/clean--home--desktop--ru-RU.png",
    expectQuestion: null,
  });
  const records = [
    fixtureRecord(overlap.file, [noulVerdict({ pTrue: 0.947 })]),
    fixtureRecord(broken.file, [
      noulVerdict({
        questionId: "broken-state",
        label: "Пустой или сломанный экран",
        pTrue: 0.949,
        threshold: 0.75,
      }),
    ]),
    fixtureRecord(clean.file, [noulVerdict({ pTrue: 0.075, flagged: false })]),
  ];
  assert.deepEqual(
    checkCanaryExpectations([overlap, broken, clean], records),
    [],
  );
});

test("canary expectations fail on an unflagged mutation, a flagged clean control, and a missing record", () => {
  const overlap = fixture();
  const clean = fixture({
    id: "clean",
    file: "/fixtures/clean--home--desktop--ru-RU.png",
    expectQuestion: null,
  });
  const missing = fixture({
    id: "broken",
    file: "/fixtures/broken--home--desktop--ru-RU.png",
    expectQuestion: "broken-state",
  });
  const records = [
    fixtureRecord(overlap.file, [noulVerdict({ pTrue: 0.4, flagged: false })]),
    fixtureRecord(clean.file, [noulVerdict({ pTrue: 0.99 })]),
  ];
  const failures = checkCanaryExpectations([overlap, clean, missing], records);
  assert.deepEqual(
    failures.map((failure) => failure.fixtureId),
    ["overlap", "clean", "broken"],
  );
});
