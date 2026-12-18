import assert from "node:assert/strict";
import { mock, test } from "node:test";

import type { Page } from "@playwright/test";

import type { ShotEntry } from "../manifest.ts";
import { requiredPin } from "../pin.ts";
import type { ShotContext, ShotSink } from "../types.ts";

/**
 * The example recall answer mounts its sentence slot before the token
 * translator resolves: the outer span is visible while the inside
 * still shows the "Загрузка словарей…" spinner. The pinned behaviour:
 * the reveal is clicked, the spinner is waited out inside the
 * sentence span and visible tokens are insisted on before the answer
 * frame — a blind pause proves nothing about the dictionary state.
 */
const calls: string[] = [];
let spinnerGone = true;
let tokensReady = true;

function reset(flags: { spinnerGone?: boolean; tokensReady?: boolean }): void {
  calls.length = 0;
  spinnerGone = flags.spinnerGone ?? true;
  tokensReady = flags.tokensReady ?? true;
}

mock.module("@playwright/test", {
  namedExports: {
    expect: (target: { label: string } | boolean) => {
      if (typeof target === "boolean") {
        return {
          toBe: (expected: boolean) => {
            calls.push(`value:${target}:${expected}`);
            assert.equal(target, expected);
          },
        };
      }
      return {
        toBeVisible: async (options?: { timeout: number }): Promise<void> => {
          calls.push(
            `visible:${target.label}:${options?.timeout ?? "default"}`,
          );
          if (!tokensReady && target.label.includes(".token-")) {
            throw new Error("the sentence carries no tokens");
          }
        },
        toBeHidden: async (): Promise<void> => {
          calls.push(`hidden:${target.label}`);
        },
        toHaveCount: async (
          count: number,
          options: { timeout: number },
        ): Promise<void> => {
          calls.push(`count:${target.label}:${count}:${options.timeout}`);
          if (
            !spinnerGone &&
            target.label.includes("translator-dict-loading")
          ) {
            throw new Error("the dictionary spinner is still up");
          }
        },
      };
    },
  },
});

const { lessonExampleRecallScenario } = await import(
  "./lesson-example-recall.ts"
);

const EXAMPLE_MARKER = '[data-testid="lesson-example-reveal"]';

function fakeLocator(label: string) {
  return {
    label,
    first: () => {
      calls.push(`first:${label}`);
      return fakeLocator(label);
    },
    getByTestId: (id: string) => fakeLocator(`${label}>${id}`),
    locator: (selector: string) => fakeLocator(`${label}>${selector}`),
    waitFor: async (options: {
      state: string;
      timeout: number;
    }): Promise<void> => {
      calls.push(`visible:${label}:${options.timeout}`);
    },
    isVisible: async () => true,
    click: async () => {
      calls.push(`click:${label}`);
    },
  };
}

function context(): ShotContext {
  return {
    page: {
      url: () => "/lesson",
      goto: async (route: string) => {
        calls.push(`goto:${route}`);
      },
      waitForTimeout: async (ms: number) => {
        calls.push(`timeout:${ms}`);
      },
      getByTestId: (id: string) => fakeLocator(`id:${id}`),
      locator: (selector: string) => ({
        first: () => ({
          waitFor: async () => {
            if (selector !== EXAMPLE_MARKER) {
              throw new Error("marker miss");
            }
          },
        }),
      }),
    } as unknown as Page,
    context: {} as ShotContext["context"],
    baseURL: "http://localhost:1420",
    locale: "ru-RU",
    viewport: "desktop",
  };
}

function sink(): ShotSink & { names: string[] } {
  const names: string[] = [];
  return {
    names,
    entries: [],
    shot: async (name: string, options: { marker: string }) => {
      calls.push(`shot:${name}:${options.marker}`);
      names.push(name);
      return { screen: name, file: "fake.png" } as unknown as ShotEntry;
    },
  } as unknown as ShotSink & { names: string[] };
}

test("the answer gates precede the answer frame, scoped to the sentence span", async () => {
  reset({});
  const shotSink = sink();

  await lessonExampleRecallScenario.run(context(), shotSink);

  assert.ok(
    calls.includes(
      `goto:/lesson?seed=${requiredPin("lesson-example-recall").seed}`,
    ),
    `the pinned route opens: ${calls.join(", ")}`,
  );
  const click = calls.indexOf("click:id:lesson-example-reveal");
  const anchor = calls.indexOf("visible:id:lesson-example-sentence:30000");
  const spinner = calls.indexOf(
    "count:id:lesson-example-sentence>translator-dict-loading:0:45000",
  );
  const tokens = calls.indexOf(
    "visible:id:lesson-example-sentence>.token-word, .token-plain:30000",
  );
  const answer = calls.indexOf("shot:example-answer:lesson-example-sentence");
  assert.ok(click >= 0, "the reveal click is missing");
  // The span is anchored before the count gate: until it mounts, the
  // nested spinner locator matches nothing and toHaveCount(0) would
  // pass vacuously without spending its budget.
  assert.ok(anchor > click, "the sentence anchor must follow the reveal");
  assert.ok(spinner > anchor, "the spinner gate must follow the anchor");
  assert.ok(tokens > spinner, "the token gate must follow the spinner gate");
  assert.ok(
    calls.includes(
      "first:id:lesson-example-sentence>.token-word, .token-plain",
    ),
    "the token gate targets the first token",
  );
  assert.ok(answer > tokens, "the answer frame must follow the token gate");
  assert.ok(
    calls.indexOf("timeout:2000") < 0,
    "the blind 2 s pause is replaced by the gates",
  );
  assert.deepEqual(shotSink.names, ["example-question", "example-answer"]);
});

test("a stuck dictionary spinner fails the run before the answer frame", async () => {
  reset({ spinnerGone: false });
  const shotSink = sink();

  await assert.rejects(
    lessonExampleRecallScenario.run(context(), shotSink),
    /dictionary spinner is still up/,
  );

  assert.deepEqual(
    shotSink.names,
    ["example-question"],
    "the question frame stands, the answer frame is never written",
  );
});

test("a plain-text fallback fails the token gate before the answer frame", async () => {
  reset({ tokensReady: false });
  const shotSink = sink();

  await assert.rejects(
    lessonExampleRecallScenario.run(context(), shotSink),
    /sentence carries no tokens/,
  );

  assert.deepEqual(
    shotSink.names,
    ["example-question"],
    "the question frame stands, the answer frame is never written",
  );
});
