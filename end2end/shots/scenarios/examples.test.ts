import assert from "node:assert/strict";
import { mock, test } from "node:test";

import type { Page } from "@playwright/test";

import type { ShotContext, ShotSink } from "../types.ts";

/**
 * The examples screen documents the populated list: the `due-examples`
 * preset seeds example cards, and the scenario's own gate insists on a
 * visible card before the frame. The pinned behaviour: no card, no
 * proof — the capture must fail without writing a frame when the list
 * renders empty, and the gate must precede the shot.
 */
const calls: string[] = [];
let cardVisible = true;

function reset(card: boolean): void {
  calls.length = 0;
  cardVisible = card;
}

mock.module("@playwright/test", {
  namedExports: {
    expect: (target: { label: string }) => ({
      toBeVisible: async (options: { timeout: number }): Promise<void> => {
        calls.push(`visible:${target.label}:${options.timeout}`);
        if (target.label === "id:examples-card-item" && !cardVisible) {
          throw new Error("the list rendered without cards");
        }
      },
      toHaveCount: async (
        count: number,
        options: { timeout: number },
      ): Promise<void> => {
        calls.push(`count:${target.label}:${count}:${options.timeout}`);
      },
    }),
  },
});

const { examplesScenario } = await import("./examples.ts");

function context(): ShotContext {
  return {
    page: {
      url: () => "/examples",
      goto: async (route: string) => {
        calls.push(`goto:${route}`);
      },
      waitForTimeout: async () => {},
      mouse: {
        move: async (x: number, y: number) => {
          calls.push(`mouse:${x},${y}`);
        },
      },
      getByTestId: (id: string) => {
        const scoped = (
          label: string,
          name: string,
        ): Record<string, unknown> => ({
          label,
          first: () => {
            calls.push(`first:${name}`);
            return scoped(label, name);
          },
          getByTestId: (nested: string) => scoped(`${label}>${nested}`, nested),
        });
        return scoped(`id:${id}`, id);
      },
      locator: (selector: string) => {
        const locator = { selector };
        return {
          ...locator,
          waitFor: async () => {
            calls.push(`wait:${selector}`);
          },
        };
      },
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

test("a seeded list passes the card gate before the frame", async () => {
  reset(true);

  await examplesScenario.run(context(), sink());

  assert.ok(
    calls.includes("goto:/examples"),
    `the scenario must navigate to /examples: ${calls.join(", ")}`,
  );
  const page = calls.indexOf("visible:id:examples-page:60000");
  const gate = calls.indexOf("visible:id:examples-card-item:30000");
  const shot = calls.indexOf("shot:examples-list:examples-page");
  assert.ok(page >= 0, "the screen marker wait is missing");
  assert.ok(gate > page, "the card gate must follow the marker wait");
  assert.ok(shot > gate, "the frame must follow the card gate");
  assert.ok(
    calls.some((call) => call === "first:examples-card-item"),
    "the gate targets the first card",
  );
});

test("the loading gates precede the text", async () => {
  // Cards mount before their data resolves: the frame must wait out
  // the sentence skeleton and the "Загрузка словарей…" spinner
  // (translator-dict-loading count 0) and insist on the rendered text
  // — otherwise the proof shows a loading placeholder, not the screen.
  reset(true);

  await examplesScenario.run(context(), sink());

  const card = calls.indexOf("visible:id:examples-card-item:30000");
  const skeleton = calls.indexOf(
    "count:id:examples-card-item>examples-card-text-skeleton:0:30000",
  );
  const dict = calls.indexOf(
    "count:id:examples-card-item>translator-dict-loading:0:30000",
  );
  const text = calls.indexOf(
    "visible:id:examples-card-item>examples-card-text:30000",
  );
  const shot = calls.indexOf("shot:examples-list:examples-page");
  assert.ok(card >= 0, "the card gate is missing");
  assert.ok(skeleton > card, "the skeleton gate must follow the card gate");
  assert.ok(dict > card, "the dictionary gate must follow the card gate");
  assert.ok(text > dict, "the text gate must follow the loading gates");
  assert.ok(shot > text, "the frame must follow the text gate");
  // The gates are scoped to the first card: page-level lookups would
  // produce bare `id:…` labels instead of the `card>…` chain above.
  assert.ok(
    calls.some((call) => call === "first:examples-card-item"),
    "the gates target the first card",
  );
  // The cursor is parked out of the card before the frame, or the shot
  // may carry a hover tooltip that is not on the screen.
  assert.ok(
    calls.indexOf("mouse:2,2") > text,
    "the cursor must park after the text gate",
  );
  assert.ok(
    calls.indexOf("mouse:2,2") < shot,
    "the cursor must park before the frame",
  );
});

test("an empty list fails the gate without a frame", async () => {
  reset(false);

  await assert.rejects(
    examplesScenario.run(context(), sink()),
    /rendered without cards/,
  );

  assert.equal(
    calls.filter((call) => call.startsWith("shot:")).length,
    0,
    "no frame may be written for an empty list",
  );
});
