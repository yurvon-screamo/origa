import assert from "node:assert/strict";
import { join } from "node:path";
import { test } from "node:test";

import { buildStaticInput } from "./coverage-input.ts";
import { inventory } from "./coverage-inventory.ts";
import {
  checkStatic,
  compareManifest,
  formatCoverageReport,
  matchesScreen,
  provedRows,
  type CoverageRow,
  type StaticCheckInput,
} from "./coverage.ts";
import { repoRoot } from "./config.ts";
import type { ShotEntry } from "./manifest.ts";
import {
  readRegistry,
  registryFileName,
  type RegistryShot,
} from "./registry.ts";
import type { ViewportTag } from "./viewports.ts";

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

function frame(
  scenario: string,
  screen: string,
  viewport: "desktop" | "mobile",
  commit = "abc123",
): ShotEntry {
  return {
    scenario,
    title: scenario,
    screen,
    route: "/home",
    viewport,
    locale: "ru-RU",
    width: 1280,
    height: 800,
    fullPage: false,
    bytes: 100,
    sha256: "hash",
    file: "/tmp/frame.png",
    capturedAt: "2026-11-26T00:00:00Z",
    commit,
    baseURL: "http://localhost:1420",
    cdnBaseUrl: "http://localhost:8081",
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

test("every catalog scenario is named by an inventory row", async () => {
  const referenced = new Set(
    inventory.map((item) => item.scenario).filter((id): id is string => !!id),
  );
  for (const id of (await staticInput()).scenarioIds) {
    assert.ok(referenced.has(id), `scenario ${id} has no inventory row`);
  }
});

test("a covered row without a mobile frame is red", () => {
  const issues = compareManifest([row()], [frame("home", "home", "desktop")]);
  assert.deepEqual(issues, [
    { row: "test:row", problem: 'no mobile frame for screen "home"' },
  ]);
});

test("a frame in the other viewport does not satisfy the row", () => {
  const issues = compareManifest(
    [row()],
    [frame("home", "home", "mobile"), frame("home", "home", "mobile")],
  );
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

test("mixed commits invalidate the whole proof", () => {
  const issues = compareManifest(
    [row()],
    [
      frame("home", "home", "desktop", "aaa"),
      frame("home", "home", "mobile", "bbb"),
    ],
  );
  assert.deepEqual(provedRows([row()], issues), []);
});

test("mixed commits in one proof are red", () => {
  const issues = compareManifest(
    [row()],
    [
      frame("home", "home", "desktop", "aaa"),
      frame("home", "home", "mobile", "bbb"),
    ],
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

/** Registry records carry string viewports; the proof gate wants typed frames. */
function registryFrames(entries: readonly RegistryShot[]): ShotEntry[] {
  return entries.map((entry) => ({
    ...entry,
    title: entry.scenario,
    file: registryFileName(entry),
    viewport: entry.viewport as ViewportTag,
  }));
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

test("the committed grammar-detail registry proves the three rows in one commit", async () => {
  const rows = grammarRows();
  const registry = await readRegistry(
    join(repoRoot, "docs", "ui-screenshots", "shots"),
  );
  const entries = registryFrames(
    registry.filter((entry) => entry.scenario === "grammar-detail"),
  );

  const issues = compareManifest(rows, entries);

  assert.deepEqual(issues, []);
  assert.deepEqual(provedRows(rows, issues), grammarIds);
});

test("a grammar-detail proof without the answer frames leaves its row unproved", () => {
  const rows = grammarRows();
  const screens = [...new Set(rows.flatMap((item) => item.screens))];
  const entries = screens
    .filter((screen) => screen !== "grammar-practice-answer")
    .flatMap((screen) =>
      (["desktop", "mobile"] as const).map((viewport) =>
        frame("grammar-detail", screen, viewport, "one-commit"),
      ),
    );

  const issues = compareManifest(rows, entries);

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
