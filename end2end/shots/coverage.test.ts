import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { join } from "node:path";
import { test } from "node:test";

import { localProofContext } from "../scripts/shots-commands.ts";
import { repoRoot } from "./config.ts";
import { buildStaticInput } from "./coverage-input.ts";
import { inventory } from "./inventory.generated.ts";
import {
  checkStatic,
  compareManifest,
  formatCoverageReport,
  matchesScreen,
  provedRows,
  type CoverageRow,
  type ProofContext,
  type StaticCheckInput,
} from "./coverage.ts";
import {
  readProof,
  sha256Hex,
  stampProof,
  type ShotEntry,
  type ShotProof,
} from "./manifest.ts";
import { documentationDir, frameImagePath, readFrames } from "./frames.ts";
import { minimalPng } from "./test-png.ts";
import { VIEWPORTS, type ViewportTag } from "./viewports.ts";

async function staticInput(): Promise<StaticCheckInput> {
  return await buildStaticInput();
}

function row(overrides: Partial<CoverageRow> = {}): CoverageRow {
  return {
    id: "test:row",
    kind: "variation",
    route: "/home",
    source: "test-marker",
    scenario: "home",
    screens: ["home"],
    viewports: ["desktop", "mobile"],
    status: "covered",
    ...overrides,
  };
}

function stampFor(entry: ShotEntry, override?: Partial<ShotProof>): Buffer {
  return stampProof(minimalPng(), {
    schema: 1,
    commit: override?.commit ?? entry.commit,
    screen: override?.screen ?? entry.screen,
  });
}

function frame(
  scenario: string,
  screen: string,
  viewport: ViewportTag,
  commit = "abc123",
): ShotEntry {
  const file = `/tmp/frame-${scenario}-${screen}-${viewport}-${commit}.png`;
  const png = stampProof(minimalPng(), { schema: 1, commit, screen });
  return {
    scenario,
    title: scenario,
    screen,
    route: "/home",
    viewport,
    locale: "ru-RU",
    width: VIEWPORTS[viewport].width,
    height: VIEWPORTS[viewport].height,
    fullPage: false,
    bytes: png.byteLength,
    sha256: sha256Hex(png),
    file,
    capturedAt: "2026-11-26T00:00:00Z",
    commit,
    baseURL: "http://localhost:1420",
    cdnBaseUrl: "http://localhost:8081",
  };
}

function ctxFor(
  entries: readonly ShotEntry[],
  options: {
    expected?: string;
    ancestor?: boolean;
    stamp?: Partial<ShotProof>;
    raw?: Map<string, Buffer>;
  } = {},
): ProofContext {
  return {
    expectedCommit: options.expected ?? "abc123",
    isAncestor: () => options.ancestor ?? true,
    proofRoot: "/tmp",
    readPng: async (file: string) => {
      const raw = options.raw?.get(file);
      if (raw) return raw;
      const entry = entries.find((item) => item.file === file);
      if (!entry) throw new Error(`no frame: ${file}`);
      return stampFor(entry, options.stamp);
    },
  };
}

test("the router table has every application route", async () => {
  const input = await staticInput();
  assert.equal(input.routePatterns.length, 17);
  assert.ok(input.routePatterns.includes("/login"));
  assert.ok(input.routePatterns.includes("/grammar/:id"));
});

test("the committed inventory satisfies the structural invariants", async () => {
  assert.deepEqual(checkStatic(await staticInput()), []);
});

test("the review-body audio-recall row is proved by the audio-recall scenario frames", async () => {
  const rows = inventory.filter(
    (item) =>
      item.id === "variation:lesson-audio-recall" ||
      item.id === "variation:lesson-review-body-audio-recall",
  );
  assert.equal(rows.length, 2);
  const family = rows.find(
    (item) => item.id === "variation:lesson-review-body-audio-recall",
  );
  assert.equal(family?.status, "covered");
  assert.equal(family?.scenario, "lesson-audio-recall");
  assert.deepEqual(family?.screens, [
    "audio-recall-question",
    "audio-recall-answer",
  ]);

  const frames = ["audio-recall-question", "audio-recall-answer"].flatMap(
    (screen) => [
      frame("lesson-audio-recall", screen, "desktop"),
      frame("lesson-audio-recall", screen, "mobile"),
    ],
  );
  const issues = await compareManifest(rows, frames, ctxFor(frames));
  assert.deepEqual(issues, []);
  assert.deepEqual(provedRows(rows, issues).sort(), [
    "variation:lesson-audio-recall",
    "variation:lesson-review-body-audio-recall",
  ]);
});

