/**
 * Closing a browser session after something already went wrong.
 *
 * `context.close()` over a dead or crashed target throws its own
 * "Protocol error" — and in a `finally` block that exception replaces the
 * error that is already on its way out. A scenario that failed with its
 * renderer gone then surfaced as "the context failed to close", and a
 * capture round was spent on that false diagnosis (uwuwu#2649, uwuwu#3015).
 *
 * `closeWithoutMasking` reports the close failure on its own line and
 * never throws: the original error keeps flying. On the success path the
 * plain `close()` stays, so a real failure to release a session is still
 * loud.
 */
export async function closeWithoutMasking(
  close: () => Promise<void>,
  subject: string,
  log: (line: string) => void = console.error,
): Promise<void> {
  try {
    await close();
  } catch (error) {
    log(
      `  ! ${subject}: close() failed after the failure above — ` +
        `${error instanceof Error ? error.message : String(error)}`,
    );
  }
}
