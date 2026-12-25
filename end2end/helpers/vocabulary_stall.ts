import type { Page } from "@playwright/test";

import { CDN_CACHE_NAME } from "./cache_contract.ts";

/**
 * Partial startup failure of the word dictionary (uwuwu#3080): the app
 * opens on what loaded, and the deferred recovery retries the missing
 * part. Shared by the BDD scenario and the screenshot scenario.
 */

/** Every startup source of the word dictionary as URL fragments: the
 * CDN rkyv blob and the JSON chunks (both keyed in origa-cdn-v1). A
 * partial wipe or a partial stall leaves a live layer and silently
 * green-tests the scenario. */
const VOCABULARY_URL_PARTS = [
  "/dictionary/vocabulary.rkyv",
  "/dictionary/chunk_",
];
/** The parsed rkyv store is a Cache API store of its own, not a URL. */
const VOCABULARY_RKYV_STORE = "origa-vocabulary-rkyv-v1";

const STALL_PATTERNS = [
  "**/dictionary/vocabulary.rkyv",
  "**/dictionary/chunk_*.json",
];

/** Removes every cached copy of the word dictionary, so the next boot
 * has to fetch it. */
export async function clearVocabularyCache(page: Page): Promise<void> {
  await page.evaluate(
    ([parts, rkyvStore, cacheName]) => {
      return (async () => {
        const keys = await caches.keys();
        for (const key of keys) {
          if (key === rkyvStore) {
            await caches.delete(key);
            continue;
          }
          if (key !== cacheName) continue;
          const cache = await caches.open(key);
          const requests = await cache.keys();
          for (const request of requests) {
            if (parts.some((part) => request.url.includes(part))) {
              await cache.delete(request);
            }
          }
        }
      })();
    },
    [VOCABULARY_URL_PARTS, VOCABULARY_RKYV_STORE, CDN_CACHE_NAME] as const,
  );
}

/** Holds every word-dictionary request that starts within `seconds`
 * without an answer, so the app's idle watchdog fails the load. Once
 * the window closes the route lets the recovery retry through. */
export async function stallVocabulary(
  page: Page,
  seconds: number,
): Promise<void> {
  const stalledUntil = Date.now() + seconds * 1000;
  for (const pattern of STALL_PATTERNS) {
    await page.context().route(pattern, async (route) => {
      if (Date.now() >= stalledUntil) {
        await route.continue();
        return;
      }
      await new Promise((resolve) => setTimeout(resolve, seconds * 1000));
      await route.abort().catch(() => undefined);
    });
  }
}
