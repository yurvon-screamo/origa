import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdir, mkdtemp, readFile, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { test, type TestContext } from "node:test";

import { repoRoot } from "./config.ts";
import { checkDelivery } from "./coverage-delivery-checks.ts";
import { inventory } from "./inventory.generated.ts";
import type { CoverageRow } from "./coverage-types.ts";
import {
  readProof,
  sha256Hex,
  stampProof,
  type ShotProof,
} from "./manifest.ts";
import {
  documentationDir,
  frameImagePath,
  readFrames,
  type FrameEntry,
} from "./frames.ts";
import { scopedDigestProvider, sourceDigestForRow } from "./source-digest.ts";
import {
  frameInScope,
  markersForRow,
  scopedRowForFrame,
} from "./source-scope.ts";
import { minimalPng } from "./test-png.ts";

const FEEDBACK_ROW: CoverageRow = {
  id: "variation:feedback-form",
  kind: "variation",
  route: "/lesson",
  source: "captureFeedback",
  scenario: "feedback-form",
  screens: ["lesson-header-report-disabled", "feedback-modal-subject"],
  viewports: ["desktop", "mobile", "mobile-short"],
  status: "covered",
};

const SECOND_ROW: CoverageRow = {
  id: "variation:second-form",
  kind: "variation",
  route: "/second",
  source: "captureSecond",
  scenario: "second-form",
  screens: ["second-screen"],
  viewports: ["desktop", "mobile", "mobile-short"],
  status: "covered",
};

const PLAIN_ROW: CoverageRow = {
  ...SECOND_ROW,
  id: "variation:plain",
  scenario: "second-form",
  viewports: ["desktop", "mobile"],
};

async function put(root: string, rel: string, content: string): Promise<void> {
  await mkdir(join(root, dirname(rel)), { recursive: true });
  await writeFile(join(root, rel), content);
}

/** A minimal tree in the shape the carrier contract reads. */
async function fixtureTree(t: TestContext): Promise<string> {
  const root = await mkdtemp(join(tmpdir(), "source-digest-"));
  t.after(() => rm(root, { recursive: true, force: true }));
  const files: Record<string, string> = {
    "origa_ui/src/feedback/mod.rs": "pub fn captureFeedback() {}\n",
    "origa_ui/src/feedback/sink.rs": "pub fn sink() {}\n",
    "origa_ui/src/feedback/sink_test.rs": "test file\n",
    "origa_ui/src/ui_components/feedback_modal.rs":
      'let id = "feedback-modal";\n',
    "origa_ui/src/ui_components/modal.rs": "pub fn modal() {}\n",
    "origa_ui/src/pages/lesson/header.rs": 'let id = "lesson-report-btn";\n',
    "origa_ui/src/pages/lesson/header_tests.rs": "tests\n",
    "origa_ui/src/second/widget.rs":
      'pub fn captureSecond() { let id = "second-marker"; }\n',
    "origa_ui/src/unrelated.rs": "nothing relevant\n",
    "origa_ui/build.rs": "fn main() {}\n",
    "origa_ui/index.html": "<html></html>\n",
    "origa/src/lib.rs": "pub fn core() {}\n",
    "origa/tests/core_test.rs": "test\n",
    "end2end/shots/inventory.generated.ts": [
      "export const descriptors = {",
      '  "feedback-form": { id: "feedback-form", preset: "due-corpus" },',
      '  "second-form": { id: "second-form", preset: "fresh" },',
      "};",
      'import type { X } from "./presets/registry.ts";',
      "export type { X };",
      "",
    ].join("\n"),
    "end2end/shots/scenarios/feedback-form.ts": [
      'import { wait } from "./simple-page.ts";',
      "export async function run(sink) {",
      '  await sink.shot("lesson-header-report-disabled", {',
      '    marker: "lesson-report-btn",',
      "  });",
      '  await sink.shot("feedback-modal-subject", { marker: "feedback-modal" });',
      "}",
      "",
    ].join("\n"),
    "end2end/shots/scenarios/second-form.ts": [
      "export async function run(sink) {",
      '  await sink.shot("second-screen", { marker: "second-marker" });',
      "}",
      "",
    ].join("\n"),
    "end2end/shots/scenarios/simple-page.ts": "export const wait = 1;\n",
    "end2end/shots/scenarios/index.ts": 'import "./feedback-form.ts";\n',
    "end2end/shots/presets/due-corpus.ts":
      'import { h } from "./due-helper.ts";\nexport const h;\n',
    "end2end/shots/presets/due-helper.ts": "export const h = 1;\n",
    "end2end/shots/presets/fresh.ts": "export const fresh = 1;\n",
    "end2end/shots/presets/registry.ts":
      'import { y } from "./only-via-barrel.ts";\nexport const y;\n',
    "end2end/shots/presets/only-via-barrel.ts": "export const y = 1;\n",
    "end2end/shots/session.ts":
      'import { s } from "./session-helper.ts";\nimport "./session-helper.test.ts";\nexport const s;\n',
    "end2end/shots/session-helper.ts": "export const s = 1;\n",
    "end2end/shots/session-helper.test.ts": "test\n",
    "end2end/shots/custom-shared.ts": "export const shared = 1;\n",
    "end2end/scripts/shots.ts": 'import "../shots/session.ts";\n',
    "scripts/_store_screenshots_import_closure.py":
      'SHARED_INPUTS = (\n    "end2end/shots/session.ts",\n    "end2end/shots/custom-shared.ts",\n)\n',
  };
  for (const [rel, content] of Object.entries(files)) {
    await put(root, rel, content);
  }
  return root;
}

