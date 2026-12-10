import assert from "node:assert/strict";
import { mock, test } from "node:test";

import type { Page } from "@playwright/test";

import type { ShotContext, ShotSink } from "../types.ts";

/**
 * The words screen is two frames of one state: the viewport frame and
 * the full-page scroll-out. The pinned behaviour: both frames come
 * after the with-card route wait (a visible card is the proof the list
 * is non-empty) and share the `words-page` marker — a frame taken on a
 * login screen, an empty list or a wrong marker is the regression this
 * guards.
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

const { wordsScenario } = await import("./words.ts");

function context(): ShotContext {
  return {
    page: {
      url: () => "/words",
      goto: async (route: string) => {
        calls.push(`goto:${route}`);
      },
      reload: async () => {
        calls.push("reload");
      },
      waitForTimeout: async (ms: number) => {
        calls.push(`timeout:${ms}`);
      },
      evaluate: async (fn: () => unknown) => {
        if (fn.toString().includes("fonts")) {
          calls.push("fonts-ready");
          return undefined;
        }
        throw new Error("unexpected evaluate in the words scenario fake");
      },
      getByTestId: (id: string) => {
        const locator = {
          label: `id:${id}`,
          waitFor: async ({
            state,
            timeout,
          }: {
            state: string;
            timeout: number;
          }) => {
            assert.equal(state, "visible");
            calls.push(`visible:${locator.label}:${timeout}`);
          },
        };
        return { ...locator, first: () => locator };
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
    shot: async (
      name: string,
      options: { marker: string; fullPage?: boolean },
    ) => {
      calls.push(`shot:${name}:${options.marker}:${options.fullPage ?? false}`);
      return {} as ShotSink["entries"][number];
    },
    entries: [],
  } as unknown as ShotSink;
}

test("the words screen is a pair of frames behind the card wait", async () => {
  reset();

  await wordsScenario.run(context(), sink());

  const card = calls.indexOf("visible:id:words-card-item:60000");
  const frame = calls.indexOf("shot:words:words-page:false");
  const full = calls.indexOf("shot:words-full:words-page:true");
  assert.ok(card >= 0, "the with-card route wait is missing");
  assert.ok(frame > card, "the viewport frame must follow the card wait");
  assert.ok(full > frame, "the full-page frame must follow the viewport frame");
  assert.deepEqual(
    calls.filter((call) => call.startsWith("shot:")),
    ["shot:words:words-page:false", "shot:words-full:words-page:true"],
    "the scenario is exactly the frame pair",
  );
});
