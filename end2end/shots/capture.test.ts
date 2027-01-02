import assert from "node:assert/strict";
import { mkdtemp, readFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import type { Page } from "@playwright/test";

import { createSink } from "./capture.ts";
import { readProof } from "./manifest.ts";
import { minimalPng } from "./test-png.ts";

// The sink measures computed styles; the stubbed element carries them.
Object.assign(globalThis, {
  getComputedStyle: (element: { style: unknown }): unknown => element.style,
  window: { innerHeight: 800 },
});

interface MarkerState {
  readonly count?: number;
  readonly opacity?: number;
  readonly top?: number;
  readonly bottom?: number;
  readonly splashAttached?: boolean;
}

function fakePage(state: MarkerState = {}): Page {
  const marker = {
    first: () => marker,
    count: async () => state.count ?? 1,
    evaluate: async (
      callback: (element: unknown, allowOffscreen: boolean) => boolean,
      allowOffscreen: boolean,
    ) =>
      callback(
        {
          style: {
            opacity: String(state.opacity ?? 1),
            visibility: "visible",
            display: "block",
          },
          getBoundingClientRect: () => ({
            top: state.top ?? 10,
            bottom: state.bottom ?? 200,
            height: (state.bottom ?? 200) - (state.top ?? 10),
          }),
        },
        allowOffscreen,
      ),
  };
  const splash = {
    first: () => splash,
    waitFor: async () => {
      if (state.splashAttached) throw new Error("splash still attached");
    },
  };
  const page = {
    locator: (selector: string) =>
      selector === "#origa-boot-splash" ? splash : marker,
    getByTestId: (id: string) => (id === "splash" ? splash : marker),
    screenshot: async () => minimalPng(),
  };
  return page as unknown as Page;
}

async function sinkShot(
  state: MarkerState,
  options: { fullPage?: boolean; marker?: string } = {},
): Promise<{ file: string; sha256: string }> {
  const outDir = await mkdtemp(join(tmpdir(), "shots-capture-test-"));
  const sink = createSink(fakePage(state), {
    outDir,
    scenario: "home",
    title: "home",
    route: "/home",
    viewport: "desktop",
    locale: "ru-RU",
    baseURL: "http://localhost:1420",
    cdnBaseUrl: "http://localhost:8080",
    commit: "abc123",
    markerTimeout: 50,
  });
  const entry = await sink.shot("home", {
    marker: options.marker ?? "home-page",
    fullPage: options.fullPage,
  });
  const png = entry.file === "" ? null : await readFile(entry.file);
  return {
    file: entry.file,
    sha256: png === null ? "" : (readProof(png)?.commit ?? ""),
  };
}

test("a settled marker produces a stamped frame", async () => {
  const result = await sinkShot({});
  assert.notEqual(result.file, "");
  assert.equal(result.sha256, "abc123");
});

test("a scoped source digest is stamped, a null digest leaves the stamp plain", async () => {
  const digest = "a".repeat(64);
  for (const [provided, expected] of [
    [digest, digest],
    [null, undefined],
  ] as const) {
    const outDir = await mkdtemp(join(tmpdir(), "shots-capture-digest-"));
    const sink = createSink(fakePage({}), {
      outDir,
      scenario: "feedback-form",
      title: "feedback",
      route: "/lesson",
      viewport: "mobile-short",
      locale: "ru-RU",
      baseURL: "http://localhost:1420",
      cdnBaseUrl: "http://localhost:8080",
      commit: "abc123",
      markerTimeout: 50,
      sourceDigestFor: async () => provided,
    });
    const entry = await sink.shot("feedback-modal-subject", {
      marker: "feedback-modal",
    });
    const proof = readProof(await readFile(entry.file));
    assert.equal(proof?.sourceDigest, expected);
  }
});

test("a webfont settle failure produces a negative entry without a frame", async () => {
  // uwuwu#3589: a page whose fonts never settle must fail the frame
  // with the fonts named, not ship a serif-fallback screenshot.
  const page = fakePage({});
  Object.assign(page, {
    evaluate: async () => {
      throw new Error("webfonts not ready (missing: IBM Plex Mono)");
    },
  });
  const outDir = await mkdtemp(join(tmpdir(), "shots-capture-fonts-"));
  const sink = createSink(page, {
    outDir,
    scenario: "home",
    title: "home",
    route: "/home",
    viewport: "desktop",
    locale: "ru-RU",
    baseURL: "http://localhost:1420",
    cdnBaseUrl: "http://localhost:8080",
    commit: "abc123",
    markerTimeout: 50,
  });
  const reported: string[] = [];
  const originalError = console.error;
  console.error = (...args: unknown[]) => {
    reported.push(args.map(String).join(" "));
  };
  let entry;
  try {
    entry = await sink.shot("home", { marker: "home-page" });
  } finally {
    console.error = originalError;
  }
  assert.equal(entry.file, "");
  // The failure names the scenario, the frame and the viewport, so a
  // capture log line alone is enough to find the broken frame.
  assert.equal(reported.length, 1);
  assert.match(reported[0], /home\/home \[desktop\]: webfonts not ready/u);
});

test("a marker below the fold produces a negative entry", async () => {
  const result = await sinkShot({ top: 900, bottom: 1180 });
  assert.equal(result.file, "");
});

test("fullPage accepts a marker below the viewport", async () => {
  const result = await sinkShot({ top: 900, bottom: 1180 }, { fullPage: true });
  assert.notEqual(result.file, "");
});

test("a fading splash produces a negative entry", async () => {
  const result = await sinkShot({ splashAttached: true });
  assert.equal(result.file, "");
});

test("a missing marker produces a negative entry", async () => {
  const result = await sinkShot({ count: 0 });
  assert.equal(result.file, "");
});

test("a css= selector is resolved as a locator", async () => {
  const result = await sinkShot(
    {},
    {
      marker: "css=canvas.kanji-drawing-canvas",
    },
  );
  assert.equal(result.sha256, "abc123");
});