async function digestAfter(
  root: string,
  rel: string,
  content: string,
  row: CoverageRow = FEEDBACK_ROW,
): Promise<string> {
  const before = await sourceDigestForRow(root, row);
  await put(root, rel, content);
  return before === (await sourceDigestForRow(root, row)) ? before : "changed";
}

test("frame scope is per frame: tag outside the pair and carried by the row", () => {
  assert.equal(frameInScope(FEEDBACK_ROW, "mobile-short"), true);
  assert.equal(frameInScope(FEEDBACK_ROW, "desktop"), false);
  assert.equal(frameInScope(FEEDBACK_ROW, "mobile"), false);
  assert.equal(frameInScope(PLAIN_ROW, "mobile-short"), false);
  assert.equal(
    scopedRowForFrame(
      [PLAIN_ROW, SECOND_ROW],
      "second-form",
      "second-screen",
      "mobile-short",
    )?.id,
    SECOND_ROW.id,
  );
  assert.equal(
    scopedRowForFrame([SECOND_ROW], "second-form", "second-screen", "desktop"),
    null,
  );
});

test("markers attribute by matchesScreen, prefix patterns and the bare wildcard", () => {
  const text = [
    'sink.shot("lesson-header-report-disabled", { marker: "lesson-report-btn" });',
    'sink.shot("feedback-modal-subject", { marker: "feedback-modal" });',
    'sink.shot("feedback-modal-reasons", { marker: "feedback-reasons" });',
  ].join("\n");
  const prefix: CoverageRow = {
    ...FEEDBACK_ROW,
    screens: ["feedback-modal-*"],
  };
  assert.deepEqual(markersForRow(prefix, text), [
    "feedback-modal",
    "feedback-reasons",
  ]);
  const wildcard: CoverageRow = { ...FEEDBACK_ROW, screens: ["*"] };
  assert.deepEqual(markersForRow(wildcard, text), [
    "feedback-modal",
    "feedback-reasons",
    "lesson-report-btn",
  ]);
});

test("every carrier channel reddens the digest, non-carriers do not", async (t) => {
  const cases: Array<[string, string, boolean]> = [
    ["origa_ui/src/feedback/mod.rs", "changed source token\n", true],
    [
      "origa_ui/src/pages/lesson/header.rs",
      "lesson-report-btn changed\n",
      true,
    ],
    [
      "origa_ui/src/ui_components/feedback_modal.rs",
      "feedback-modal changed\n",
      true,
    ],
    ["origa_ui/src/feedback/sink.rs", "tree sibling changed\n", true],
    ["origa_ui/src/ui_components/modal.rs", "shared root changed\n", true],
    ["origa_ui/build.rs", "platform build changed\n", true],
    ["origa_ui/index.html", "platform html changed\n", true],
    ["origa/src/lib.rs", "core changed\n", true],
    [
      "end2end/shots/scenarios/simple-page.ts",
      "scenario import changed\n",
      true,
    ],
    ["end2end/shots/presets/due-helper.ts", "preset import changed\n", true],
    ["end2end/shots/session-helper.ts", "shared import changed\n", true],
    ["end2end/shots/custom-shared.ts", "store shared changed\n", true],
    ["origa_ui/src/feedback/sink_test.rs", "test in tree changed\n", false],
    ["origa_ui/src/pages/lesson/header_tests.rs", "tests changed\n", false],
    ["origa/tests/core_test.rs", "core test changed\n", false],
    ["origa/src/journeys/tests/mod.rs", "core tests module changed\n", false],
    ["origa/src/test_support.rs", "core test support changed\n", false],
    ["origa/src/use_cases/mod.rs", "core product module changed\n", true],
    ["origa_ui/src/unrelated.rs", "unrelated changed\n", false],
    [
      "end2end/shots/presets/only-via-barrel.ts",
      "barrel-only changed\n",
      false,
    ],
    ["end2end/shots/session-helper.test.ts", "unit test changed\n", false],
  ];
  for (const [rel, content, reddens] of cases) {
    const root = await fixtureTree(t);
    const result = await digestAfter(root, rel, content);
    assert.equal(
      result === "changed",
      reddens,
      `${rel} should ${reddens ? "redden" : "stay green"}`,
    );
  }
});

