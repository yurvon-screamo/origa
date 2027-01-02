/**
 * Reading the CDN dictionaries from a capture page: the furigana lines
 * of one word and the kanji dictionary.
 *
 * Only the lines that leave the page matter: the whole furigana file is
 * twelve megabytes, and shipping it through the driver stalled the
 * capture. The local CDN is tried first, the production origin second;
 * both unreachable is a loud error, never a silent empty dictionary.
 */

import type { Page } from "@playwright/test";

import { LOCAL_CDN_PORT } from "./config.ts";

export interface KanjiDictEntry {
  kanji: string;
  description_ru?: string[];
}

const CDN_BASES = [
  `http://localhost:${LOCAL_CDN_PORT}`,
  "https://s3.origa.jp",
] as const;

let kanjiDict: KanjiDictEntry[] | null = null;

/**
 * The furigana dictionary lines of one word, `word|reading|segments`, from
 * the CDN the page reads.
 */
export async function loadFuriganaLines(
  page: Page,
  word: string,
): Promise<string> {
  const prefix = `${word}|`;
  for (const base of CDN_BASES) {
    const lines = await page.evaluate(
      async ({ url, prefix }) => {
        try {
          const res = await fetch(url);
          if (!res.ok) return null;
          const text = (await res.text()).replace(/^\uFEFF/, "");
          return text
            .split("\n")
            .filter((line) => line.startsWith(prefix))
            .join("\n");
        } catch {
          return null;
        }
      },
      { url: `${base}/dictionaries/JmdictFurigana.txt`, prefix },
    );
    if (lines !== null) return lines;
  }
  throw new Error("the furigana dictionary is not reachable from the page");
}

export async function loadKanjiDict(page: Page): Promise<KanjiDictEntry[]> {
  if (kanjiDict) return kanjiDict;
  for (const base of CDN_BASES) {
    const entries = await page.evaluate(async (url) => {
      try {
        const res = await fetch(url);
        if (!res.ok) return null;
        return (await res.json()).kanji as KanjiDictEntry[];
      } catch {
        return null;
      }
    }, `${base}/dictionary/kanji.json`);
    if (entries) {
      kanjiDict = entries;
      return entries;
    }
  }
  throw new Error("the kanji dictionary is not reachable from the page");
}