test("the old review-body binding stays red against audio-recall frames", async () => {
  const old = row({
    id: "variation:lesson-review-body-audio-recall",
    source: "audio-recall-card-root",
    scenario: "lesson-review-body",
    screens: ["review-body-audio-recall-*"],
  });
  const frames = [
    frame("lesson-audio-recall", "audio-recall-question", "desktop"),
    frame("lesson-audio-recall", "audio-recall-question", "mobile"),
  ];
  const issues = await compareManifest([old], frames, ctxFor(frames));
  assert.ok(
    issues.some((issue) =>
      issue.problem.includes(
        'no desktop frame for screen "review-body-audio-recall-*"',
      ),
    ),
  );
  assert.deepEqual(provedRows([old], issues), []);
});

test("every catalog scenario is named by an inventory row", async () => {
  const referenced = new Set(
    inventory.map((item) => item.scenario).filter((id): id is string => !!id),
  );
  for (const id of (await staticInput()).scenarioIds) {
    assert.ok(referenced.has(id), `scenario ${id} has no inventory row`);
  }
});

test("a covered row without a mobile frame is red", async () => {
  const frames = [frame("home", "home", "desktop")];
  const issues = await compareManifest([row()], frames, ctxFor(frames));
  assert.deepEqual(issues, [
    { row: "test:row", problem: 'no mobile frame for screen "home"' },
  ]);
});

test("a frame in the other viewport does not satisfy the row", async () => {
  const frames = [
    frame("home", "home", "mobile"),
    frame("home", "home", "mobile"),
  ];
  const issues = await compareManifest([row()], frames, ctxFor(frames));
  assert.equal(issues.length, 1);
  assert.match(issues[0].problem, /desktop/);
});

test("dynamic screen names match a wildcard with a prefix", () => {
  assert.ok(matchesScreen("review-body-quiz-*", "review-body-quiz-3"));
  assert.ok(!matchesScreen("review-body-*", "writing-card"));
  assert.ok(!matchesScreen("*", "anything"));
});

test("a covered row without a scenario is red", async () => {
  const issues = await checkStatic(
    await staticWithRows([row({ scenario: null })]),
  );
  assert.ok(
    issues.some((issue) => issue.problem === "covered row has no scenario"),
  );
});

test("a wildcard without a prefix is red", async () => {
  const issues = await checkStatic(
    await staticWithRows([row({ screens: ["*"] })]),
  );
  assert.ok(
    issues.some((issue) => issue.problem === "screen wildcard needs a prefix"),
  );
});

test("a gap row cannot name a scenario outside the catalog", async () => {
  const issues = await checkStatic(
    await staticWithRows([row({ status: "gap", scenario: "not-in-catalog" })]),
  );
  assert.ok(
    issues.some((issue) => issue.problem.includes("not in the catalog")),
  );
});

test("mixed commits invalidate the whole proof", async () => {
  const frames = [
    frame("home", "home", "desktop", "aaa"),
    frame("home", "home", "mobile", "bbb"),
  ];
  const issues = await compareManifest(
    [row()],
    frames,
    ctxFor(frames, { expected: "bbb" }),
  );
  assert.deepEqual(provedRows([row()], issues), []);
});

test("mixed commits in one proof are red", async () => {
  const frames = [
    frame("home", "home", "desktop", "aaa"),
    frame("home", "home", "mobile", "bbb"),
  ];
  const issues = await compareManifest(
    [row()],
    frames,
    ctxFor(frames, { expected: "bbb" }),
  );
  assert.ok(issues.some((issue) => issue.problem.includes("mixed commits")));
});

async function staticWithRows(rows: CoverageRow[]): Promise<StaticCheckInput> {
  return { ...(await staticInput()), rows };
}

test("a duplicate inventory id is red", async () => {
  const issues = await checkStatic(await staticWithRows([row(), row()]));
  assert.ok(issues.some((issue) => issue.problem.includes("duplicate")));
});

test("a route without a row is red", async () => {
  const issues = await checkStatic(
    await staticWithRows([row({ route: "/home" })]),
  );
  assert.ok(issues.some((issue) => issue.row === "/login"));
  assert.ok(
    issues.some((issue) => issue.problem === "route has no inventory row"),
  );
});

test("an alias target without a row is red", async () => {
  const issues = await checkStatic(
    await staticWithRows([row({ route: "/home", aliasOf: "/missing" })]),
  );
  assert.ok(issues.some((issue) => issue.problem.includes("alias target")));
});

