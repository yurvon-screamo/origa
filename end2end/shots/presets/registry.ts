/**
 * The known data states of a capture.
 *
 * Kept apart from the preset implementations: the catalog and the CLI
 * read the ids, the Playwright side owns the behaviour. A typo in an id
 * is a compile error here and a runtime error in the preset map.
 */
export const PRESET_IDS = [
  "acquaintance-hand",
  "counter-due",
  "counters-lesson",
  "due-card-forms",
  "due-corpus",
  "due-examples",
  "studied-today-examples",
  "due-grammar-quiz",
  "due-hard-words",
  "due-words",
  "fresh",
  "grammar-practice",
  "onboarded",
  "counter-scoring",
  "onboarded-history",
  "irodori-nyuumon",
  "onboarding-summary",
  "onboarding-start",
  "phrase-listen",
  "phrase-dash-run",
  "with-word",
] as const;

export type PresetId = (typeof PRESET_IDS)[number];

/**
 * Presets whose path selects the N4 corpus through
 * `completeOnboardingToScoring(level: "N4")` (`presets/onboarded.ts`):
 * `onboarded` itself, the presets calling it (`due-corpus`,
 * `onboarded-history`), the ones reaching it via `seedDueVocabulary`
 * (`due-words`, `due-hard-words`), `phrase-listen` via `dueWords`
 * (which seeds through `seedDueVocabulary`), and
 * `onboarding-summary`, which stops at the summary step
 * (`stopAtSummary`) before the import runs.
 *
 * The class matters only for the debug-WASM capture warning
 * (origa#2808): the N4 import can hang for over an hour in a debug
 * build, so a build-mode capture selecting one of these presets warns
 * before the build and names the release-dist recipe. A new preset
 * that runs the N4 import joins this list in the same commit; a test
 * in `preflight.test.ts` re-derives the class from the call graph of
 * the preset sources and fails on drift.
 */
export const N4_PRESET_IDS = [
  "onboarded",
  "due-corpus",
  "due-words",
  "due-hard-words",
  "onboarded-history",
  "onboarding-summary",
  "phrase-listen",
] as const satisfies readonly PresetId[];