test("ignored build artifacts under a git tree never enter the digest", async (t) => {
  const root = await fixtureTree(t);
  const git = (...args: string[]) =>
    execFileSync("git", ["-C", root, ...args], { encoding: "utf-8" });
  await put(root, ".gitignore", "origa_ui/public/fonts/\n");
  await put(root, "origa_ui/public/fonts/staged.woff2", "font v1\n");
  git("init", "-q");
  git("add", "-A");
  const before = await sourceDigestForRow(root, FEEDBACK_ROW);
  await put(root, "origa_ui/public/fonts/staged.woff2", "font v2\n");
  assert.equal(await sourceDigestForRow(root, FEEDBACK_ROW), before);
  await put(root, "origa_ui/build.rs", "changed platform input\n");
  assert.notEqual(await sourceDigestForRow(root, FEEDBACK_ROW), before);
});

test("a synthetic second row is scoped through the same provider, no gate edit", async (t) => {
  const root = await fixtureTree(t);
  const rows = [FEEDBACK_ROW, SECOND_ROW, PLAIN_ROW];
  const provide = scopedDigestProvider(
    root,
    rows,
    "second-form",
    "mobile-short",
  );
  assert.match((await provide("second-screen")) ?? "", /^[0-9a-f]{64}$/);
  const pair = scopedDigestProvider(root, rows, "second-form", "desktop");
  assert.equal(await pair("second-screen"), null);
});

test("a proof with a malformed source digest is rejected loudly", () => {
  const png = stampProof(minimalPng(), {
    schema: 1,
    commit: "abc",
    screen: "home",
    sourceDigest: "not-hex",
  });
  assert.throws(() => readProof(png), /invalid proof payload/);
});

interface GateFixture {
  readonly framesDir: string;
  readonly entries: FrameEntry[];
}

async function gateFixture(
  t: TestContext,
  root: string,
  proof: ShotProof | null,
  screen = "feedback-modal-subject",
): Promise<GateFixture> {
  const framesDir = await mkdtemp(join(tmpdir(), "source-gate-"));
  t.after(() => rm(framesDir, { recursive: true, force: true }));
  const png =
    proof === null ? minimalPng(1, 1) : stampProof(minimalPng(1, 1), proof);
  const entry: FrameEntry = {
    schema: 1,
    scenario: "feedback-form",
    screen,
    route: "/lesson",
    viewport: "mobile-short",
    locale: "ru-RU",
    width: 1,
    height: 1,
    fullPage: true,
    bytes: png.length,
    sha256: sha256Hex(png),
    capturedAt: "2026-12-14T00:00:00Z",
    commit: "base-commit",
    baseURL: "http://localhost:1420",
    cdnBaseUrl: "http://localhost:8080",
    url: null,
    uploadedSha256: null,
    uploadedAt: null,
  };
  const file = frameImagePath(entry, framesDir);
  await mkdir(join(file, ".."), { recursive: true });
  await writeFile(file, png);
  void root;
  return { framesDir, entries: [entry] };
}