test("a scenario without a row is red", async () => {
  const input = await staticInput();
  const rows = input.rows.filter((item) => item.scenario !== "home");
  const issues = checkStatic({ ...input, rows });
  assert.ok(
    issues.some(
      (issue) => issue.problem === "catalog scenario has no inventory row",
    ),
  );
});

test("a covered row without a scenario file is red", async () => {
  const input = await staticInput();
  const issues = checkStatic({
    ...input,
    rows: [row({ scenario: "home" })],
    scenarioFiles: input.scenarioFiles.filter((name) => name !== "home.ts"),
  });
  assert.ok(
    issues.some((issue) => issue.problem.includes("missing scenario file")),
  );
});

test("a covered row without its own examined screen is red", async () => {
  const issues = await checkStatic(
    await staticWithRows([
      row({ scenario: "home", screens: ["not-examined"] }),
    ]),
  );
  assert.ok(
    issues.some((issue) => issue.problem.includes("no examined screen")),
  );
});

// uwuwu#2863: the exam gate is pattern intersection, not one-way matching.
// An exact inventory name must find its wildcard exam key (and back), an
// exact name against an exact key stays equality, and a bare `*` matches
// nothing.
async function examIssues(
  scenario: string,
  screens: string[],
  examKeys: string[],
): Promise<string[]> {
  const input = await staticInput();
  return checkStatic({
    ...input,
    rows: [row({ scenario, screens })],
    examKeys,
  }).map((issue) => issue.problem);
}

test("an exact inventory name finds its wildcard exam key", async () => {
  const problems = await examIssues(
    "lesson-review-body",
    ["review-body-quiz-18"],
    ["lesson-review-body:review-body-quiz-*"],
  );
  assert.ok(!problems.some((problem) => problem.includes("no examined")));
});

test("a wildcard inventory name finds its exact exam key", async () => {
  const problems = await examIssues(
    "lesson-review-body",
    ["review-body-quiz-*"],
    ["lesson-review-body:review-body-quiz-8"],
  );
  assert.ok(!problems.some((problem) => problem.includes("no examined")));
});

test("a wildcard inventory name does not claim a bare-prefix exam key", async () => {
  const problems = await examIssues(
    "lesson-review-body",
    ["review-body-quiz-*"],
    ["lesson-review-body:review-body-quiz"],
  );
  assert.ok(problems.some((problem) => problem.includes("no examined")));
});

test("disjoint prefixes claim no examined screen", async () => {
  const problems = await examIssues(
    "lesson-review-body",
    ["review-body-quiz-18"],
    ["lesson-review-body:review-body-normal-*"],
  );
  assert.ok(problems.some((problem) => problem.includes("no examined")));
});

test("an exact name sharing a prefix with an exact key is still not its exam", async () => {
  const problems = await examIssues("home", ["words"], ["home:words-full"]);
  assert.ok(problems.some((problem) => problem.includes("no examined")));
});

test("an exact name that is only a prefix of the key wildcard claims no exam", async () => {
  const problems = await examIssues(
    "lesson-review-body",
    ["review-body-quiz"],
    ["lesson-review-body:review-body-quiz-*"],
  );
  assert.ok(problems.some((problem) => problem.includes("no examined")));
});

test("a bare wildcard claims no examined screen", async () => {
  const problems = await examIssues("home", ["*"], ["home:*"]);
  assert.ok(problems.some((problem) => problem.includes("no examined")));
});

test("an exclusion without a reason is red", async () => {
  const issues = await checkStatic(
    await staticWithRows([row({ status: "excluded" })]),
  );
  assert.ok(issues.some((issue) => issue.problem.includes("exclusion needs")));
});

test("tauri-only and feature-off exclusions need a source", async () => {
  for (const code of ["tauri-only", "feature-off"] as const) {
    const issues = await checkStatic(
      await staticWithRows([
        row({
          status: "excluded",
          exclusion: { code, reason: "test" },
        }),
      ]),
    );
    assert.ok(
      issues.some((issue) => issue.problem.includes("needs a flag or file")),
      `${code} without source passed`,
    );
  }
});

test("a row with zero viewports is red", async () => {
  const issues = await checkStatic(
    await staticWithRows([row({ viewports: [] })]),
  );
  assert.ok(
    issues.some((issue) => issue.problem === "row requires no viewport"),
  );
});

test("a single viewport without a reason is red", async () => {
  const issues = await checkStatic(
    await staticWithRows([row({ viewports: ["mobile"] })]),
  );
  assert.ok(issues.some((issue) => issue.problem.includes("viewportsReason")));
});

