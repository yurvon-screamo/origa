import type { PresetContext } from "./index.ts";
import { seedGrammarWordProfile } from "./grammar-word-profile.ts";

/**
 * A profile with one due grammar rule and one known (not due) verb.
 *
 * The review body is the grammar card alone, so its view is the
 * 50/50 draw of the generator: GrammarQuiz or Normal. The quiz needs a
 * known verb of an applicable part of speech for its base word — the
 * verb is known but pushed out of the hand, so it only feeds the quiz.
 */
export async function dueGrammarQuiz(context: PresetContext): Promise<void> {
  await seedGrammarWordProfile(context, "grammar");
}