test("the gate is green with a matching digest and red stale or missing", async (t) => {
  const root = await fixtureTree(t);
  const digest = await sourceDigestForRow(root, FEEDBACK_ROW);
  const options = { repoRoot: root, rows: [FEEDBACK_ROW] };

  const good = await gateFixture(t, root, {
    schema: 1,
    commit: "base-commit",
    screen: "feedback-modal-subject",
    sourceDigest: digest,
  });
  const goodReport = await checkDelivery(good.entries, good.framesDir, options);
  assert.deepEqual(goodReport.problems, []);

  const missing = await gateFixture(t, root, {
    schema: 1,
    commit: "base-commit",
    screen: "feedback-modal-subject",
  });
  const missingReport = await checkDelivery(
    missing.entries,
    missing.framesDir,
    options,
  );
  assert.ok(
    missingReport.problems.some((problem) =>
      /source digest missing for row variation:feedback-form \[mobile-short\] frame feedback-form--feedback-modal-subject--mobile-short--ru-RU\.png: recapture with npm run shots -- capture --scenario feedback-form --viewports mobile-short --label <label>/.test(
        problem,
      ),
    ),
    missingReport.problems.join("\n"),
  );

  const stale = await gateFixture(t, root, {
    schema: 1,
    commit: "base-commit",
    screen: "feedback-modal-subject",
    sourceDigest: "0".repeat(64),
  });
  const staleReport = await checkDelivery(
    stale.entries,
    stale.framesDir,
    options,
  );
  assert.ok(
    staleReport.problems.some((problem) =>
      /source digest stale for row variation:feedback-form \[mobile-short\]/.test(
        problem,
      ),
    ),
  );

  const legacy = await gateFixture(t, root, null);
  const legacyReport = await checkDelivery(
    legacy.entries,
    legacy.framesDir,
    options,
  );
  assert.ok(
    legacyReport.problems.some((problem) =>
      /source digest missing/.test(problem),
    ),
  );
});

test("a prefix-pattern row checks every claimed frame, not only the first", async (t) => {
  const root = await fixtureTree(t);
  const prefixRow: CoverageRow = {
    ...FEEDBACK_ROW,
    screens: ["feedback-modal-*"],
  };
  const digest = await sourceDigestForRow(root, prefixRow);
  const good = await gateFixture(
    t,
    root,
    {
      schema: 1,
      commit: "base-commit",
      screen: "feedback-modal-subject",
      sourceDigest: digest,
    },
    "feedback-modal-subject",
  );
  const stale = await gateFixture(
    t,
    root,
    {
      schema: 1,
      commit: "base-commit",
      screen: "feedback-modal-reasons",
      sourceDigest: "0".repeat(64),
    },
    "feedback-modal-reasons",
  );
  // Both frames share one frames directory in the real registry; the
  // fixture writes each into its own, so merge the stale one in by hand.
  await writeFile(
    frameImagePath(stale.entries[0]!, good.framesDir),
    await readFile(frameImagePath(stale.entries[0]!, stale.framesDir)),
  );
  const report = await checkDelivery(
    [good.entries[0], stale.entries[0]],
    good.framesDir,
    { repoRoot: root, rows: [prefixRow] },
  );
  const scoped = report.problems.filter((problem) =>
    problem.startsWith("source digest"),
  );
  assert.equal(scoped.length, 1, scoped.join("\n"));
  assert.match(scoped[0]!, /feedback-modal-reasons--mobile-short/);
});

test("a carrier edit after capture reddens the live gate naming the row", async (t) => {
  const root = await fixtureTree(t);
  const digest = await sourceDigestForRow(root, FEEDBACK_ROW);
  const frames = await gateFixture(t, root, {
    schema: 1,
    commit: "base-commit",
    screen: "feedback-modal-subject",
    sourceDigest: digest,
  });
  await put(root, "origa_ui/src/ui_components/feedback_modal.rs", "changed\n");
  const report = await checkDelivery(frames.entries, frames.framesDir, {
    repoRoot: root,
    rows: [FEEDBACK_ROW],
  });
  assert.ok(
    report.problems.some((problem) =>
      /source digest stale for row variation:feedback-form/.test(problem),
    ),
    report.problems.join("\n"),
  );
});

test(
  "the committed scoped frames carry a current digest",
  { timeout: 120_000 },
  async (t) => {
    const frames = await readFrames(documentationDir(repoRoot));
    const report = await checkDelivery(frames, documentationDir(repoRoot), {
      repoRoot,
    });
    const scoped = report.problems.filter((problem) =>
      problem.startsWith("source digest"),
    );
    t.diagnostic(`scoped problems: ${scoped.length}`);
    assert.deepEqual(scoped, []);
    assert.ok(inventory.some((row) => frameInScope(row, "mobile-short")));
  },
);
