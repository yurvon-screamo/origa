import assert from "node:assert/strict";
import { test } from "node:test";

import { assertCaptureFlags } from "../scripts/shots-flags.ts";

/** The flag guard of the shots CLI (uwuwu#2555): a flag that belongs to
 * another command must refuse loudly instead of being silently ignored —
 * `--frame` on capture would otherwise look like a selective capture that
 * never happens. */

test("capture refuses --frame in both spellings, naming drop-published", () => {
  // Arrange & Act & Assert
  assert.throws(
    () =>
      assertCaptureFlags(["--frame", "home--home--desktop--ru-RU"], "capture"),
    /--frame applies only to drop-published/,
  );
  assert.throws(
    () => assertCaptureFlags(["--frame=home--home--desktop--ru-RU"], "capture"),
    /--frame applies only to drop-published/,
  );
});

test("capture still refuses --run, its pre-existing foreign flag", () => {
  // Arrange & Act & Assert
  assert.throws(
    () => assertCaptureFlags(["--run", "/tmp/run"], "capture"),
    /--run applies only to coverage and store/,
  );
  assert.throws(
    () => assertCaptureFlags(["--run=/tmp/run"], "capture"),
    /--run applies only to coverage and store/,
  );
});

test("drop-published accepts --frame: the prologue command is the flag's home", () => {
  // Arrange & Act & Assert
  assert.doesNotThrow(() =>
    assertCaptureFlags(
      ["--frame", "home--home--desktop--ru-RU"],
      "drop-published",
    ),
  );
});

test("lookalike flags do not trip the guard on capture", () => {
  // Arrange & Act & Assert
  assert.doesNotThrow(() =>
    assertCaptureFlags(["--framework", "x", "--runner=1"], "capture"),
  );
});

test("non-capture commands are outside the guard's jurisdiction", () => {
  // Arrange & Act & Assert
  assert.doesNotThrow(() =>
    assertCaptureFlags(["--run", "/tmp/run"], "coverage"),
  );
  assert.doesNotThrow(() =>
    assertCaptureFlags(["--run", "/tmp/run"], undefined),
  );
});
