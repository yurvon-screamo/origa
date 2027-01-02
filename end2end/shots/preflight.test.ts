import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { test } from "node:test";

import {
  APP_PORT,
  LOCAL_CDN_PORT,
  TRAILBASE_BASE_URL,
  TRAILBASE_PORT,
  derivedE2ePorts,
  formatE2ePortEnv,
} from "./config.ts";
import { evaluatePreflight, type PreflightFacts } from "./preflight.ts";
import { N4_PRESET_IDS } from "./presets/registry.ts";

function facts(overrides: Partial<PreflightFacts> = {}): PreflightFacts {
  return {
    serveMode: "build",
    nodeModulesPresent: true,
    fontsReady: true,
    dictPresent: true,
    distPoisoned: false,
    coldBuild: false,
    selectedPresets: [],
    derivedPorts: derivedE2ePorts("/repo"),
    bakedChunks: null,
    expectedTrailbaseUrl: TRAILBASE_BASE_URL,
    corpusProbe: { path: "dictionaries/JmdictFurigana.rkyv", present: true },
    listeners: [],
    appBaseUrl: "http://localhost:1420",
    cdnBaseUrl: "http://localhost:8080",
    cdnCacheDir: "/repo/cdn",
    repoRoot: "/repo",
    awsProfilePresent: null,
    adminPasswordConfigured: true,
    outDirInsideRepo: false,
    examinerEnabled: false,
    examModelTag: "d3:2b",
    ollamaUrl: "http://localhost:11434",
    ollamaModels: null,
    ...overrides,
  };
}

test("a ready environment produces no errors", () => {
  const report = evaluatePreflight(facts());

  assert.deepEqual(report.errors, []);
});

test("a cold build tree only warns, naming the warm-up with the env pair", () => {
  const report = evaluatePreflight(facts({ coldBuild: true }));

  assert.deepEqual(report.errors, []);
  assert.equal(report.warnings.length, 1);
  assert.match(report.warnings[0], /холодное дерево/);
  assert.ok(report.warnings[0].includes(`TRAILBASE_URL=${TRAILBASE_BASE_URL}`));
  assert.match(
    report.warnings[0],
    /ORIGA_CDN_BASE_URL=http:\/\/localhost:8080/,
  );
  assert.match(report.warnings[0], /trunk build/);
});

