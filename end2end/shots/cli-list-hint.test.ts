import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";

const end2endRoot = fileURLToPath(new URL("..", import.meta.url));
const cli = join(end2endRoot, "scripts/shots.ts");

function list(): { status: number | null; stdout: string; stderr: string } {
  const result = spawnSync(process.execPath, [cli, "list"], {
    cwd: end2endRoot,
    encoding: "utf-8",
    timeout: 30_000,
    maxBuffer: 10 * 1024 * 1024,
  });
  if (result.error) throw result.error;
  return {
    status: result.status,
    stdout: result.stdout,
    stderr: result.stderr,
  };
}

test("list hint names the default pair and mobile-short only via --viewports", () => {
  // Arrange
  // Act
  const result = list();

  // Assert
  assert.equal(result.status, 0, result.stderr || "unexpected failure");
  assert.match(result.stdout, /desktop\+mobile/);
  assert.match(result.stdout, /mobile-short.*--viewports mobile-short/);
  assert.doesNotMatch(result.stdout, /дополнительно снимаются на mobile-short/);
});
