import { descriptors } from "../inventory.generated.ts";
import type { ShotScenario } from "../scenario.ts";
import {
  clearVocabularyCache,
  stallVocabulary,
} from "../../helpers/vocabulary_stall.ts";
import { gotoWordsWithCard } from "../words-route.ts";
import { waitForFontsReady } from "../../helpers/wait.ts";

/**
 * The recovery banner of a partial startup failure (uwuwu#3080): the
 * word dictionary stalled past the idle timeout, the app opened on what
 * loaded, and the deferred recovery is pending.
 *
 * The banner is the same in the waiting state and after the plan is
 * exhausted (the Retry button stays active in both), so one frame per
 * viewport documents it. The card below shows the "?" translation of
 * the incident.
 */
export const recoveryBannerScenario: ShotScenario = {
  ...descriptors["recovery-banner"],
  async run({ page }, sink) {
    await gotoWordsWithCard(page);
    await clearVocabularyCache(page);
    await stallVocabulary(page, 90);
    await page.reload({ waitUntil: "domcontentloaded" });
    const banner = page.getByTestId("recovery-banner");
    await banner.waitFor({ state: "visible", timeout: 150_000 });
    // The stall outlives the first retry (the failed boot and the retry
    // take about 60 s together): the first pause of the plan is 5 s — too
    // short to frame — while the banner's second appearance lasts 15 s.
    // The third retry loads the dictionary and clears the banner.
    await banner.waitFor({ state: "hidden", timeout: 150_000 });
    await banner.waitFor({ state: "visible", timeout: 150_000 });
    await page
      .getByTestId("words-card-item")
      .first()
      .waitFor({ state: "visible" });
    await waitForFontsReady(page);
    await sink.shot("recovery-banner-waiting", { marker: "recovery-banner" });
  },
};
