import { writeFile } from "node:fs/promises";
import { join } from "node:path";
import { expect, type Page } from "@playwright/test";

import type { Examiner } from "./examiner/examine.ts";
import {
  readPngSize,
  sha256Hex,
  shotFileName,
  stampProof,
  type ShotEntry,
} from "./manifest.ts";
import { decodePngRgba } from "./png-decode.ts";
import { waitForAppReady } from "./scenarios/simple-page.ts";
import type { ShotSink } from "./types.ts";
import type { ViewportTag } from "./viewports.ts";

/** Pixel equality of two screenshots; decoded comparison, byte fallback. */
function screenshotsEqual(a: Buffer, b: Buffer): boolean {
  const left = decodePngRgba(a);
  const right = decodePngRgba(b);
  if (left === null || right === null) return a.equals(b);
  return (
    left.width === right.width &&
    left.height === right.height &&
    left.data.equals(right.data)
  );
}

export interface SinkOptions {
  outDir: string;
  scenario: string;
  title: string;
  route: string;
  viewport: ViewportTag;
  locale: string;
  baseURL: string;
  cdnBaseUrl: string;
  commit: string;
  /** When set, every captured screen is also examined by the d3 decision model. */
  examiner?: Examiner;
  /** Test hook; the harness always uses the 15 s budget. */
  markerTimeout?: number;
  /**
   * Carrier digest of the frame's inventory row (uwuwu#2501), stamped into
   * scoped frames only; null keeps the stamp exactly as before.
   */
  sourceDigestFor?: (screen: string) => Promise<string | null> | string | null;
}

const MARKER_TIMEOUT = 15_000;

/** Stamps provenance into a capture; scoped frames also carry their row digest. */
async function stampedFrame(
  captured: Buffer,
  options: SinkOptions,
  screen: string,
): Promise<Buffer> {
  const sourceDigest = (await options.sourceDigestFor?.(screen)) ?? undefined;
  return stampProof(captured, {
    schema: 1,
    commit: options.commit,
    screen,
    ...(sourceDigest === undefined ? {} : { sourceDigest }),
  });
}

interface EntryFacts {
  name: string;
  fullPage: boolean;
  file: string;
  width: number;
  height: number;
  bytes: number;
  sha256: string;
  capturedAt: string;
}

/**
 * The sink a scenario writes its screens into.
 *
 * It owns the file, the hash and the provenance: a scenario only says
 * which screen it wants and which test-id proves it. The marker is
 * settled before the pixels are written.
 */
