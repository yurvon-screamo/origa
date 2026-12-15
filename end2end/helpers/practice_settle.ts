import type { Page } from "@playwright/test";

/**
 * Terminal settle of the kanji writing practice: during art loading
 * neither branch is final — `load_error` is still false and the
 * canvas has no `data-art-ready`, so "first visible control" races
 * the resolution. Terminal signs: the error block visible (`error`),
 * or the canvas carrying `data-art-ready="true"` with the art parsed
 * (`ready`). Returns null when neither settled within the timeout.
 */
export async function waitPracticeSettled(
  page: Page,
  errorTestId: string,
  canvasTestId: string,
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
        const canvas = document.querySelector(
          `[data-testid="${args.canvasTestId}"]`,
        );
        if (
          canvas instanceof HTMLCanvasElement &&
          canvas.getAttribute("data-art-ready") === "true" &&
          canvas.offsetParent !== null
        ) {
          return "ready";
        }
        return null;
      },
      { errorTestId, canvasTestId },
      { timeout: timeoutMs },
    )
    .then((handle) => handle.jsonValue() as Promise<string>)
    .catch(() => null);
}
