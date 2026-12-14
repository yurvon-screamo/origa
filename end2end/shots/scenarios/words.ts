import { descriptors } from "../inventory.generated.ts";
import type { ShotScenario } from "../scenario.ts";
import { gotoWordsWithCard } from "../words-route.ts";

/**
 * The words screen (vocabulary list) with a card in it.
 *
 * The header of this screen (title + tab strip + add button) is the
 * narrow-viewport regression surface: the capture pair proves the title
 * and the tabs stay a deliberate grid (title row, full-width tab strip)
 * instead of an accidental wrap. The `with-word` preset seeds one card,
 * so the pair also proves the filled list — the empty state is the
 * `lists-empty` scenario's screen.
 */
export const wordsScenario: ShotScenario = {
  ...descriptors.words,
  async run({ page }, sink) {
    // A visible first card proves the list is non-empty: no card, no proof.
    await gotoWordsWithCard(page);
    await sink.shot("words", { marker: "words-page" });
    await sink.shot("words-full", { fullPage: true, marker: "words-page" });
  },
};