test("the mobile-short tag does not substitute the ADR-073 pair", async () => {
  for (const viewports of [
    ["mobile-short"],
    ["desktop", "mobile-short"],
  ] as const) {
    const bare = await checkStatic(
      await staticWithRows([row({ viewports: [...viewports] })]),
    );
    assert.ok(
      bare.some((issue) => issue.problem.includes("viewportsReason")),
      `${viewports.join(",")} without a reason passed`,
    );
    const reasoned = await checkStatic(
      await staticWithRows([
        row({ viewports: [...viewports], viewportsReason: "short height" }),
      ]),
    );
    assert.ok(
      !reasoned.some((issue) => issue.problem.includes("viewportsReason")),
      `${viewports.join(",")} with a reason is red`,
    );
  }
  const trio = await checkStatic(
    await staticWithRows([
      row({ viewports: ["desktop", "mobile", "mobile-short"] }),
    ]),
  );
  assert.ok(
    !trio.some((issue) => issue.problem.includes("viewportsReason")),
    "the full trio without a reason is red",
  );
});

test("the report names every gap and every issue", () => {
  const gaps = inventory.filter((item) => item.status === "gap");
  const report = formatCoverageReport(inventory, [
    { row: "test:row", problem: "red proof" },
  ]);
  for (const item of gaps) {
    assert.ok(report.includes(item.id), `gap ${item.id} missing from report`);
  }
  assert.match(report, /Проблемы \(1\)/);
  assert.match(report, /red proof/);
});

test("owner-question exclusions get their own report block", () => {
  const item = row({
    id: "test:owner",
    status: "excluded",
    exclusion: { code: "owner-question", reason: "нужен дискриминатор" },
  });
  const report = formatCoverageReport([item], []);
  assert.match(report, /Вопросы владельцу:/);
  assert.match(report, /нужен дискриминатор/);
});

test("a frame with no proof chunk is red even with a matching sha256", async () => {
  const entry = frame("home", "home", "desktop");
  const raw = minimalPng();
  const unstamped = { ...entry, sha256: sha256Hex(raw) };
  const issues = await compareManifest(
    [row({ viewports: ["desktop"] })],
    [unstamped],
    ctxFor([unstamped], { raw: new Map([[unstamped.file, raw]]) }),
  );
  assert.ok(issues.some((issue) => /without proof/.test(issue.problem)));
});

test("a substituted frame with a valid stamp is red", async () => {
  const entry = frame("home", "home", "desktop");
  // The stamp is untouched: one extra byte after IEND changes only the file bytes.
  const substituted = Buffer.concat([stampFor(entry), Buffer.from([0])]);
  const issues = await compareManifest(
    [row({ viewports: ["desktop"] })],
    [entry],
    ctxFor([entry], { raw: new Map([[entry.file, substituted]]) }),
  );
  assert.ok(issues.some((issue) => /sha256 mismatch/.test(issue.problem)));
  assert.deepEqual(provedRows([row()], issues), []);
});

test("a stamp from a non-ancestor commit is red", async () => {
  const frames = [frame("home", "home", "desktop", "old")];
  const issues = await compareManifest(
    [row({ viewports: ["desktop"] })],
    frames,
    ctxFor(frames, { expected: "head", ancestor: false }),
  );
  assert.ok(issues.some((issue) => /not an ancestor/.test(issue.problem)));
  assert.deepEqual(provedRows([row()], issues), []);
});

test("an ancestor commit other than HEAD proves the row", async () => {
  const frames = [frame("home", "home", "desktop", "older-commit")];
  const issues = await compareManifest(
    [row({ viewports: ["desktop"] })],
    frames,
    ctxFor(frames, { expected: "head-commit" }),
  );
  assert.deepEqual(issues, []);
});

test("a stamp naming another screen is red", async () => {
  const entry = frame("home", "home", "desktop");
  const png = stampFor(entry, { screen: "other-screen" });
  const mismatched = { ...entry, sha256: sha256Hex(png) };
  const issues = await compareManifest(
    [row({ viewports: ["desktop"] })],
    [mismatched],
    ctxFor([mismatched], { raw: new Map([[mismatched.file, png]]) }),
  );
  assert.ok(
    issues.some((issue) => /screen stamp mismatch/.test(issue.problem)),
  );
});

test("a negative proof is a row issue, not a silent gap", async () => {
  const failed = { ...frame("home", "home", "desktop"), file: "", sha256: "" };
  const issues = await compareManifest(
    [row({ viewports: ["desktop"] })],
    [failed],
    ctxFor([]),
  );
  assert.ok(issues.some((issue) => /negative proof/.test(issue.problem)));
});

