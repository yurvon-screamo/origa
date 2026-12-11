import type { Page } from "@playwright/test";

/**
 * Terminal settle of the kanji writing practice (uwuwu#2253): during
 * art loading neither branch is final — `load_error` is still false
 * (controls render, Hint disabled), so "first visible control" races
 * the resolution. Terminal signs: the error block visible (`error`),
 * or the Hint button enabled with the art parsed (`ready`).
 * Returns null when neither settled within the timeout.
 */
export async function waitPracticeSettled(
  page: Page,
  errorTestId: string,
  hintTestId: string,
  timeoutMs = 60_000,
): Promise<string | null> {
  return page
    .waitForFunction(
      (args) => {
        const errorEl = document.querySelector(
          `[data-testid="${args.errorTestId}"]`,
        );
        if (errorEl) {
          const style = getComputedStyle(errorEl);
          if (style.display !== "none" && style.visibility !== "hidden") {
            return "error";
          }
        }
        const hint = document.querySelector(
          `[data-testid="${args.hintTestId}"]`,
        );
        if (
          hint instanceof HTMLButtonElement &&
          !hint.disabled &&
          hint.offsetParent !== null
        ) {
          return "ready";
        }
        return null;
      },
      { errorTestId, hintTestId },
      { timeout: timeoutMs },
    )
    .then((handle) => handle.jsonValue() as Promise<string>)
    .catch(() => null);
}