test("the N4 preset class is re-derived from the preset call graph", () => {
  // Mechanism, not a copied literal (origa#2808 round 2): a preset
  // file whose body awaits the N4 onboarding path — directly
  // (`onboarded`, `completeOnboardingToScoring`) or through the
  // due-vocabulary seeders — belongs to the class. File basename is
  // the preset id for every implementation file in this directory.
  const presetsDir = join(import.meta.dirname, "presets");
  const n4Call =
    /\bawait\s+(?:onboarded|seedDueVocabulary|dueWords|completeOnboardingToScoring)\s*\(/;
  const derived = readdirSync(presetsDir)
    .filter(
      (name) =>
        name.endsWith(".ts") &&
        !name.endsWith(".test.ts") &&
        name !== "index.ts" &&
        name !== "registry.ts",
    )
    .filter((name) => n4Call.test(readFileSync(join(presetsDir, name), "utf8")))
    .map((name) => name.slice(0, -".ts".length))
    .sort();

  assert.deepEqual(derived, [...N4_PRESET_IDS].sort());
});

test("a build capture with the phrase-listen preset warns by name", () => {
  const report = evaluatePreflight(
    facts({ selectedPresets: ["phrase-listen"] }),
  );

  assert.deepEqual(report.errors, []);
  assert.equal(report.warnings.length, 1);
  assert.match(report.warnings[0], /phrase-listen/);
});

test("a build capture with an N4 preset warns with the release-dist recipe", () => {
  const derived = derivedE2ePorts("/repo");
  const report = evaluatePreflight(facts({ selectedPresets: ["due-corpus"] }));

  assert.deepEqual(report.errors, []);
  assert.equal(report.warnings.length, 1);
  const warning = report.warnings[0];
  assert.match(warning, /due-corpus/);
  assert.match(warning, /debug-WASM/);
  assert.match(warning, />1 ч/);
  assert.match(warning, /trunk build --release/);
  assert.ok(
    warning.includes(`TRAILBASE_URL=http://localhost:${derived.trailbase}`),
  );
  assert.ok(
    warning.includes(`ORIGA_CDN_BASE_URL=http://localhost:${derived.cdn}`),
  );
  assert.ok(warning.includes("SHOT_SERVE=dist"));
  // No CI=true port trio in the recipe: SHOT_SERVE keeps the derived
  // ports of the checkout, so the command copies as is.
  assert.ok(!warning.includes("CI=true"));
});

test("the debug warning names only the selected N4 presets, all of them", () => {
  const report = evaluatePreflight(
    facts({ selectedPresets: ["fresh", "due-corpus", "onboarded"] }),
  );

  assert.equal(report.warnings.length, 1);
  const warning = report.warnings[0];
  assert.match(warning, /due-corpus/);
  assert.match(warning, /onboarded/);
  for (const notSelected of [
    "due-words",
    "due-hard-words",
    "onboarded-history",
    "onboarding-summary",
  ]) {
    assert.ok(
      !warning.includes(notSelected),
      `warning must not name unselected preset ${notSelected}`,
    );
  }
});

test("a build capture without an N4 preset and a dist capture stay silent", () => {
  assert.deepEqual(
    evaluatePreflight(facts({ selectedPresets: ["fresh"] })).warnings,
    [],
  );
  assert.deepEqual(
    evaluatePreflight(
      facts({ serveMode: "dist", selectedPresets: ["due-corpus"] }),
    ).warnings,
    [],
  );
});

test("a cold tree with an N4 preset carries both warnings", () => {
  const report = evaluatePreflight(
    facts({ coldBuild: true, selectedPresets: ["onboarded"] }),
  );

  assert.deepEqual(report.errors, []);
  assert.equal(report.warnings.length, 2);
  assert.match(report.warnings[0], /холодное дерево/);
  assert.match(report.warnings[1], /onboarded/);
});

test("a warm build tree and a cold dist tree stay silent", () => {
  assert.deepEqual(evaluatePreflight(facts()).warnings, []);
  assert.deepEqual(
    evaluatePreflight(facts({ serveMode: "dist", coldBuild: true })).warnings,
    [],
  );
});

test("a missing corpus font fails the capture", () => {
  const report = evaluatePreflight(facts({ fontsReady: false }));

  assert.equal(report.errors.length, 1);
  assert.match(report.errors[0], /шрифт/u);
});

test("a dist bundle without baked fonts fails the capture", () => {
  // uwuwu#3589 branch A: a dist built from a fontless corpus registers
  // zero fonts; the capture must stop before the first frame.
  const report = evaluatePreflight(
    facts({ serveMode: "dist", fontsReady: false }),
  );

  assert.equal(report.errors.length, 1);
  assert.match(report.errors[0], /@font-face|woff2/u);
});

test("a missing tokenizer dictionary only warns", () => {
  const report = evaluatePreflight(facts({ dictPresent: false }));

  assert.deepEqual(report.errors, []);
  assert.equal(report.warnings.length, 1);
});

test("a stale corpus only warns", () => {
  const report = evaluatePreflight(
    facts({ corpusProbe: { path: "grammar/x.json", present: false } }),
  );

  assert.deepEqual(report.errors, []);
  assert.match(report.warnings[0], /отстаёт/);
});

test("a poisoned bundle fails the capture", () => {
  const report = evaluatePreflight(
    facts({ serveMode: "dist", distPoisoned: true }),
  );

  assert.equal(report.errors.length, 1);
  assert.match(report.errors[0], /trunk build --release/);
});

test("a bundle baked with foreign ports fails before the capture", () => {
  const report = evaluatePreflight(
    facts({
      cdnBaseUrl: "http://localhost:18080",
      expectedTrailbaseUrl: "http://localhost:14000",
      bakedChunks: ["http://localhost:4000", "http://localhost:8080"],
    }),
  );

  assert.equal(report.errors.length, 2);
  assert.match(
    report.errors.join("\n"),
    /TRAILBASE_URL=http:\/\/localhost:14000/u,
  );
  assert.match(
    report.errors.join("\n"),
    /ORIGA_CDN_BASE_URL=http:\/\/localhost:18080/u,
  );
  assert.ok(
    report.errors.every((error) =>
      error.includes(
        `derived-тройка этого чекаута: ${formatE2ePortEnv(derivedE2ePorts("/repo"))}`,
      ),
    ),
  );
});

test("loopback aliases of the declared ports pass the baked check", () => {
  const report = evaluatePreflight(
    facts({
      cdnBaseUrl: "http://localhost:18080",
      expectedTrailbaseUrl: "http://localhost:14000",
      bakedChunks: ["http://127.0.0.1:14000", "http://127.0.0.1:18080"],
    }),
  );

  assert.deepEqual(report.errors, []);
});

test("an output directory inside the repository fails the capture", () => {
  const report = evaluatePreflight(facts({ outDirInsideRepo: true }));

  assert.match(report.errors[0], /внутри репозитория/);
});

test("a missing node_modules fails the capture", () => {
  const report = evaluatePreflight(facts({ nodeModulesPresent: false }));

  assert.match(report.errors[0], /npm ci/);
});

test("a missing e2e configuration fails the capture before the browser starts", () => {
  const report = evaluatePreflight(facts({ adminPasswordConfigured: false }));

  assert.equal(report.errors.length, 1);
  assert.match(report.errors[0], /ORIGA_ADMIN_PASSWORD/);
});

test("a missing upload profile fails the capture before it starts", () => {
  const report = evaluatePreflight(facts({ awsProfilePresent: false }));

  assert.match(report.errors[0], /origa-t3/);
});

test("a listener from another checkout fails the capture", () => {
  const report = evaluatePreflight(
    facts({
      listeners: [{ port: APP_PORT, pid: 4242, cwd: "/home/other/worktree" }],
    }),
  );

  assert.equal(report.warnings.length, 0);
  assert.match(report.errors[0], /чужой сервер не переиспользуется/);
});

test("a dual-stack listener produces one verdict for its port", () => {
  const report = evaluatePreflight(
    facts({
      listeners: [
        { port: APP_PORT, pid: 4242, cwd: "/home/other/worktree" },
        { port: APP_PORT, pid: 4242, cwd: "/home/other/worktree" },
      ],
    }),
  );

  assert.equal(report.errors.length, 1);
  assert.match(report.errors[0], /чужой сервер не переиспользуется/);
});

test("an unreadable first record does not suppress the pair's verdict", () => {
  // The dedup key is claimed only after the ownership filters: a record
  // with an unreadable cwd must not eat the verdict of a readable twin.
  const report = evaluatePreflight(
    facts({
      listeners: [
        { port: APP_PORT, pid: 4242, cwd: null },
        { port: APP_PORT, pid: 4242, cwd: "/home/other/worktree" },
      ],
    }),
  );

  assert.equal(report.errors.length, 1);
  assert.match(report.errors[0], /чужой сервер не переиспользуется/);
  assert.match(report.errors[0], /worktree/);
});

test("two processes on the same port still produce two verdicts", () => {
  const report = evaluatePreflight(
    facts({
      listeners: [
        { port: APP_PORT, pid: 4242, cwd: "/home/other/worktree" },
        { port: APP_PORT, pid: 5252, cwd: "/home/other/tool" },
      ],
    }),
  );

  assert.equal(report.errors.length, 2);
  assert.match(report.errors[0], /worktree/);
  assert.match(report.errors[1], /tool/);
});

test("a stranger on the app and TrailBase ports keeps both verdicts", () => {
  const report = evaluatePreflight(
    facts({
      listeners: [
        { port: APP_PORT, pid: 4242, cwd: "/home/other/worktree" },
        { port: APP_PORT, pid: 4242, cwd: "/home/other/worktree" },
        { port: TRAILBASE_PORT, pid: 4242, cwd: "/home/other/worktree" },
      ],
    }),
  );

  assert.equal(report.errors.length, 2);
  assert.match(report.errors[0], /чужой сервер не переиспользуется/);
  assert.match(report.errors[1], /E2E_TRAILBASE_PORT=<свободный>/);
});

test("a stranger on the app and CDN ports keeps both verdicts", () => {
  const report = evaluatePreflight(
    facts({
      listeners: [
        { port: APP_PORT, pid: 4242, cwd: "/home/other/worktree" },
        { port: APP_PORT, pid: 4242, cwd: "/home/other/worktree" },
        { port: LOCAL_CDN_PORT, pid: 4242, cwd: "/home/other/worktree" },
      ],
    }),
  );

  assert.equal(report.errors.length, 2);
  assert.match(report.errors[0], /чужой сервер не переиспользуется/);
  assert.match(report.errors[1], /E2E_CDN_PORT/);
});

test("a stranger on the TrailBase port fails the capture", () => {
  const report = evaluatePreflight(
    facts({
      listeners: [{ port: TRAILBASE_PORT, pid: 4242, cwd: "/home/other/tool" }],
    }),
  );

  assert.match(report.errors[0], /E2E_TRAILBASE_PORT=<свободный>/);
});

test("a stranger on the CDN port fails the capture and names the override", () => {
  const report = evaluatePreflight(
    facts({
      listeners: [
        { port: LOCAL_CDN_PORT, pid: 4242, cwd: "/home/other/llama.cpp" },
      ],
    }),
  );

  assert.match(report.errors[0], /E2E_CDN_PORT/);
});

test("a stranger on the CDN port is harmless without a local corpus", () => {
  const report = evaluatePreflight(
    facts({
      cdnCacheDir: null,
      listeners: [
        { port: LOCAL_CDN_PORT, pid: 4242, cwd: "/home/other/llama.cpp" },
      ],
    }),
  );

  assert.deepEqual(report.errors, []);
});

test("a listener of unknown ownership stays unreported", () => {
  const report = evaluatePreflight(
    facts({ listeners: [{ port: LOCAL_CDN_PORT, pid: null, cwd: null }] }),
  );

  assert.deepEqual(report.errors, []);
  assert.deepEqual(report.warnings, []);
});

test("a listener of the same checkout is not reported", () => {
  const report = evaluatePreflight(
    facts({ listeners: [{ port: APP_PORT, pid: 4242, cwd: "/repo" }] }),
  );

  assert.deepEqual(report.errors, []);
  assert.deepEqual(report.warnings, []);
});

test("an unreachable Ollama fails an examining run before a pixel is written", () => {
  const report = evaluatePreflight(
    facts({ examinerEnabled: true, ollamaModels: null }),
  );

  assert.equal(report.errors.length, 1);
  assert.match(report.errors[0], /Ollama недоступен/);
});

test("a missing exam model fails an examining run", () => {
  const report = evaluatePreflight(
    facts({
      examinerEnabled: true,
      ollamaModels: ["d3:2b", "d3:4b"],
      examModelTag: "d3:9b",
    }),
  );

  assert.equal(report.errors.length, 1);
  assert.match(report.errors[0], /ollama pull d3:9b/);
});

test("an examining run with the model pulled passes", () => {
  const report = evaluatePreflight(
    facts({
      examinerEnabled: true,
      ollamaModels: ["d3:2b"],
      examModelTag: "d3:2b",
    }),
  );

  assert.deepEqual(report.errors, []);
});
