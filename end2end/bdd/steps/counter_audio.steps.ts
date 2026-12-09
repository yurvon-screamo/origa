import { expect, type Page } from "@playwright/test";
import { Given, Then } from "../fixtures";
import { CDN_CACHE_NAME, PRECACHE_MARKER } from "../../helpers/cache_contract";

/// uwuwu#1038: contract keys for every 本 reading, the same literals as in
/// counters.rs and scripts/tests/test_counter_audio_key.py. Not a
/// TypeScript reimplementation of the derivation — a swapped argument at
/// either call site mints a key absent from this table.
const COUNTER_BINDING_CLIPS: Record<string, string> = {
  いっぽん: "counters/audio/0000000000A1A7DK2DEYD7YTTS.opus",
  にほん: "counters/audio/0000000000NY2JAECSZRTJVTTS.opus",
  さんぼん: "counters/audio/0000000000F9CGKPQQW7HY5TTS.opus",
  よんほん: "counters/audio/00000000000STMZ151TX2YNTTS.opus",
  ごほん: "counters/audio/0000000000YHC19TEY472HQTTS.opus",
  ろっぽん: "counters/audio/000000000001F4RDXDG41VRTTS.opus",
  ななほん: "counters/audio/00000000005ZCZSM7T13B1DTTS.opus",
  はっぽん: "counters/audio/0000000000DYC6GMNVNGAJ5TTS.opus",
  きゅうほん: "counters/audio/0000000000KVQMQSJXMF6GATTS.opus",
  じゅっぽん: "counters/audio/0000000000TFT01DY9R5GZCTTS.opus",
  なんぼん: "counters/audio/0000000000DKHYW7M3E6RG9TTS.opus",
};

async function shownClip(page: Page): Promise<string> {
  const reading = (
    (await page.getByTestId("counter-binding-answer-reading").textContent()) ??
    ""
  ).trim();
  const clip = COUNTER_BINDING_CLIPS[reading];
  expect(clip, `unexpected counter answer reading: ${reading}`).toBeDefined();
  return clip;
}

/// uwuwu#1038: isolate the reveal and replay CDN requests by construction
/// rather than by timing. The 404 route makes each consumer fetch on its
/// own, the reload clears the in-memory blob-URL cache, the
/// precache-complete marker closes the precache window, and the Cache API
/// cleanup removes any clip cached by the first load. The URL is visible
/// before any response: no clip in the CI corpus and no wasm fixture
/// registry is needed.
Given(
  "журнал запросов озвучки связки включён",
  async ({ page, cdnRequestLog }) => {
    await page.route("**/counters/audio/*.opus", (route) =>
      route.fulfill({ status: 404, body: "" }),
    );
    // The callback is serialized into the page: module constants must be
    // passed as an argument, not closed over.
    await page.evaluate(
      async ({ cacheName, marker }) => {
        const cache = await caches.open(cacheName);
        for (const request of await cache.keys()) {
          if (request.url.endsWith(marker)) {
            await cache.delete(request);
          }
        }
      },
      { cacheName: CDN_CACHE_NAME, marker: PRECACHE_MARKER },
    );
    await page.reload({ waitUntil: "domcontentloaded" });
    await page
      .getByTestId("counter-bindings-card")
      .waitFor({ timeout: 30_000 });
    await page
      .getByTestId("counter-binding-front")
      .waitFor({ timeout: 10_000 });
    await expect
      .poll(
        () =>
          page.evaluate(
            async ({ cacheName, marker }) => {
              const cache = await caches.open(cacheName);
              const keys = await cache.keys();
              return keys.some((r) => r.url.endsWith(marker));
            },
            { cacheName: CDN_CACHE_NAME, marker: PRECACHE_MARKER },
          ),
        { timeout: 30_000, intervals: [500] },
      )
      .toBe(true);
    // Precache of the first load may have filled the Cache API before the
    // 404 route was installed. Drop those entries explicitly: timing of
    // the reload must not decide whether playback goes to the network.
    await page.evaluate(
      async ({ cacheName }) => {
        const cache = await caches.open(cacheName);
        for (const request of await cache.keys()) {
          if (request.url.includes("/counters/audio/")) {
            await cache.delete(request);
          }
        }
      },
      { cacheName: CDN_CACHE_NAME },
    );
    cdnRequestLog.length = 0;
    page.on("request", (request) => cdnRequestLog.push(request.url()));
  },
);

/// uwuwu#1038: acceptance pin for the reveal call site
/// (counter_bindings_session.rs:215).
Then(
  "раскрытие связки запросило клип по ключу контракта",
  async ({ page, cdnRequestLog }) => {
    const clip = await shownClip(page);
    await expect
      .poll(() => cdnRequestLog.some((url) => url.endsWith(clip)), {
        timeout: 10_000,
        intervals: [250],
      })
      .toBe(true);
  },
);

/// uwuwu#1038: acceptance pin for the replay button
/// (counter_bindings_session.rs:262). waitForRequest is armed BEFORE the
/// click — synchronising on the request itself, not on a "nothing
/// happened" timer. The 404 route guarantees the second playback also
/// reaches the network.
Then("повтор озвучки запросил клип по ключу контракта", async ({ page }) => {
  const clip = await shownClip(page);
  const request = page.waitForRequest(
    (candidate) => candidate.url().includes("/counters/audio/"),
    { timeout: 10_000 },
  );
  await page.getByTestId("counter-binding-audio-btn").click();
  const requested = (await request).url();
  expect(
    requested.endsWith(clip),
    `requested ${requested}, expected ${clip}`,
  ).toBe(true);
});
