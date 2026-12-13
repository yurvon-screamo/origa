import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { mock, test } from "node:test";
import { crc32 } from "node:zlib";

import { runCoverage } from "../scripts/shots-commands.ts";
import { stampProof } from "./manifest.ts";
import { formatCoverageReport } from "./coverage.ts";
import { inventory } from "./inventory.generated.ts";
import type {
  CoverageRow,
  CoverageStatus,
  ExclusionCode,
} from "./coverage-types.ts";
import type { ShotEntry } from "./manifest.ts";
import { VIEWPORTS, type ViewportTag } from "./viewports.ts";

/**
 * The four rows uwuwu#1736 withdrew to `gap` (frames did not show the
 * claimed screen) are covered again with marker-gated frames of their
 * own scenarios; the delivery gate (coverage-delivery.test.ts) keeps
 * demanding the matching bytes.
 *
 * The delivery gate only holds the direction covered → frames exist: a
 * row flipping back to `gap` or to an `excluded owner-question` excuse
 * leaves it green. The fifteen rows of uwuwu#1768 are pinned to their
 * negotiated outcome below — the original problem of that task (a
 * documented excuse instead of proof) must not return silently while
 * four PRs touch this inventory.
 */
const TASK_ROW_OUTCOMES: Readonly<Record<string, CoverageStatus>> = {
  "variation:words-grid": "covered",
  "variation:words-add-wizard": "covered",
  "variation:lesson-example": "covered",
  "variation:lesson-review-body-normal": "covered",
  "variation:lesson-review-body-yesno": "covered",
  "variation:lesson-review-body-audio-recall": "covered",
  "variation:lesson-review-body-counter-bindings": "covered",
  "variation:lesson-review-body-writing": "covered",
  "page:grammar-detail": "covered",
  "variation:grammar-practice": "covered",
  "variation:grammar-practice-answer-complete": "covered",
  "variation:feedback-form": "covered",
  "variation:counters-add-drawer": "covered",
  "page:words": "covered",
  "page:examples": "covered",
};

/** A minimal valid PNG carrying a proof chunk for one synthetic frame. */
function stubPng(entry: Pick<ShotEntry, "commit" | "screen">): Buffer {
  const chunk = (type: string, data: Buffer): Buffer => {
    const result = Buffer.alloc(12 + data.length);
    result.writeUInt32BE(data.length, 0);
    result.write(type, 4, "latin1");
    data.copy(result, 8);
    result.writeUInt32BE(
      crc32(result.subarray(4, 8 + data.length)),
      8 + data.length,
    );
    return result;
  };
  const png = Buffer.concat([
    Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]),
    chunk("IHDR", Buffer.alloc(13)),
    chunk("IEND", Buffer.alloc(0)),
  ]);
  return stampProof(png, {
    schema: 1,
    commit: entry.commit,
    screen: entry.screen,
  });
}

function frameFor(
  row: CoverageRow,
  viewport: ViewportTag,
  screen: string,
): ShotEntry {
  const entry: ShotEntry = {
    scenario: row.scenario ?? row.id,
    title: row.source,
    screen,
    route: row.route ?? "/home",
    viewport,
    locale: "ru-RU",
    width: VIEWPORTS[viewport].width,
    height: VIEWPORTS[viewport].height,
    fullPage: false,
    bytes: 100,
    sha256: "0".repeat(64),
    file: `/tmp/${row.id}--${screen}--${viewport}--ru-RU.png`,
    capturedAt: "2026-11-29T00:00:00Z",
    commit: "abc1234",
    baseURL: "http://localhost:1443",
    cdnBaseUrl: "http://localhost:8093",
  };
  entry.sha256 = createHash("sha256").update(stubPng(entry)).digest("hex");
  return entry;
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
  const proofContext = {
    expectedCommit: "abc1234",
    isAncestor: () => true,
    proofRoot: "/tmp",
    readPng: async (file: string) => {
      const entry = entries.find((item) => item.file === file);
      assert.ok(entry, `no synthetic PNG for ${file}`);
      return stubPng(entry);
    },
  };
  assert.equal(
    await runCoverage({ run: "synthetic" }, async () => entries, proofContext),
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
    await runCoverage({ run: "synthetic" }, async () => missing, proofContext),
    1,
    "a proof missing one covered frame must fail",
  );
});

test("the fifteen rows of uwuwu#1768 keep their negotiated outcome", () => {
  const byId = new Map(inventory.map((row) => [row.id, row]));
  const drifted: string[] = [];
  for (const [id, expected] of Object.entries(TASK_ROW_OUTCOMES)) {
    const row = byId.get(id);
    assert.ok(row, `the inventory lost the row ${id}`);
    if (row.status !== expected) {
      drifted.push(`${id}: ${row.status} instead of ${expected}`);
    }
    assert.notEqual(
      row.status,
      "excluded",
      `${id} fell back to an excuse (${row.exclusion?.code}: ${row.exclusion?.reason}) — the outcome is owner-approved proof or a live-holder gap, not an owner-question`,
    );
  }
  assert.deepEqual(
    drifted,
    [],
    "inventory outcomes drifted from the uwuwu#1768 verdict (yesno closed by the pinned hand of uwuwu#1854)",
  );
});
