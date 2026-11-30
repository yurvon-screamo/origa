import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { mock, test } from "node:test";
import { crc32 } from "node:zlib";

import { runCoverage } from "../scripts/shots-commands.ts";
import { stampProof } from "./manifest.ts";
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
  viewport: "desktop" | "mobile",
  screen: string,
): ShotEntry {
  const entry: ShotEntry = {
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

test("withdrawn rows stay gaps even when their old frames are in the proof", async () => {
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
    const issues = await compareManifest([promoted], [], {
      expectedCommit: "test-commit",
      isAncestor: () => true,
      readPng: async () => Buffer.alloc(0),
      proofRoot: "/tmp",
    });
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