test("a frame path outside --run is red", async () => {
  const entry = { ...frame("home", "home", "desktop"), file: "/etc/passwd" };
  const issues = await compareManifest([row()], [entry], ctxFor([entry]));
  assert.ok(issues.some((issue) => /outside --run/.test(issue.problem)));
});

test("editing only the manifest commit field does not change the verdict", async () => {
  const entry = { ...frame("home", "home", "desktop"), commit: "forged" };
  const issues = await compareManifest(
    [row({ viewports: ["desktop"] })],
    [entry],
    ctxFor([entry], { stamp: { commit: "abc123" } }),
  );
  assert.deepEqual(issues, []);
});

test("a no-scenario exclusion needs no flag or file source", async () => {
  const issues = await checkStatic(
    await staticWithRows([
      row({
        status: "excluded",
        exclusion: {
          code: "no-scenario",
          reason: "ни один сценарий не испускает экран",
        },
      }),
    ]),
  );
  assert.deepEqual(
    issues.filter((issue) => issue.row === "test:row"),
    [],
  );
});

test("a no-scenario exclusion is not printed as an open owner question", () => {
  const item = row({
    id: "test:no-scenario",
    status: "excluded",
    exclusion: {
      code: "no-scenario",
      reason: "variant without a scenario",
    },
  });
  const report = formatCoverageReport([item], []);
  assert.doesNotMatch(report, /Вопросы владельцу:/);
  assert.match(report, /excluded test:no-scenario — no-scenario:/);
});

const grammarIds = [
  "page:grammar-detail",
  "variation:grammar-practice",
  "variation:grammar-practice-answer-complete",
];

function grammarRows(): CoverageRow[] {
  return grammarIds.map((id) => {
    const item = inventory.find((entry) => entry.id === id);
    assert.ok(item, `${id} missing from the inventory`);
    return item;
  });
}

test("the grammar-detail rows are covered in both viewports", () => {
  const rows = grammarRows();
  for (const item of rows) {
    assert.equal(item.status, "covered", `${item.id} is not covered`);
    assert.equal(item.scenario, "grammar-detail");
    assert.deepEqual(item.viewports, ["desktop", "mobile"]);
    assert.equal(item.exclusion, undefined);
  }

  const answerRow = rows.find(
    (item) => item.id === "variation:grammar-practice-answer-complete",
  );
  assert.ok(answerRow);
  assert.ok(answerRow.screens.includes("grammar-practice-answer"));
  assert.ok(answerRow.screens.includes("grammar-practice-complete"));
});

test("the committed grammar-detail frames prove the three rows", async () => {
  const docDir = documentationDir(repoRoot);
  const frames = await readFrames(docDir);
  const entries: ShotEntry[] = frames
    .filter((entry) => entry.scenario === "grammar-detail")
    .map((entry) => ({
      ...entry,
      title: entry.scenario,
      viewport: entry.viewport as ViewportTag,
      file: frameImagePath(entry, docDir),
    }));
  // The unit suite has no reliable git ancestry (CI checks out a synthetic
  // merge); HEAD ancestry is the CLI's external fact. Here the stamp itself
  // is the expected commit — every frame must carry the same real proof.
  const first = readProof(await readFile(frameImagePath(entries[0], docDir)));
  assert.ok(first, "the committed frame carries a proof stamp");
  const base = localProofContext(join(docDir, "features/grammar/screenshots"));
  const ctx: ProofContext = {
    ...base,
    expectedCommit: first.commit,
    isAncestor: (commit) => commit === first.commit,
  };
  const issues = await compareManifest(grammarRows(), entries, ctx);
  assert.deepEqual(issues, []);
  assert.deepEqual(provedRows(grammarRows(), issues), grammarIds);
});

test("a grammar-detail proof without the answer frames leaves its row unproved", async () => {
  const rows = grammarRows();
  const screens = [...new Set(rows.flatMap((item) => item.screens))];
  const frames = screens
    .filter((screen) => screen !== "grammar-practice-answer")
    .flatMap((screen) =>
      (["desktop", "mobile"] as const).map((viewport) =>
        frame("grammar-detail", screen, viewport, "one-commit"),
      ),
    );

  const issues = await compareManifest(rows, frames, ctxFor(frames));
  assert.deepEqual(issues, [
    {
      row: "variation:grammar-practice-answer-complete",
      problem: 'no desktop frame for screen "grammar-practice-answer"',
    },
    {
      row: "variation:grammar-practice-answer-complete",
      problem: 'no mobile frame for screen "grammar-practice-answer"',
    },
  ]);
  assert.deepEqual(provedRows(rows, issues), [
    "page:grammar-detail",
    "variation:grammar-practice",
  ]);
});