export function createSink(page: Page, options: SinkOptions): ShotSink {
  const entries: ShotEntry[] = [];

  const baseEntry = (facts: EntryFacts): ShotEntry => ({
    scenario: options.scenario,
    title: options.title,
    screen: facts.name,
    route: options.route,
    viewport: options.viewport,
    locale: options.locale,
    width: facts.width,
    height: facts.height,
    fullPage: facts.fullPage,
    bytes: facts.bytes,
    sha256: facts.sha256,
    file: facts.file,
    capturedAt: facts.capturedAt,
    commit: options.commit,
    baseURL: options.baseURL,
    cdnBaseUrl: options.cdnBaseUrl,
  });

  return {
    entries,
    shot: async (name, shotOptions) => {
      const fullPage = shotOptions.fullPage ?? false;
      const marker = shotOptions.marker.startsWith("css=")
        ? page.locator(shotOptions.marker.slice(4)).first()
        : page.getByTestId(shotOptions.marker).first();
      const file = join(
        options.outDir,
        shotFileName(options.scenario, name, options.viewport, options.locale),
      );

      const settle = async (): Promise<boolean> => {
        if ((await marker.count()) === 0) return false;
        return await marker.evaluate((element, allowOffscreen) => {
          const style = getComputedStyle(element);
          const rect = element.getBoundingClientRect();
          const viewportHeight = window.innerHeight;
          const visible = Math.max(
            0,
            Math.min(rect.bottom, viewportHeight) - Math.max(rect.top, 0),
          );
          const threshold = 0.8 * Math.min(rect.height, viewportHeight);
          return (
            style.visibility !== "hidden" &&
            style.display !== "none" &&
            Number(style.opacity) >= 0.95 &&
            (allowOffscreen || (rect.height > 0 && visible >= threshold))
          );
        }, fullPage);
      };

      let okay = true;
      try {
        await waitForAppReady(page);
      } catch {
        okay = false;
      }
      if (okay) {
        try {
          await expect
            .poll(settle, { timeout: options.markerTimeout ?? MARKER_TIMEOUT })
            .toBe(true);
        } catch {
          okay = false;
        }
      }
      if (!okay) {
        const failed = baseEntry({
          name,
          fullPage,
          file: "",
          width: 0,
          height: 0,
          bytes: 0,
          sha256: "",
          capturedAt: new Date().toISOString(),
        });
        entries.push(failed);
        console.error(
          `  ✗ ${options.scenario}/${name} [${options.viewport}]: marker "${shotOptions.marker}" did not settle`,
        );
        return failed;
      }

      // Rest state: a walk that clicked its way here parks the pointer
      // over some control, and :hover fills would pose as the resting
      // design in the frame (precedent: scenarios moving to (2, 2)).
      await page.mouse?.move(2, 2);
      // Finish running animations and await webfonts before the shot:
      // the marker settling does not prove the card body under it has
      // settled. The kanji stroke-draw animation (per-stroke delays)
      // and a font swap both repaint subpixel edges after the marker
      // is visible, which made one documentation frame jitter between
      // captures on the same tree (uwuwu#2913). A frame documents the
      // rest state, so animations are driven to their end state here
      // rather than caught mid-flight.
      // Fail closed on webfonts (uwuwu#3589): a frame shot before the
      // branded faces settled — or against a bundle that registered
      // none — carries serif fallback digits and still passes every
      // later gate. Stubs without `evaluate` keep the old skip.
      let fontsError: string | null = null;
      if (typeof page.evaluate === "function") {
        try {
          await page.evaluate(async () => {
            for (const animation of document.getAnimations()) {
              try {
                animation.finish();
              } catch {
                // Infinite animations have no end state to finish to.
              }
            }
            await document.fonts.ready;
            // fonts.ready resolves while some faces are still unloaded
            // (a face used only by late-rendered text, e.g. the stroke
            // numbers inside the kanji SVG, loads on first use); loading
            // every declared face makes the swap land before the shot.
            const faces = [...document.fonts];
            const settled = await Promise.allSettled(
              faces.map((face) => face.load()),
            );
            await document.fonts.ready;
            const branded = [
              "Cormorant Garamond",
              "Noto Sans",
              "IBM Plex Mono",
            ];
            const present = new Set(faces.map((face) => face.family));
            const missing = branded.filter((family) => !present.has(family));
            const failed = faces
              .filter((_, index) => settled[index]?.status === "rejected")
              .map((face) => face.family);
            const notLoaded = [...document.fonts]
              .filter((face) => face.status !== "loaded")
              .map((face) => `${face.family}/${face.status}`);
            if (
              missing.length > 0 ||
              failed.length > 0 ||
              notLoaded.length > 0
            ) {
              throw new Error(
                `webfonts not ready (missing: ${missing.join(", ") || "none"}; ` +
                  `load failed: ${failed.join(", ") || "none"}; ` +
                  `not loaded: ${notLoaded.join(", ") || "none"})`,
              );
            }
            // Two frames so the repaint of the finished state reaches
            // the compositor surface the screenshot reads (uwuwu#3134).
            await new Promise<void>((resolve) =>
              requestAnimationFrame(() =>
                requestAnimationFrame(() => resolve()),
              ),
            );
          });
        } catch (error) {
          fontsError = error instanceof Error ? error.message : String(error);
        }
      }
      if (fontsError !== null) {
        const failed = baseEntry({
          name,
          fullPage,
          file: "",
          width: 0,
          height: 0,
          bytes: 0,
          sha256: "",
          capturedAt: new Date().toISOString(),
        });
        entries.push(failed);
        console.error(
          `  ✗ ${options.scenario}/${name} [${options.viewport}]: ${fontsError}`,
        );
        return failed;
      }
      const capturedAt = new Date().toISOString();
      // Stability loop: a frame that changes between two consecutive
      // screenshots has not reached its rest state in the compositor,
      // whatever the DOM state says (the kanji stroke diagram flipped
      // between rasterizations on the same tree, uwuwu#2913). Re-shoot
      // after two animation frames until two consecutive frames are
      // pixel-identical; the last shot is used either way, and the
      // warning names the frames that never stabilised.
      let captured: Buffer | undefined;
      for (let attempt = 0; attempt < 4; attempt++) {
        const shot = await page.screenshot({
          animations: "disabled",
          fullPage,
        });
        const stable =
          captured !== undefined && screenshotsEqual(captured, shot);
        captured = shot;
        if (stable) break;
        if (attempt === 3) {
          console.warn(
            `  ! ${options.scenario}/${name} [${options.viewport}]: frame did not stabilise after 4 screenshots`,
          );
        }
        try {
          await page.evaluate(
            () =>
              new Promise<void>((resolve) =>
                requestAnimationFrame(() =>
                  requestAnimationFrame(() => resolve()),
                ),
              ),
          );
        } catch {
          // Same stub tolerance as the settle evaluate above.
        }
      }
      if (captured === undefined)
        throw new Error("screenshot produced no frame");
      const stamped = await stampedFrame(captured, options, name);
      await writeFile(file, stamped);
      const size = readPngSize(stamped);
      const entry = baseEntry({
        name,
        fullPage,
        file,
        width: size.width,
        height: size.height,
        bytes: stamped.byteLength,
        sha256: sha256Hex(stamped),
        capturedAt,
      });
      entries.push(entry);
      // The exam never breaks the capture: examineScreen records
      // its own failures and returns null for unexamined screens.
      if (options.examiner) {
        await options.examiner.examineScreen(page, entry);
      }
      return entry;
    },
  };
}
