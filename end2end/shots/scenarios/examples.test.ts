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
      getByTestId: (id: string) => {
        const locator = { label: `id:${id}` };
        return {
          ...locator,
          first: () => {
            calls.push(`first:${id}`);
            return locator;
          },
        };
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
