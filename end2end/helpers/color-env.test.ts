import assert from "node:assert/strict";
import { test } from "node:test";
import { stripColorFlags } from "./color-env.ts";

test("strips the agent-session colour variables", () => {
  const env = { NO_COLOR: "1", FORCE_COLOR: "1", PATH: "/bin" };
  assert.deepEqual(stripColorFlags(env), ["NO_COLOR", "FORCE_COLOR"]);
  assert.deepEqual(env, { PATH: "/bin" });
});

test("keeps a clean environment untouched", () => {
  const env = { PATH: "/bin" };
  assert.deepEqual(stripColorFlags(env), []);
  assert.deepEqual(env, { PATH: "/bin" });
});

test("an empty value still counts as set", () => {
  // trunk fails on the presence of NO_COLOR, whatever the value: an empty
  // string parses as an invalid flag value too.
  const env = { NO_COLOR: "" };
  assert.deepEqual(stripColorFlags(env), ["NO_COLOR"]);
  assert.deepEqual(env, {});
});
