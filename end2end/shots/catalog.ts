import type { LessonPin } from "./pin.ts";
import type { PresetId } from "./presets/registry.ts";

/**
 * Everything about a screen except HOW to reach it.
 *
 * The catalog holds the metadata only, so the CLI can list the screens
 * without loading the browser-side modules. The implementations in
 * `shots/scenarios/` spread these descriptors and add the `run` step —
 * one source of truth for the metadata.
 */
export interface ScenarioDescriptor {
  /** Stable identifier — the registry key and the CLI argument. */
  id: string;
  /** Human title (Russian) for the registry and the reports. */
  title: string;
  /** Route the screen belongs to. */
  route: string;
  locale: "ru-RU" | "en-US";
  /** Alternative build to capture (a before/after pair on another port). */
  baseURL?: string;
  /** Data state the screen is shown in. */
  preset: PresetId;
  /** "none" captures the public login screen without a session. */
  auth?: "session" | "none";
  /** "required" leaves the first-run download consent visible. */
  consent?: "preapproved" | "required";
  /**
   * Orders a fixed hand: the scenario opens `/lesson?seed=<n>` and its
   * walk must meet `expect` or fail as a drift.
   */
  lessonSeed?: LessonPin;
}

export const descriptors: Record<string, ScenarioDescriptor> = {
  home: {
    id: "home",
    title: "Главный экран",
    route: "/home",
    locale: "ru-RU",
    preset: "fresh",
  },
  words: {
    id: "words",
    title: "Экран «Слова»",
    route: "/words",
    locale: "ru-RU",
    preset: "with-word",
  },
  "word-examples": {
    id: "word-examples",
    title: "Слово с примерами",
    route: "/words/:word",
    locale: "ru-RU",
    preset: "onboarded",
  },
  "words-grid": {
    id: "words-grid",
    title: "Экран «Слова»: сетка карточек",
    route: "/words",
    locale: "ru-RU",
    preset: "with-word",
  },
  "lesson-acquaintance-grammar": {
    id: "lesson-acquaintance-grammar",
    title: "Урок: ответ знакомства (грамматика)",
    route: "/lesson",
    locale: "ru-RU",
    preset: "acquaintance-hand",
  },
  "lesson-acquaintance-kanji": {
    id: "lesson-acquaintance-kanji",
    title: "Урок: слайд знакомства (кандзи)",
    route: "/lesson",
    locale: "ru-RU",
    preset: "acquaintance-hand",
  },
  "lesson-acquaintance-word": {
    id: "lesson-acquaintance-word",
    title: "Урок: слово знакомства — кнопка озвучки в карточке",
    route: "/lesson",
    locale: "ru-RU",
    preset: "acquaintance-hand",
  },
  "lesson-acquaintance-word-reading": {
    id: "lesson-acquaintance-word-reading",
    title:
      "Урок: чтение слова знакомства — вопросная сторона и пример совпадают (敵)",
    route: "/lesson",
    locale: "ru-RU",
    preset: "acquaintance-hand",
  },
  "lesson-acquaintance-long-translations": {
    id: "lesson-acquaintance-long-translations",
    title: "Урок: знакомство — длинный список переводов потоком",
    route: "/lesson",
    locale: "ru-RU",
    preset: "acquaintance-hand",
  },
  "lesson-example": {
    id: "lesson-example",
    title: "Урок: знакомство и ответ",
    route: "/lesson",
    locale: "ru-RU",
    preset: "with-word",
  },
  "lesson-example-recall": {
    id: "lesson-example-recall",
    title: "Урок: карта-пример",
    route: "/lesson",
    locale: "ru-RU",
    preset: "due-examples",
    lessonSeed: {
      seed: 1,
      expect: { kind: "example", withinCards: 3, atCard: 1 },
      note: "the due-examples hand is example-only; card 1 is the example recall screen and the first card captures the chunk single-flight fix",
    },
  },
  "lesson-reading-quiz": {
    id: "lesson-reading-quiz",
    title: "Урок: квиз чтений кандзи",
    route: "/lesson",
    locale: "ru-RU",
    preset: "due-corpus",
    lessonSeed: {
      seed: 5,
      expect: { kind: "quiz", withinCards: 10 },
      note: "the lenient reading quiz and the writing card must share one walk",
    },
  },
  "lesson-yesno-result": {
    id: "lesson-yesno-result",
    title: "Урок: результат да/нет-квиза и разворот карточки",
    route: "/lesson",
    locale: "ru-RU",
    preset: "due-corpus",
    lessonSeed: {
      seed: 3,
      expect: { kind: "yesno", withinCards: 10 },
      note: "the kanji hand deals a random view mix; this seed puts yesno and the single-select quiz ahead of the writing card, so both result frames land",
    },
  },
  "counter-scoring": {
    id: "counter-scoring",
    title: "Карточка счётчика в разметке",
    route: "/onboarding",
    locale: "ru-RU",
    preset: "counter-scoring",
  },
  "counters-detail": {
    id: "counters-detail",
    title: "Детальная карточка счётного суффикса",
    route: "/counters/:id",
    locale: "ru-RU",
    preset: "counter-due",
  },
  "onboarding-import-progress": {
    id: "onboarding-import-progress",
    title: "Онбординг: прогресс импорта корпуса",
    route: "/onboarding",
    locale: "ru-RU",
    preset: "onboarding-summary",
  },
  "home-due-counter": {
    id: "home-due-counter",
    title: "Счётчик просроченных карточек",
    route: "/home",
    locale: "ru-RU",
    preset: "onboarded",
  },
  "home-accuracy-chart": {
    id: "home-accuracy-chart",
    title: "График точности за месяц",
    route: "/home",
    locale: "ru-RU",
    preset: "onboarded-history",
  },
  "feedback-form": {
    id: "feedback-form",
    title: "Форма обратной связи в уроке",
    route: "/lesson",
    locale: "ru-RU",
    preset: "due-corpus",
  },
  "token-popup": {
    id: "token-popup",
    title: "Поповер токена с кнопкой жалобы",
    route: "/phrases",
    locale: "ru-RU",
    preset: "onboarded",
  },
  "token-popup-add": {
    id: "token-popup-add",
    title: "Поповер токена: кнопка «+ В колоду»",
    route: "/words/:word",
    locale: "ru-RU",
    preset: "onboarded",
  },
  "jft-card": {
    id: "jft-card",
    title: "Карточка готовности JFT-Basic",
    route: "/home",
    locale: "ru-RU",
    preset: "irodori-nyuumon",
  },
  "home-jlpt-details": {
    id: "home-jlpt-details",
    title: "JLPT-карточка: раскрытая матрица категорий",
    route: "/home",
    locale: "ru-RU",
    preset: "onboarded",
  },
  "lesson-counter-pack": {
    id: "lesson-counter-pack",
    title: "Пачка связок счётного суффикса в уроке",
    route: "/lesson",
    locale: "ru-RU",
    preset: "counter-due",
  },
  "counters-lesson": {
    id: "counters-lesson",
    title: "Четыре счётчика одного урока: долг, бар, итог, «сегодня»",
    route: "/home",
    locale: "ru-RU",
    preset: "counters-lesson",
  },
  "lesson-unification": {
    id: "lesson-unification",
    title: "Единый урок: знакомство, тренировка, тело",
    route: "/lesson",
    locale: "ru-RU",
    preset: "acquaintance-hand",
  },
  "kanji-writing-practice": {
    id: "kanji-writing-practice",
    title: "Практика письма кандзи",
    route: "/kanji/:id",
    locale: "ru-RU",
    preset: "acquaintance-hand",
  },
  "lesson-review-body": {
    id: "lesson-review-body",
    title: "Тело повторения урока (due-профиль)",
    route: "/lesson",
    locale: "ru-RU",
    preset: "due-hard-words",
    lessonSeed: {
      seed: 12,
      expect: { kind: "yesno", withinCards: 10 },
      note: "yesno is ~2–5% of the hand cards; a reroll budget could not pair the viewports",
    },
  },
  "grammar-page": {
    id: "grammar-page",
    title: "Страница грамматики",
    route: "/grammar",
    locale: "ru-RU",
    preset: "acquaintance-hand",
  },
  "phrase-dash-run": {
    id: "phrase-dash-run",
    title: "Карточка фразы с прод-тире (#914)",
    route: "/phrases",
    locale: "ru-RU",
    preset: "phrase-dash-run",
    lessonSeed: {
      seed: 1,
      expect: { kind: "normal", withinCards: 3 },
      note: "the phrase front is the Normal view of the phrase card (15%); the seed orders it instead of the old attempts loop",
    },
  },
  profile: {
    id: "profile",
    title: "Экран профиля",
    route: "/profile",
    locale: "ru-RU",
    preset: "onboarded",
  },
  "grammar-detail": {
    id: "grammar-detail",
    title: "Деталь грамматики: вкладки, практика, удаление",
    route: "/grammar/:id",
    locale: "ru-RU",
    preset: "grammar-practice",
  },
  "words-add": {
    id: "words-add",
    title: "Мастер добавления слов: ввод и превью",
    route: "/words",
    locale: "ru-RU",
    preset: "with-word",
  },
  login: {
    id: "login",
    title: "Публичный экран входа",
    route: "/login",
    locale: "ru-RU",
    preset: "fresh",
    auth: "none",
  },
  consent: {
    id: "consent",
    title: "Согласие на загрузку ресурсов",
    route: "/",
    locale: "ru-RU",
    preset: "fresh",
    consent: "required",
  },
  examples: {
    id: "examples",
    title: "Экран примеров",
    route: "/examples",
    locale: "ru-RU",
    preset: "due-examples",
  },
  counters: {
    id: "counters",
    title: "Список счётных суффиксов и дровер добавления",
    route: "/counters",
    locale: "ru-RU",
    preset: "counter-due",
  },
  kanji: {
    id: "kanji",
    title: "Список кандзи и дровер добавления",
    route: "/kanji",
    locale: "ru-RU",
    preset: "acquaintance-hand",
  },
  sets: {
    id: "sets",
    title: "Сеты: фильтры и предпросмотр импорта",
    route: "/sets",
    locale: "ru-RU",
    preset: "onboarded",
  },
  "lesson-empty": {
    id: "lesson-empty",
    title: "Пустое состояние урока",
    route: "/lesson",
    locale: "ru-RU",
    preset: "fresh",
  },
  "lists-empty": {
    id: "lists-empty",
    title: "Пустое состояние списка слов",
    route: "/words",
    locale: "ru-RU",
    preset: "fresh",
  },
  "onboarding-steps": {
    id: "onboarding-steps",
    title: "Шаги онбординга: intro → load → JLPT → apps → summary",
    route: "/onboarding",
    locale: "ru-RU",
    preset: "onboarding-start",
  },
  "acquaintance-counter-slide": {
    id: "acquaintance-counter-slide",
    title: "Рука знакомства: слайд счётного суффикса и ответ",
    route: "/lesson",
    locale: "ru-RU",
    preset: "acquaintance-hand",
  },
  "lesson-example-audio": {
    id: "lesson-example-audio",
    title: "Урок: пример с кнопкой озвучки",
    route: "/lesson",
    locale: "ru-RU",
    preset: "due-examples",
    lessonSeed: {
      seed: 2,
      expect: { kind: "example", withinCards: 3 },
      note: "due-examples holds exactly three example cards; the seed puts the audio mode on a card that is not the first one (the first may come up unavailable, #2104)",
    },
  },
  "lesson-phrase-listen": {
    id: "lesson-phrase-listen",
    title: "Урок: фраза на слух",
    route: "/lesson",
    locale: "ru-RU",
    preset: "phrase-listen",
    lessonSeed: {
      seed: 1,
      expect: { kind: "phrase-listen", withinCards: 30, atCard: 15 },
      note: "the seeded pair is the only phrase hand; the listen view is dealt on card 15 on both profiles (measured, uwuwu#2005)",
    },
  },
  "lesson-audio-recall": {
    id: "lesson-audio-recall",
    title: "Урок: аудио-вспоминание",
    route: "/lesson",
    locale: "ru-RU",
    preset: "due-words",
    lessonSeed: {
      seed: 1,
      expect: { kind: "audio-recall", withinCards: 10 },
      note: "audio recall is one of the late-stage vocabulary views; the seed fixes which card carries it",
    },
  },
  "lesson-quiz-multi": {
    id: "lesson-quiz-multi",
    title: "Урок: квиз с несколькими ответами",
    route: "/lesson",
    locale: "ru-RU",
    preset: "due-corpus",
    lessonSeed: {
      seed: 4,
      expect: { kind: "quiz", withinCards: 10 },
      note: "the multi-choice quiz is the kanji reading quiz (a fifth of the hand); the seed orders it ahead of the writing card",
    },
  },
  "lesson-card-reversed": {
    id: "lesson-card-reversed",
    title: "Урок: обратная сторона карточки (Reversed)",
    route: "/lesson",
    locale: "ru-RU",
    preset: "due-card-forms",
    lessonSeed: {
      seed: 3,
      expect: { kind: "normal", withinCards: 1, atCard: 1 },
      note: "the due-card-forms hand is one known verb; seed 3 deals the Reversed view on card 1 — a translation prompt with no CJK (Reversed and GrammarMutated share the normal marker)",
    },
  },
  "lesson-grammar-mutated": {
    id: "lesson-grammar-mutated",
    title: "Урок: мутированное слово по правилу (GrammarMutated)",
    route: "/lesson",
    locale: "ru-RU",
    preset: "due-card-forms",
    lessonSeed: {
      seed: 1,
      expect: { kind: "normal", withinCards: 1, atCard: 1 },
      note: "the due-card-forms hand is the verb and the ～ます rule; seed 1 deals the inflected prompt and its rule disclosure on card 1 (the disclosure, not the shared normal marker, discriminates from Reversed)",
    },
  },
  "lesson-grammar-quiz": {
    id: "lesson-grammar-quiz",
    title: "Урок: квиз по грамматике (GrammarQuiz)",
    route: "/lesson",
    locale: "ru-RU",
    preset: "due-grammar-quiz",
    lessonSeed: {
      seed: 2,
      expect: { kind: "grammar-quiz", withinCards: 1, atCard: 1 },
      note: "seed 2 deals the GrammarQuiz view on card 1 (rule ～ます, base word 読む); seeds 1/3/4 draw the plain Normal view",
    },
  },
};

export function listDescriptors(): ScenarioDescriptor[] {
  return Object.values(descriptors).sort((a, b) => a.id.localeCompare(b.id));
}
