import assert from "node:assert/strict";
import { mock, test } from "node:test";

import type { Page } from "@playwright/test";

import type { ShotContext, ShotSink } from "../types.ts";

/**
 * The add-words drawer visits its four input tabs BEFORE the analysis:
 * after it the drawer moves to the preview stage, where the tab strip
 * is not rendered at all, so a tab click there hangs out the whole test
 * timeout (the uwuwu#1761 hang). The pinned behaviour: the tab order,
 * the fill before the analyze click, and the five frames with their own
 * markers — each frame settles on its stage element, not the drawer
 * shell, so a wrong stage cannot pass. The preview input is the
 * identity pair 青/青い (uwuwu#1865): the frame is gated on the
 * duplicate badge and settles on the preview container.
 */
const calls: string[] = [];

function reset(): void {
  calls.length = 0;
}

mock.module("@playwright/test", {
  namedExports: {
    expect: (target: { label: string }) => ({
      toBeVisible: async (options: { timeout: number }): Promise<void> => {
        calls.push(`visible:${target.label}:${options.timeout}`);
      },
    }),
  },
});

const { wordsAddScenario } = await import("./words-add.ts");

function context(): ShotContext {
  return {
    page: {
      goto: async (route: string) => {
        calls.push(`goto:${route}`);
      },
      getByTestId: (id: string) => ({
        click: async () => {
          calls.push(`click:${id}`);
        },
        fill: async (text: string) => {
          calls.push(`fill:${id}:${text}`);
        },
        evaluate: async () => {
          calls.push(`evaluate:${id}`);
        },
        first: () => ({ label: `id:${id}` }),
        label: `id:${id}`,
      }),
      locator: (selector: string) => ({
        label: `css:${selector}`,
      }),
    } as unknown as Page,
    context: {} as ShotContext["context"],
    baseURL: "http://localhost:1420",
    locale: "ru-RU",
    viewport: "desktop",
  };
}

function sink(): ShotSink {
  return {
    shot: async (name: string, options: { marker: string }) => {
      calls.push(`shot:${name}:${options.marker}`);
      return {} as ShotSink["entries"][number];
    },
    entries: [],
  } as unknown as ShotSink;
}

test("the drawer visits every tab before the analysis", async () => {
  reset();

  await wordsAddScenario.run(context(), sink());

  const analyze = calls.indexOf("click:words-drawer-analyze-btn");
  assert.ok(analyze >= 0, "the analyze click is missing");
  for (const tab of [
    "words-add-tabs-anki",
    "words-add-tabs-image",
    "words-add-tabs-audio",
    "words-add-tabs-text",
  ]) {
    const click = calls.indexOf(`click:${tab}`);
    assert.ok(click >= 0, `the ${tab} click is missing`);
    assert.ok(click < analyze, `the ${tab} click must precede the analysis`);
  }
});

test("the text is filled before the analyze click", async () => {
  reset();

  await wordsAddScenario.run(context(), sink());

  const fill = calls.indexOf("fill:words-drawer-textarea:青 青い 本 中");
  const analyze = calls.indexOf("click:words-drawer-analyze-btn");
  assert.ok(fill >= 0, "the textarea fill is missing");
  assert.ok(fill < analyze, "the fill must precede the analyze click");
});

test("the drawer scrolls to the bottom before the preview frame", async () => {
  reset();

  await wordsAddScenario.run(context(), sink());

  const gate = calls.indexOf("visible:id:analyzed-duplicate-badge:30000");
  const scroll = calls.indexOf("evaluate:words-add-drawer");
  const shot = calls.indexOf("shot:words-add-preview:words-drawer-preview");
  assert.ok(gate >= 0, "the preview gate is missing");
  assert.ok(scroll > gate, "the scroll must follow the preview gate");
  assert.ok(
    scroll >= 0 && scroll < shot,
    "the scroll must precede the preview frame",
  );
});

test("the five frames settle on their own stage markers", async () => {
  reset();

  await wordsAddScenario.run(context(), sink());

  assert.deepEqual(
    calls.filter((call) => call.startsWith("shot:")),
    [
      "shot:words-add-input:words-add-drawer",
      "shot:words-add-anki:words-drawer-anki",
      'shot:words-add-image:css=[data-testid="words-add-drawer"] div.border-dashed:has(input[type="file"][accept^="image"])',
      'shot:words-add-audio:css=[data-testid="words-add-drawer"] div.border-dashed:has(input[type="file"][accept="audio/*"])',
      "shot:words-add-preview:words-drawer-preview",
    ],
    "the drawer frames must match the stage markers in order",
  );
});

test("every drawer frame is gated on its own stage marker", async () => {
  reset();

  await wordsAddScenario.run(context(), sink());

  // A frame taken on a stage that has not settled is the regression
  // class behind the uwuwu#1761 hang: each stage asserts its own
  // element before the shot, and the preview gate targets the analyzed
  // row, not the drawer shell (the wrong stage cannot pass).
  const stages: Array<[string, string]> = [
    [
      "visible:id:words-add-drawer:15000",
      "shot:words-add-input:words-add-drawer",
    ],
    [
      "visible:id:words-drawer-anki:10000",
      "shot:words-add-anki:words-drawer-anki",
    ],
    [
      "visible:id:analyzed-duplicate-badge:30000",
      "shot:words-add-preview:words-drawer-preview",
    ],
  ];
  for (const [gate, frame] of stages) {
    const gateAt = calls.indexOf(gate);
    const frameAt = calls.indexOf(frame);
    assert.ok(gateAt >= 0, `the stage gate is missing: ${gate}`);
    assert.ok(
      frameAt > gateAt,
      `the frame must follow its stage gate: ${frame}`,
    );
  }
});

test("the image and audio frames are gated on their own drop zones", async () => {
  reset();

  await wordsAddScenario.run(context(), sink());

  // The same selectors as the scenario: the image drop zone matches any
  // image accept, the audio one is exact — the gate and the frame
  // marker must be the same element.
  const gates: Array<[string, string]> = [
    [
      'css=[data-testid="words-add-drawer"] div.border-dashed:has(input[type="file"][accept^="image"])',
      'visible:css:[data-testid="words-add-drawer"] div.border-dashed:has(input[type="file"][accept^="image"]):10000',
    ],
    [
      'css=[data-testid="words-add-drawer"] div.border-dashed:has(input[type="file"][accept="audio/*"])',
      'visible:css:[data-testid="words-add-drawer"] div.border-dashed:has(input[type="file"][accept="audio/*"]):10000',
    ],
  ];
  for (const [marker, gate] of gates) {
    const gateAt = calls.indexOf(gate);
    const shotAt = calls.findIndex((call) => call.includes(`:${marker}`));
    assert.ok(gateAt >= 0, `the drop-zone gate is missing: ${gate}`);
    assert.ok(shotAt > gateAt, `the frame must follow its own gate: ${marker}`);
  }
});
