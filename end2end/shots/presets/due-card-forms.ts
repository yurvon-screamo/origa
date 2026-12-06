import type { PresetContext } from "./index.ts";
import { seedGrammarWordProfile } from "./grammar-word-profile.ts";

/**
 * A profile with one due known verb and one known (not due) grammar rule.
 *
 * The review body is the single due vocabulary card, and its view is the
 * lesson randomizer's draw over the late-stage formats: Normal,
 * AudioRecall, Reversed and GrammarMutated (the rule is known, so the
 * mutation pool is not empty). The scenario pins a seed, so the draw is
 * the same on desktop and mobile.
 */
export async function dueCardForms(context: PresetContext): Promise<void> {
  await seedGrammarWordProfile(context, "word");
}
