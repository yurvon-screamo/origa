/** Flags that belong to other commands must not be silently ignored. */
export function assertCaptureFlags(
  argv: readonly string[],
  command: string | undefined,
): void {
  if (command !== "capture") return;
  if (
    argv.some(
      (argument) => argument === "--run" || argument.startsWith("--run="),
    )
  ) {
    throw new Error(
      "--run applies only to coverage and store; capture writes to --out",
    );
  }
  if (
    argv.some(
      (argument) =>
        argument === "--frame" || argument.startsWith("--frame="),
    )
  ) {
    throw new Error("--frame applies only to drop-published");
  }
}
