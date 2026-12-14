#!/usr/bin/env node
/**
 * Generates the static canary fixtures of the registry examiner.
 *
 * The mutations are the canvas equivalents of the live canary CSS
 * injections (`screenshots-spec/exam-canary.spec.ts`): skewed
 * semi-transparent text bands over the content (text-overlap) and a
 * fully whitened screen (broken-state), drawn on the committed home
 * frame. The clean control is the source frame copied verbatim.
 *
 * Determinism: the source PNG is read from the committed documentation
 * frame; its sha256 is recorded in the fixture manifest. Re-run only when the source
 * frame changes, and re-check the flags afterwards (the exam must
 * still catch every mutation twice).
 *
 *   node shots/examiner/canary-fixtures/generate.ts   (from end2end/)
 */
import { chromium } from "playwright";
import { mkdir, readFile, writeFile } from "node:fs/promises";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { readPngSize, sha256Hex } from "../../manifest.ts";
import { documentationDir, frameImagePath } from "../../frames.ts";

const here = dirname(fileURLToPath(import.meta.url));
const repoRoot = join(here, "../../../..");
const docDir = documentationDir(repoRoot);

const SOURCE = {
  scenario: "home",
  screen: "home",
  viewport: "desktop",
  locale: "ru-RU",
  route: "/home",
} as const;
const sourceName = `${SOURCE.scenario}--${SOURCE.screen}--${SOURCE.viewport}--${SOURCE.locale}.png`;

interface Mutation {
  readonly id: "clean" | "overlap" | "broken";
  readonly file: string;
  readonly expectQuestion: string | null;
}

const MUTATIONS: readonly Mutation[] = [
  {
    id: "clean",
    file: "clean--home--desktop--ru-RU.png",
    expectQuestion: null,
  },
  {
    id: "overlap",
    file: "overlap--home--desktop--ru-RU.png",
    expectQuestion: "text-overlap",
  },
  {
    id: "broken",
    file: "broken--home--desktop--ru-RU.png",
    expectQuestion: "broken-state",
  },
];

async function main(): Promise<number> {
  const sourcePath = frameImagePath(SOURCE, docDir);
  const sourceBytes = await readFile(sourcePath);
  const sourceSha256 = sha256Hex(sourceBytes);
  // Tripwire (pre-#1844 the JSON registrysha pinned the source frame):
  // regenerating from a changed source must be a conscious act — update
  // the pin only after re-checking that the exam still flags every
  // mutation twice (see the header comment).
  const EXPECTED_SOURCE_SHA256 =
    "2fbbe2a8c3cbc4d2d44bab161069ab28cc129639b496d57627c67b4304f0083a";
  if (sourceSha256 !== EXPECTED_SOURCE_SHA256) {
    throw new Error(
      `source pin mismatch for ${sourceName}: expected ${EXPECTED_SOURCE_SHA256.slice(0, 8)}, frame ${sourceSha256.slice(0, 8)} — refusing to generate; if the home frame legitimately changed, re-check the canary flags and update the pin`,
    );
  }
  const size = readPngSize(sourceBytes);
  const dataUrl = `data:image/png;base64,${sourceBytes.toString("base64")}`;

  const browser = await chromium.launch();
  try {
    await mkdir(here, { recursive: true });
    const fixtures = [];
    for (const mutation of MUTATIONS) {
      let bytes: Buffer;
      if (mutation.id === "clean") {
        bytes = sourceBytes;
      } else {
        const page = await browser.newPage({
          viewport: { width: size.width, height: size.height },
        });
        bytes = Buffer.from(
          await page.evaluate(
            async ({ src, id }: { src: string; id: string }) => {
              const img = new Image();
              await new Promise<void>((resolve, reject) => {
                img.onload = () => resolve();
                img.onerror = () =>
                  reject(new Error("source image failed to load"));
                img.src = src;
              });
              const canvas = document.createElement("canvas");
              canvas.width = img.naturalWidth;
              canvas.height = img.naturalHeight;
              const ctx = canvas.getContext("2d");
              if (!ctx) throw new Error("no 2d context");
              ctx.drawImage(img, 0, 0);
              if (id === "broken") {
                // The live canary's whitened screen, redrawn on canvas.
                ctx.fillStyle = "#ffffff";
                ctx.fillRect(0, 0, canvas.width, canvas.height);
              } else {
                // The live canary bands: two skewed text stripes
                // straight over the content.
                ctx.save();
                ctx.fillStyle = "rgba(61, 69, 82, 0.85)";
                ctx.font = "30px sans-serif";
                ctx.textAlign = "center";
                ctx.translate(canvas.width / 2, canvas.height * 0.3);
                ctx.transform(1, -0.105, 0, 1, 0, 0);
                ctx.fillText("НАЛОЖЕНИЕ ТЕКСТА НА КОНТЕНТ", 0, 0);
                ctx.restore();
                ctx.save();
                ctx.fillStyle = "rgba(61, 69, 82, 0.85)";
                ctx.font = "22px sans-serif";
                ctx.textAlign = "center";
                ctx.translate(canvas.width / 2, canvas.height * 0.72);
                ctx.transform(1, 0.07, 0, 1, 0, 0);
                ctx.fillText("НАЛОЖЕНИЕ ТЕКСТА НА КОНТЕНТ", 0, 0);
                ctx.restore();
              }
              return canvas.toDataURL("image/png").split(",")[1];
            },
            { src: dataUrl, id: mutation.id },
          ),
          "base64",
        );
        await page.close();
      }
      await writeFile(join(here, mutation.file), bytes);
      fixtures.push({
        id: mutation.id,
        file: mutation.file,
        fileSha256: sha256Hex(bytes),
        sourceSha256,
        scenario: SOURCE.scenario,
        screen: SOURCE.screen,
        viewport: SOURCE.viewport,
        locale: SOURCE.locale,
        route: SOURCE.route,
        expectQuestion: mutation.expectQuestion,
        width: size.width,
        height: size.height,
      });
      console.log(
        `  ${mutation.id}: ${mutation.file} sha256=${sha256Hex(bytes).slice(0, 8)}`,
      );
    }
    await writeFile(
      join(here, "manifest.json"),
      `${JSON.stringify({ version: 1, fixtures }, null, 2)}\n`,
      "utf-8",
    );
    console.log(
      `manifest.json: ${fixtures.length} fixtures, source ${sourceName} (${sourceSha256.slice(0, 8)})`,
    );
    return 0;
  } finally {
    await browser.close();
  }
}

process.exitCode = await main().catch((error: unknown) => {
  console.error(error instanceof Error ? error.message : String(error));
  return 1;
});
