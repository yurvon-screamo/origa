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
