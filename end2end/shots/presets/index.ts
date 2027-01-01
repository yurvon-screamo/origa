import type { Page } from "@playwright/test";

import { acquaintanceHand } from "./acquaintance-hand.ts";
import { counterScoring } from "./counter-scoring.ts";
import { counterDue } from "./counter-due.ts";
import { countersLesson } from "./counters-lesson.ts";
import { dueCardForms } from "./due-card-forms.ts";
import { dueCorpus } from "./due-corpus.ts";
import { dueExamples } from "./due-examples.ts";
import { studiedTodayExamples } from "./studied-today-examples.ts";
import { dueGrammarQuiz } from "./due-grammar-quiz.ts";
import { dueHardWords } from "./due-hard-words.ts";
import { dueWords } from "./due-words.ts";
import { fresh } from "./fresh.ts";
import { grammarPractice } from "./grammar-practice.ts";
import { irodoriNyuumon } from "./irodori-nyuumon.ts";
import { onboarded } from "./onboarded.ts";
import { onboardedHistory } from "./onboarded-history.ts";
import { onboardingStart } from "./onboarding-start.ts";
import { onboardingSummary } from "./onboarding-summary.ts";
import { phraseDashRun } from "./phrase-dash-run.ts";
import { phraseListen } from "./phrase-listen.ts";
import type { PresetId } from "./registry.ts";
import { withWord } from "./with-word.ts";

/** What a preset works with. */
export interface PresetContext {
  page: Page;
  baseURL: string;
}

/**
 * A preset prepares the app state a scenario expects.
 *
 * The set is open: a new state is a new function, not a new variant of a
 * closed union — the onboarding flows of the existing specs differ enough
 * (a plain skip, an import with a single app, a seeded corpus) that a
 * closed type would grow a case per pull request.
 */
export type Preset = (context: PresetContext) => Promise<void>;

export const presets: Record<PresetId, Preset> = {
  fresh,
  "grammar-practice": grammarPractice,
  "acquaintance-hand": acquaintanceHand,
  "counter-due": counterDue,
  "counters-lesson": countersLesson,
  "due-card-forms": dueCardForms,
  "due-corpus": dueCorpus,
  "due-examples": dueExamples,
  "studied-today-examples": studiedTodayExamples,
  "due-grammar-quiz": dueGrammarQuiz,
  "due-hard-words": dueHardWords,
  "due-words": dueWords,
  onboarded,
  "counter-scoring": counterScoring,
  "onboarded-history": onboardedHistory,
  "irodori-nyuumon": irodoriNyuumon,
  "onboarding-summary": onboardingSummary,
  "onboarding-start": onboardingStart,
  "phrase-dash-run": phraseDashRun,
  "phrase-listen": phraseListen,
  "with-word": withWord,
};
