import assert from "node:assert/strict";
import { mock, test } from "node:test";

import { runCoverage } from "../scripts/shots-commands.ts";
import {
  compareManifest,
  formatCoverageReport,
  provedRows,
} from "./coverage.ts";
import { inventory } from "./coverage-inventory.ts";
import type { CoverageRow, ExclusionCode } from "./coverage-types.ts";
import type { ShotEntry } from "./manifest.ts";

/**
 * Review rounds 1–3 of uwuwu#1736 found that these four rows were marked
 * `covered` by frames that did not show the claimed screen. The owner
 * decided to return them to `gap` (uwuwu#1768 holds the follow-up). Their
 * frames are still on disk, so a stale frame must never become coverage
 * again without an explicit inventory change.
 */
const WITHDRAWN = [
  "page:words",
  "page:examples",
  "variation:counters-add-drawer",
  "variation:feedback-form",
] as const;

function frameFor(
  row: CoverageRow,
  viewport: "desktop" | "mobile",
  screen: string,
): ShotEntry {
  return {
    scenario: row.scenario ?? row.id,
    title: row.source,
    screen,
    route: row.route ?? "/home",
    viewport,
    locale: "ru-RU",
    width: viewport === "desktop" ? 1280 : 390,
    height: viewport === "desktop" ? 800 : 844,
    fullPage: false,
    bytes: 100,
    sha256: "0".repeat(64),
    file: `/tmp/${row.id}--${screen}--${viewport}--ru-RU.png`,
    capturedAt: "2026-11-29T00:00:00Z",
    commit: "abc1234",
    baseURL: "http://localhost:1443",
    cdnBaseUrl: "http://localhost:8093",
  };
}

function excludedRow(
  id: string,
  code: ExclusionCode,
  reason: string,
): CoverageRow {
  return {
    id,
    kind: "variation",
    route: null,
    source: "test-marker",
    scenario: null,
    screens: ["screen"],
    viewports: ["desktop", "mobile"],
    status: "excluded",
    exclusion: { code, reason },
  };
}

test("withdrawn rows stay gaps even when their old frames are in the proof", () => {
  for (const id of WITHDRAWN) {
    const row = inventory.find((item) => item.id === id);
    assert.ok(row, `${id} disappeared from the inventory`);
    assert.equal(row.status, "gap", `${id} must stay an honest gap`);
    assert.deepEqual(
      provedRows([row], []),
      [],
      `${id} must never be reported as proved`,
    );
    // The same row promoted without a frame is not proved either: the
    // gate must reject the false coverage we withdrew in review.
    const promoted = { ...row, status: "covered" as const };
    const issues = compareManifest([promoted], []);
    assert.ok(issues.length > 0, `${id} has no frame yet`);
    assert.deepEqual(provedRows([promoted], issues), []);
  }
});

test("no-scenario exclusions are listed, not sent as owner questions", () => {
  const rows = [
    excludedRow("test:no-scenario", "no-scenario", "сценария нет"),
    excludedRow("test:owner", "owner-question", "нужен дискриминатор"),
  ];
  const report = formatCoverageReport(rows, []);
  const questions = report.split("Вопросы владельцу:")[1] ?? "";
  assert.ok(
    report.includes("excluded test:no-scenario — no-scenario: сценария нет"),
    "the no-scenario reason must stay in the excluded list",
  );
  assert.ok(
    questions.includes("test:owner:"),
    "positive control: owner-question must reach the questions block",
  );
  assert.ok(
    !questions.includes("test:no-scenario:"),
    "no-scenario must not be printed as an unanswered owner question",
  );
});

test("the coverage command proves a complete proof and fails a missing frame", async (t) => {
  // runCoverage prints the full inventory; keep the test output readable.
  const log = mock.method(console, "log", () => undefined);
  t.after(() => log.mock.restore());

  const entries = inventory
    .filter((row) => row.status === "covered" && row.scenario)
    .flatMap((row) =>
      row.viewports.flatMap((viewport) =>
        row.screens.map((screen) => frameFor(row, viewport, screen)),
      ),
    );
  assert.equal(
    await runCoverage({ run: "synthetic" }, async () => entries),
    0,
    "a proof with every covered frame must pass",
  );

  const missing = entries.filter(
    (entry) =>
      !(
        entry.scenario === "home" &&
        entry.screen === "home" &&
        entry.viewport === "desktop"
      ),
  );
  assert.equal(
    await runCoverage({ run: "synthetic" }, async () => missing),
    1,
    "a proof missing one covered frame must fail",
  );
});
