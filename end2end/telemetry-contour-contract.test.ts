import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";

/**
 * Pins for the CI analytics contour of task #2106 (issue #774): the
 * onboarding funnel scenario executes on the analytics dist in the
 * `onboarding-telemetry` leg instead of probe-skipping on the muted
 * dist. Two inline ci.yml behaviours carry that guarantee and neither
 * had a test of its own:
 *
 * - the dev-id extraction step reads DEFAULT_UMAMI_DEV_WEBSITE_ID from
 *   origa_ui/build_config.rs (exactly one UUID, fail loud) so the
 *   analytics build pins the dev website mechanically;
 * - the anti-skip assert step runs the leg's named JSON report and
 *   requires the funnel spec passed with skipped=0 — Playwright's exit
 *   code does not fail on a skipped test, so a wrong-dist leg would
 *   otherwise stay green.
 *
 * Both scripts are extracted from ci.yml verbatim and executed, so the
 * pins guard the shipped step bodies, not copies of them.
 */
const ciYml = readFileSync(
  new URL("../.github/workflows/ci.yml", import.meta.url),
  "utf8",
);

const funnelTitle = "Шаги онбординга доставляются в Umami как события";

/** The `node --input-type=module -e "…"` body of the assert step. */
const assertStepScript = (): string => {
  const stepAt = ciYml.indexOf(
    "Assert telemetry scenario executed (not skipped)",
  );
  assert.ok(stepAt >= 0, "anti-skip assert step went missing from ci.yml");
  const marker = 'node --input-type=module -e "';
  const open = ciYml.indexOf(marker, stepAt);
  assert.ok(open >= 0, "assert step lost its inline node script");
  const bodyStart = open + marker.length;
  const close = ciYml.indexOf('"\n', bodyStart);
  assert.ok(close > bodyStart, "assert step script is unterminated");
  return ciYml.slice(bodyStart, close);
};

/** The dedented `run: |` body of the dev-id extraction step. */
const devIdStepScript = (): string => {
  const lines = ciYml.split("\n");
  const stepAt = lines.findIndex((line) =>
    line.includes("Read dev Umami website id from origa_ui/build_config.rs"),
  );
  assert.ok(stepAt >= 0, "dev-id extraction step went missing from ci.yml");
  const runAt = lines.findIndex(
    (line, i) => i > stepAt && line.trim() === "run: |",
  );
  assert.ok(runAt >= 0, "dev-id step lost its run block");
  const body: string[] = [];
  for (const line of lines.slice(runAt + 1)) {
    if (line.trim() === "") {
      body.push("");
      continue;
    }
    if (!line.startsWith(" ".repeat(18))) break;
    body.push(line.slice(18));
  }
  assert.ok(body.length > 0, "dev-id step run block is empty");
  return body.join("\n");
};

const runAssert = (
  report: Record<string, unknown> | null,
): { status: number | null; stderr: string } => {
  const dir = mkdtempSync(join(tmpdir(), "telemetry-assert-"));
  try {
    if (report !== null) {
      writeFileSync(join(dir, "telemetry-report.json"), JSON.stringify(report));
    }
    const run = spawnSync(
      process.execPath,
      ["--input-type=module", "-e", assertStepScript()],
      { cwd: dir, encoding: "utf8" },
    );
    return { status: run.status, stderr: run.stderr ?? "" };
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
};

const funnelReport = (overrides: {
  title?: string;
  testStatus?: string;
  resultStatus?: string;
  skipped?: number;
}): Record<string, unknown> => ({
  suites: [
    {
      specs: [
        {
          title: overrides.title ?? funnelTitle,
          tests: [
            {
              status: overrides.testStatus ?? "expected",
              results: [{ status: overrides.resultStatus ?? "passed" }],
            },
          ],
        },
      ],
    },
  ],
  stats: { skipped: overrides.skipped ?? 0 },
});

test("dev-id extraction step reads the build_config.rs constant verbatim", () => {
  const buildConfig = readFileSync(
    new URL("../origa_ui/build_config.rs", import.meta.url),
    "utf8",
  );
  const declared = buildConfig.match(
    /DEFAULT_UMAMI_DEV_WEBSITE_ID[^"]*"([0-9a-f-]{36})"/,
  );
  assert.ok(declared, "build_config.rs lost its dev website id constant");

  const dir = mkdtempSync(join(tmpdir(), "telemetry-devid-"));
  try {
    const outputFile = join(dir, "github-output");
    writeFileSync(outputFile, "");
    const repoRoot = new URL("..", import.meta.url).pathname;
    const run = spawnSync("bash", ["-c", devIdStepScript()], {
      cwd: repoRoot,
      encoding: "utf8",
      env: { ...process.env, GITHUB_OUTPUT: outputFile },
    });
    assert.equal(
      run.status,
      0,
      `dev-id extraction failed: ${run.stderr ?? ""}`,
    );
    assert.equal(readFileSync(outputFile, "utf8").trim(), `id=${declared[1]}`);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

test("anti-skip assert accepts exactly the passed funnel outcome", () => {
  const run = runAssert(funnelReport({}));
  assert.equal(run.status, 0, run.stderr);
});

test("anti-skip assert fails when the funnel probe-skips on a muted dist", () => {
  const run = runAssert(
    funnelReport({
      testStatus: "skipped",
      resultStatus: "skipped",
      skipped: 1,
    }),
  );
  assert.notEqual(run.status, 0, "a skipped funnel must fail the leg");
});

test("anti-skip assert fails when the report is missing", () => {
  const run = runAssert(null);
  assert.notEqual(run.status, 0, "a missing report must fail the leg");
});

test("anti-skip assert fails on a report without the funnel spec", () => {
  const run = runAssert(funnelReport({ title: "Другой сценарий" }));
  assert.notEqual(run.status, 0, "a foreign spec must not satisfy the leg");
});
