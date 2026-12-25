/**
 * Colour variables of the calling shell, removed before a build tool runs.
 *
 * trunk 0.21.14 reads NO_COLOR as the value of its `--no-color` flag and
 * accepts only `true` or `false`: an agent session that exports NO_COLOR=1
 * kills `trunk serve` and `trunk build` before the first build line
 * (`error: invalid value '1' for '--no-color'`). The same session exports
 * FORCE_COLOR; Node prints a warning when both are set. The harness owns
 * the colour mode of its own output, so neither variable reaches the
 * webServer. Returns the names that were removed, for the log.
 */
export function stripColorFlags(
  env: NodeJS.ProcessEnv = process.env,
): string[] {
  const removed: string[] = [];
  for (const name of ["NO_COLOR", "FORCE_COLOR"] as const) {
    if (env[name] !== undefined) {
      delete env[name];
      removed.push(name);
    }
  }
  return removed;
}
