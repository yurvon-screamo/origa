import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { readFile } from "node:fs/promises";
import { join } from "node:path";
import { test } from "node:test";

import { repoRoot } from "./config.ts";
import { renderIndex } from "./index.ts";
import type { RegistryShot } from "./registry.ts";

function shot(overrides: Partial<RegistryShot> = {}): RegistryShot {
  return {
    schema: 1,
    scenario: "home",
    screen: "home",
    route: "/home",
    viewport: "desktop",
    locale: "ru-RU",
    width: 1280,
    height: 800,
    fullPage: false,
    bytes: 1000,
    sha256: "a".repeat(64),
    capturedAt: "2026-10-21T10:00:00.000Z",
    commit: "abcdef1234567890",
    baseURL: "http://localhost:1420",
    cdnBaseUrl: "http://localhost:8080",
    url: "https://s3.origa.uwuwu.net/pr-screenshots/x/home.png",
    uploadedSha256: "a".repeat(64),
    uploadedAt: "2026-10-21T10:00:05.000Z",
    ...overrides,
  };
}

test("the index marks itself as generated", () => {
  const index = renderIndex([shot()]);

  assert.match(index, /Сгенерировано/);
  assert.match(index, /Не редактировать вручную/);
});

test("the index links a published capture", () => {
  const index = renderIndex([shot()]);

  assert.match(
    index,
    /\[png\]\(https:\/\/s3\.origa\.uwuwu\.net\/pr-screenshots\/x\/home\.png\)/,
  );
});

test("the index says a capture that was not published", () => {
  const index = renderIndex([
    shot({ url: null, uploadedSha256: null, uploadedAt: null }),
  ]);

  assert.match(index, /не загружен/);
});

test("a new capture never moves the rows of other screens", () => {
  const index = renderIndex([
    shot({ screen: "zeta", capturedAt: "2026-10-20T10:00:00.000Z" }),
    shot({ screen: "alpha", capturedAt: "2026-10-01T10:00:00.000Z" }),
  ]);

  assert.ok(index.indexOf("| alpha |") < index.indexOf("| zeta |"));
});

test("rows are ordered by the full frame key, not by insertion order", () => {
  const inputs = [
    shot({ scenario: "b", screen: "x", viewport: "desktop", locale: "ru-RU" }),
    shot({ scenario: "a", screen: "z", viewport: "mobile", locale: "ru-RU" }),
    shot({ scenario: "a", screen: "z", viewport: "desktop", locale: "en-US" }),
  ];
  const index = renderIndex(inputs);
  const rows = index
    .split("\n")
    .filter(
      (line) =>
        line.startsWith("| ") &&
        !line.startsWith("| Экран") &&
        !line.startsWith("| ---"),
    );

  assert.deepEqual(
    rows.map((row) =>
      row
        .split("|")
        .slice(1, 5)
        .map((cell) => cell.trim()),
    ),
    [
      ["z", "a", "desktop", "en-US"],
      ["z", "a", "mobile", "ru-RU"],
      ["x", "b", "desktop", "ru-RU"],
    ],
  );
});

test("an empty registry still renders a table", () => {
  const index = renderIndex([]);

  assert.match(index, /\| Экран \|/);
});

test("the tracked index equals renderIndex of the tracked registry", async () => {
  const files = execFileSync(
    "git",
    ["-C", repoRoot, "ls-files", "docs/ui-screenshots/shots/*.json"],
    { encoding: "utf-8" },
  )
    .trim()
    .split("\n")
    .filter(Boolean);
  assert.ok(files.length > 0);
  const entries = await Promise.all(
    files.map(
      async (file) =>
        JSON.parse(
          await readFile(join(repoRoot, file), "utf-8"),
        ) as RegistryShot,
    ),
  );
  const tracked = await readFile(
    join(repoRoot, "docs/ui-screenshots/README.md"),
    "utf-8",
  );
  assert.equal(tracked, renderIndex(entries));
});
