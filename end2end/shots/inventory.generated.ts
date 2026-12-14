// Generated from end2end/documentation/inventory.toml by
// scripts/gen-inventory.ts — do not edit by hand (uwuwu#1844).
import type { LessonPin } from "./pin.ts";
import type { PresetId } from "./presets/registry.ts";
import type { CoverageRow } from "./coverage-types.ts";
import type { InventoryState } from "./inventory-toml.ts";

export interface ScenarioDescriptor {
  id: string;
  title: string;
  route: string;
  locale: "ru-RU" | "en-US";
  baseURL?: string;
  preset: PresetId;
  auth?: "session" | "none";
  consent?: "preapproved" | "required";
  lessonSeed?: LessonPin;
}

export const descriptors: Record<string, ScenarioDescriptor> = {
  "acquaintance-counter-slide": {
    "id": "acquaintance-counter-slide",
    "title": "Рука знакомства: слайд счётного суффикса и ответ",
    "route": "/lesson",
    "locale": "ru-RU",
    "preset": "acquaintance-hand"
  },
  "consent": {
    "id": "consent",
    "title": "Согласие на загрузку ресурсов",
    "route": "/",
    "locale": "ru-RU",
    "preset": "fresh",
    "consent": "required"
  },
  "counter-scoring": {
    "id": "counter-scoring",
    "title": "Карточка счётчика в разметке",
    "route": "/onboarding",
    "locale": "ru-RU",
    "preset": "counter-scoring"
  },
  "counters": {
    "id": "counters",
    "title": "Список счётных суффиксов и дровер добавления",
    "route": "/counters",
    "locale": "ru-RU",
    "preset": "counter-due"
  },
  "counters-detail": {
    "id": "counters-detail",
    "title": "Детальная карточка счётного суффикса",
    "route": "/counters/:id",
    "locale": "ru-RU",
    "preset": "counter-due"
  },
  "counters-lesson": {
    "id": "counters-lesson",
    "title": "Четыре счётчика одного урока: долг, бар, итог, «сегодня»",
    "route": "/home",
    "locale": "ru-RU",
    "preset": "counters-lesson"
  },
  "examples": {
    "id": "examples",
    "title": "Экран примеров",
    "route": "/examples",
    "locale": "ru-RU",
    "preset": "due-examples"
  },
  "feedback-form": {
    "id": "feedback-form",
    "title": "Форма обратной связи в уроке",
    "route": "/lesson",
    "locale": "ru-RU",
    "preset": "due-corpus"
  },
  "grammar-detail": {
    "id": "grammar-detail",
    "title": "Деталь грамматики: вкладки, практика, удаление",
    "route": "/grammar/:id",
    "locale": "ru-RU",
    "preset": "grammar-practice"
  },
  "grammar-page": {
    "id": "grammar-page",
    "title": "Страница грамматики",
    "route": "/grammar",
    "locale": "ru-RU",
    "preset": "acquaintance-hand"
  },
  "home": {
    "id": "home",
    "title": "Главный экран",
    "route": "/home",
    "locale": "ru-RU",
    "preset": "fresh"
  },
  "home-accuracy-chart": {
    "id": "home-accuracy-chart",
    "title": "График точности за месяц",
    "route": "/home",
    "locale": "ru-RU",
    "preset": "onboarded-history"
  },
  "home-due-counter": {
    "id": "home-due-counter",
    "title": "Счётчик просроченных карточек",
    "route": "/home",
    "locale": "ru-RU",
    "preset": "onboarded"
  },
  "home-jlpt-details": {
    "id": "home-jlpt-details",
    "title": "JLPT-карточка: раскрытая матрица категорий",
    "route": "/home",
    "locale": "ru-RU",
    "preset": "onboarded"
  },
  "jft-card": {
    "id": "jft-card",
    "title": "Карточка готовности JFT-Basic",
    "route": "/home",
    "locale": "ru-RU",
    "preset": "irodori-nyuumon"
  },
  "kanji": {
    "id": "kanji",
    "title": "Список кандзи и дровер добавления",
    "route": "/kanji",
    "locale": "ru-RU",
    "preset": "acquaintance-hand"
  },
  "kanji-writing-practice": {
    "id": "kanji-writing-practice",
    "title": "Практика письма кандзи",
    "route": "/kanji/:id",
    "locale": "ru-RU",
    "preset": "acquaintance-hand"
  },
  "lesson-acquaintance-grammar": {
    "id": "lesson-acquaintance-grammar",
    "title": "Урок: ответ знакомства (грамматика)",
    "route": "/lesson",
    "locale": "ru-RU",
    "preset": "acquaintance-hand"
  },
  "lesson-acquaintance-kanji": {
    "id": "lesson-acquaintance-kanji",
    "title": "Урок: слайд знакомства (кандзи)",
    "route": "/lesson",
    "locale": "ru-RU",
    "preset": "acquaintance-hand"
  },
  "lesson-acquaintance-long-translations": {
    "id": "lesson-acquaintance-long-translations",
    "title": "Урок: знакомство — длинный список переводов потоком",
    "route": "/lesson",
    "locale": "ru-RU",
    "preset": "acquaintance-hand"
  },
  "lesson-acquaintance-word": {
    "id": "lesson-acquaintance-word",
    "title": "Урок: слово знакомства — кнопка озвучки в карточке",
    "route": "/lesson",
    "locale": "ru-RU",
    "preset": "acquaintance-hand"
  },
  "lesson-acquaintance-word-reading": {
    "id": "lesson-acquaintance-word-reading",
    "title": "Урок: чтение слова знакомства — вопросная сторона и пример совпадают (敵)",
    "route": "/lesson",
    "locale": "ru-RU",
    "preset": "acquaintance-hand"
  },
  "lesson-audio-recall": {
    "id": "lesson-audio-recall",
    "title": "Урок: аудио-вспоминание",
    "route": "/lesson",
    "locale": "ru-RU",
    "preset": "due-words",
    "lessonSeed": {
      "seed": 1,
      "expect": {
        "kind": "audio-recall",
        "withinCards": 10
      },
      "note": "audio recall is one of the late-stage vocabulary views; the seed fixes which card carries it"
    }
  },
  "lesson-card-reversed": {
    "id": "lesson-card-reversed",
    "title": "Урок: обратная сторона карточки (Reversed)",
    "route": "/lesson",
    "locale": "ru-RU",
    "preset": "due-card-forms",
    "lessonSeed": {
      "seed": 3,
      "expect": {
        "kind": "normal",
        "withinCards": 1,
        "atCard": 1
      },
      "note": "the due-card-forms hand is one known verb; seed 3 deals the Reversed view on card 1 — a translation prompt with no CJK (Reversed and GrammarMutated share the normal marker)"
    }
  },
  "lesson-counter-pack": {
    "id": "lesson-counter-pack",
    "title": "Пачка связок счётного суффикса в уроке",
    "route": "/lesson",
    "locale": "ru-RU",
    "preset": "counter-due"
  },
  "lesson-empty": {
    "id": "lesson-empty",
    "title": "Пустое состояние урока",
    "route": "/lesson",
    "locale": "ru-RU",
    "preset": "fresh"
  },
  "lesson-example": {
    "id": "lesson-example",
    "title": "Урок: знакомство и ответ",
    "route": "/lesson",
    "locale": "ru-RU",
    "preset": "with-word"
  },
  "lesson-example-audio": {
    "id": "lesson-example-audio",
    "title": "Урок: пример с кнопкой озвучки",
    "route": "/lesson",
    "locale": "ru-RU",
    "preset": "due-examples",
    "lessonSeed": {
      "seed": 2,
      "expect": {
        "kind": "example",
        "withinCards": 3
      },
      "note": "due-examples holds exactly three example cards; the seed puts the audio mode on a card that is not the first one (the first may come up unavailable, #2104)"
    }
  },
  "lesson-example-recall": {
    "id": "lesson-example-recall",
    "title": "Урок: карта-пример",
    "route": "/lesson",
    "locale": "ru-RU",
    "preset": "due-examples",
    "lessonSeed": {
      "seed": 1,
      "expect": {
        "kind": "example",
        "withinCards": 3,
        "atCard": 1
      },
      "note": "the due-examples hand is example-only; card 1 is the example recall screen and the first card captures the chunk single-flight fix"
    }
  },
  "lesson-grammar-mutated": {
    "id": "lesson-grammar-mutated",
    "title": "Урок: мутированное слово по правилу (GrammarMutated)",
    "route": "/lesson",
    "locale": "ru-RU",
    "preset": "due-card-forms",
    "lessonSeed": {
      "seed": 1,
      "expect": {
        "kind": "normal",
        "withinCards": 1,
        "atCard": 1
      },
      "note": "the due-card-forms hand is the verb and the ～ます rule; seed 1 deals the inflected prompt and its rule disclosure on card 1 (the disclosure, not the shared normal marker, discriminates from Reversed)"
    }
  },
  "lesson-grammar-quiz": {
    "id": "lesson-grammar-quiz",
    "title": "Урок: квиз по грамматике (GrammarQuiz)",
    "route": "/lesson",
    "locale": "ru-RU",
    "preset": "due-grammar-quiz",
    "lessonSeed": {
      "seed": 2,
      "expect": {
        "kind": "grammar-quiz",
        "withinCards": 1,
        "atCard": 1
      },
      "note": "seed 2 deals the GrammarQuiz view on card 1 (rule ～ます, base word 読む); seeds 1/3/4 draw the plain Normal view"
    }
  },
  "lesson-phrase-listen": {
    "id": "lesson-phrase-listen",
    "title": "Урок: фраза на слух",
    "route": "/lesson",
    "locale": "ru-RU",
    "preset": "phrase-listen",
    "lessonSeed": {
      "seed": 1,
      "expect": {
        "kind": "phrase-listen",
        "withinCards": 30,
        "atCard": 15
      },
      "note": "the seeded pair is the only phrase hand; the listen view is dealt on card 15 on both profiles (measured, uwuwu#2005)"
    }
  },
  "lesson-quiz-multi": {
    "id": "lesson-quiz-multi",
    "title": "Урок: квиз с несколькими ответами",
    "route": "/lesson",
    "locale": "ru-RU",
    "preset": "due-corpus",
    "lessonSeed": {
      "seed": 4,
      "expect": {
        "kind": "quiz",
        "withinCards": 10
      },
      "note": "the multi-choice quiz is the kanji reading quiz (a fifth of the hand); the seed orders it ahead of the writing card"
    }
  },
  "lesson-reading-quiz": {
    "id": "lesson-reading-quiz",
    "title": "Урок: квиз чтений кандзи",
    "route": "/lesson",
    "locale": "ru-RU",
    "preset": "due-corpus",
    "lessonSeed": {
      "seed": 5,
      "expect": {
        "kind": "quiz",
        "withinCards": 10
      },
      "note": "the lenient reading quiz and the writing card must share one walk"
    }
  },
  "lesson-review-body": {
    "id": "lesson-review-body",
    "title": "Тело повторения урока (due-профиль)",
    "route": "/lesson",
    "locale": "ru-RU",
    "preset": "due-hard-words",
    "lessonSeed": {
      "seed": 12,
      "expect": {
        "kind": "yesno",
        "withinCards": 10
      },
      "note": "yesno is ~2–5% of the hand cards; a reroll budget could not pair the viewports"
    }
  },
  "lesson-unification": {
    "id": "lesson-unification",
    "title": "Единый урок: знакомство, тренировка, тело",
    "route": "/lesson",
    "locale": "ru-RU",
    "preset": "acquaintance-hand"
  },
  "lesson-yesno-result": {
    "id": "lesson-yesno-result",
    "title": "Урок: результат да/нет-квиза и разворот карточки",
    "route": "/lesson",
    "locale": "ru-RU",
    "preset": "due-corpus",
    "lessonSeed": {
      "seed": 3,
      "expect": {
        "kind": "yesno",
        "withinCards": 10
      },
      "note": "the kanji hand deals a random view mix; this seed puts yesno and the single-select quiz ahead of the writing card, so both result frames land"
    }
  },
  "lists-empty": {
    "id": "lists-empty",
    "title": "Пустое состояние списка слов",
    "route": "/words",
    "locale": "ru-RU",
    "preset": "fresh"
  },
  "login": {
    "id": "login",
    "title": "Публичный экран входа",
    "route": "/login",
    "locale": "ru-RU",
    "preset": "fresh",
    "auth": "none"
  },
  "onboarding-import-progress": {
    "id": "onboarding-import-progress",
    "title": "Онбординг: прогресс импорта корпуса",
    "route": "/onboarding",
    "locale": "ru-RU",
    "preset": "onboarding-summary"
  },
  "onboarding-steps": {
    "id": "onboarding-steps",
    "title": "Шаги онбординга: intro → load → JLPT → apps → summary",
    "route": "/onboarding",
    "locale": "ru-RU",
    "preset": "onboarding-start"
  },
  "phrase-dash-run": {
    "id": "phrase-dash-run",
    "title": "Карточка фразы с прод-тире (#914)",
    "route": "/phrases",
    "locale": "ru-RU",
    "preset": "phrase-dash-run",
    "lessonSeed": {
      "seed": 1,
      "expect": {
        "kind": "normal",
        "withinCards": 3
      },
      "note": "the phrase front is the Normal view of the phrase card (15%); the seed orders it instead of the old attempts loop"
    }
  },
  "profile": {
    "id": "profile",
    "title": "Экран профиля",
    "route": "/profile",
    "locale": "ru-RU",
    "preset": "onboarded"
  },
  "sets": {
    "id": "sets",
    "title": "Сеты: фильтры и предпросмотр импорта",
    "route": "/sets",
    "locale": "ru-RU",
    "preset": "onboarded"
  },
  "token-popup": {
    "id": "token-popup",
    "title": "Поповер токена с кнопкой жалобы",
    "route": "/phrases",
    "locale": "ru-RU",
    "preset": "onboarded"
  },
  "token-popup-add": {
    "id": "token-popup-add",
    "title": "Поповер токена: кнопка «+ В колоду»",
    "route": "/words/:word",
    "locale": "ru-RU",
    "preset": "onboarded"
  },
  "word-examples": {
    "id": "word-examples",
    "title": "Слово с примерами",
    "route": "/words/:word",
    "locale": "ru-RU",
    "preset": "onboarded"
  },
  "words": {
    "id": "words",
    "title": "Экран «Слова»",
    "route": "/words",
    "locale": "ru-RU",
    "preset": "with-word"
  },
  "words-add": {
    "id": "words-add",
    "title": "Мастер добавления слов: ввод и превью",
    "route": "/words",
    "locale": "ru-RU",
    "preset": "with-word"
  },
  "words-grid": {
    "id": "words-grid",
    "title": "Экран «Слова»: сетка карточек",
    "route": "/words",
    "locale": "ru-RU",
    "preset": "with-word"
  },
};

export function listDescriptors(): ScenarioDescriptor[] {
  return Object.values(descriptors);
}

/** Coverage obligation rows, projected from [[states]] of the inventory. */
export const inventory: CoverageRow[] = [
  {
    "id": "page:root",
    "kind": "page",
    "route": "/",
    "source": "AppRoutes",
    "scenario": "home",
    "screens": [
      "home"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered",
    "aliasOf": "/home"
  },
  {
    "id": "page:login",
    "kind": "page",
    "route": "/login",
    "source": "Login",
    "scenario": "login",
    "screens": [
      "login"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered"
  },
  {
    "id": "page:onboarding",
    "kind": "page",
    "route": "/onboarding",
    "source": "Onboarding",
    "scenario": "onboarding-import-progress",
    "screens": [
      "progress",
      "scoring"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered"
  },
  {
    "id": "page:home",
    "kind": "page",
    "route": "/home",
    "source": "Home",
    "scenario": "home",
    "screens": [
      "home"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered"
  },
  {
    "id": "page:profile",
    "kind": "page",
    "route": "/profile",
    "source": "Profile",
    "scenario": "profile",
    "screens": [
      "profile-form",
      "profile-settings"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered"
  },
  {
    "id": "page:words",
    "kind": "page",
    "route": "/words",
    "source": "Words",
    "scenario": "words",
    "screens": [
      "words",
      "words-full"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered"
  },
  {
    "id": "page:word-detail",
    "kind": "page",
    "route": "/words/:word",
    "source": "WordDetail",
    "scenario": "word-examples",
    "screens": [
      "detail-full",
      "detail-viewport"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered"
  },
  {
    "id": "page:grammar-detail",
    "kind": "page",
    "route": "/grammar/:id",
    "source": "GrammarDetail",
    "scenario": "grammar-detail",
    "screens": [
      "grammar-detail-overview"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered"
  },
  {
    "id": "page:grammar",
    "kind": "page",
    "route": "/grammar",
    "source": "Grammar",
    "scenario": "grammar-page",
    "screens": [
      "grid-full",
      "grid-viewport"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered"
  },
  {
    "id": "page:phrases",
    "kind": "page",
    "route": "/phrases",
    "source": "Phrases",
    "scenario": "token-popup",
    "screens": [
      "token-popup-report"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered"
  },
  {
    "id": "page:examples",
    "kind": "page",
    "route": "/examples",
    "source": "Examples",
    "scenario": "examples",
    "screens": [
      "examples-list"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered"
  },
  {
    "id": "page:counters-detail",
    "kind": "page",
    "route": "/counters/:id",
    "source": "CountersDetail",
    "scenario": "counters-detail",
    "screens": [
      "detail-full",
      "detail-viewport"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered"
  },
  {
    "id": "page:counters",
    "kind": "page",
    "route": "/counters",
    "source": "Counters",
    "scenario": "counters",
    "screens": [
      "counters-list"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered"
  },
  {
    "id": "page:kanji-detail",
    "kind": "page",
    "route": "/kanji/:id",
    "source": "KanjiDetail",
    "scenario": "kanji-writing-practice",
    "screens": [
      "kanji-writing-practice"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered"
  },
  {
    "id": "page:kanji",
    "kind": "page",
    "route": "/kanji",
    "source": "Kanji",
    "scenario": "kanji",
    "screens": [
      "kanji-list"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered"
  },
  {
    "id": "page:lesson",
    "kind": "page",
    "route": "/lesson",
    "source": "Lesson",
    "scenario": "lesson-unification",
    "screens": [
      "acquaintance-presentation",
      "lesson-complete",
      "acquaintance-training-answer-*"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered"
  },
  {
    "id": "page:sets",
    "kind": "page",
    "route": "/sets",
    "source": "Sets",
    "scenario": "sets",
    "screens": [
      "sets-list"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered"
  },
  {
    "id": "variation:home-due-counter",
    "kind": "variation",
    "route": "/home",
    "source": "today-overview",
    "scenario": "home-due-counter",
    "screens": [
      "due-counter",
      "due-day-one"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered"
  },
  {
    "id": "variation:home-accuracy",
    "kind": "variation",
    "route": "/home",
    "source": "home-stats",
    "scenario": "home-accuracy-chart",
    "screens": [
      "accuracy-chart"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered"
  },
  {
    "id": "variation:home-jlpt",
    "kind": "variation",
    "route": "/home",
    "source": "home-jlpt-progress",
    "scenario": "home-jlpt-details",
    "screens": [
      "home-jlpt-details"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered"
  },
  {
    "id": "variation:home-jft",
    "kind": "variation",
    "route": "/home",
    "source": "home-jft-readiness",
    "scenario": "jft-card",
    "screens": [
      "home-jft"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered"
  },
  {
    "id": "variation:sets-jft-badge",
    "kind": "variation",
    "route": "/sets",
    "source": "Sets",
    "scenario": "jft-card",
    "screens": [
      "sets-jft-badge"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered"
  },
  {
    "id": "variation:words-grid",
    "kind": "variation",
    "route": "/words",
    "source": "Words",
    "scenario": "words-grid",
    "screens": [
      "grid-full",
      "grid-viewport"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered"
  },
  {
    "id": "variation:words-add-wizard",
    "kind": "variation",
    "route": "/words",
    "source": "AddWordsPreviewModal",
    "scenario": "words-add",
    "screens": [
      "words-add-input",
      "words-add-preview",
      "words-add-anki",
      "words-add-image",
      "words-add-audio"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered"
  },
  {
    "id": "variation:counters-add-drawer",
    "kind": "variation",
    "route": "/counters",
    "source": "AddCountersDrawer",
    "scenario": "counters",
    "screens": [
      "counters-add-drawer"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered"
  },
  {
    "id": "variation:kanji-add-modal",
    "kind": "variation",
    "route": "/kanji",
    "source": "Kanji",
    "scenario": "kanji",
    "screens": [
      "kanji-add-drawer"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered"
  },
  {
    "id": "variation:kanji-detail-tabs",
    "kind": "variation",
    "route": "/kanji/:id",
    "source": "KanjiDetail",
    "scenario": "kanji",
    "screens": [
      "kanji-detail-tabs",
      "kanji-detail-overview"
    ],
    "viewports": [
      "mobile"
    ],
    "viewportsReason": "табы кандзи — мобильная навигация; на desktop блок скрыт CSS",
    "status": "covered"
  },
  {
    "id": "variation:grammar-practice",
    "kind": "variation",
    "route": "/grammar/:id",
    "source": "GrammarPracticeSession",
    "scenario": "grammar-detail",
    "screens": [
      "grammar-detail-overview",
      "grammar-practice-question",
      "grammar-delete-modal"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered"
  },
  {
    "id": "variation:sets-import",
    "kind": "variation",
    "route": "/sets",
    "source": "ImportSetPreviewModal",
    "scenario": "sets",
    "screens": [
      "sets-filters",
      "sets-import-found"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered"
  },
  {
    "id": "variation:onboarding-counter-scoring",
    "kind": "variation",
    "route": "/onboarding",
    "source": "scoring_card_view",
    "scenario": "counter-scoring",
    "screens": [
      "card-*"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered"
  },
  {
    "id": "variation:onboarding-import-progress",
    "kind": "variation",
    "route": "/onboarding",
    "source": "onboarding_state",
    "scenario": "onboarding-import-progress",
    "screens": [
      "progress"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered"
  },
  {
    "id": "variation:onboarding-steps",
    "kind": "variation",
    "route": "/onboarding",
    "source": "OnboardingStep",
    "scenario": "onboarding-steps",
    "screens": [
      "step-intro",
      "step-load",
      "step-jlpt",
      "step-apps",
      "step-progress",
      "step-summary"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered"
  },
  {
    "id": "variation:feedback-form",
    "kind": "variation",
    "route": "/lesson",
    "source": "captureFeedback",
    "scenario": "feedback-form",
    "screens": [
      "lesson-header-report-disabled",
      "feedback-modal-subject",
      "feedback-modal-reasons",
      "feedback-modal-focus",
      "feedback-modal-filled"
    ],
    "viewports": [
      "desktop",
      "mobile",
      "mobile-short"
    ],
    "viewportsReason": "короткая высота 390x400 — класс высотного контракта общей модалки (uwuwu#2435): шапка и pinned footer обязаны остаться в видимой области",
    "status": "covered"
  },
  {
    "id": "variation:token-popup",
    "kind": "variation",
    "route": "/phrases",
    "source": "token-popup",
    "scenario": "token-popup",
    "screens": [
      "token-popup-report"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered"
  },
  {
    "id": "variation:token-popup-add",
    "kind": "variation",
    "route": "/words/:word",
    "source": "token-popup",
    "scenario": "token-popup-add",
    "screens": [
      "token-popup-add-hidden",
      "token-popup-add-visible",
      "token-popup-add-after"
    ],
    "viewports": [
      "desktop"
    ],
    "viewportsReason": "state proof runs on desktop; mobile popup layout is covered by variation:token-popup",
    "status": "covered"
  },
  {
    "id": "variation:phrase-dash",
    "kind": "variation",
    "route": "/phrases",
    "source": "phrase_card_item",
    "scenario": "phrase-dash-run",
    "screens": [
      "phrases-list-clean",
      "lesson-phrase-question-clean"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered"
  },
  {
    "id": "variation:acquaintance-word-presentation",
    "kind": "variation",
    "route": "/lesson",
    "source": "AcquaintanceStage",
    "scenario": "lesson-acquaintance-word",
    "screens": [
      "word-presentation"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered"
  },
  {
    "id": "variation:acquaintance-word-reading-agreement",
    "kind": "variation",
    "route": "/lesson",
    "source": "WordSlide",
    "scenario": "lesson-acquaintance-word-reading",
    "screens": [
      "word-presentation"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered"
  },
  {
    "id": "variation:acquaintance-word-audio-front",
    "kind": "variation",
    "route": "/lesson",
    "source": "resolve_audio_front",
    "scenario": "lesson-acquaintance-word",
    "screens": [
      "word-training-audio-front"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered"
  },
  {
    "id": "variation:acquaintance-word-fronts",
    "kind": "variation",
    "route": "/lesson",
    "source": "TrainingFrontSlide",
    "scenario": "lesson-acquaintance-word",
    "screens": [
      "word-training-front",
      "word-training-answer"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered"
  },
  {
    "id": "variation:acquaintance-long-translations",
    "kind": "variation",
    "route": "/lesson",
    "source": "WordTranslations",
    "scenario": "lesson-acquaintance-long-translations",
    "screens": [
      "word-presentation-long"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered"
  },
  {
    "id": "variation:acquaintance-kanji-presentation",
    "kind": "variation",
    "route": "/lesson",
    "source": "AcquaintanceSlideData",
    "scenario": "lesson-acquaintance-kanji",
    "screens": [
      "kanji-presentation"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered"
  },
  {
    "id": "variation:acquaintance-grammar-answer",
    "kind": "variation",
    "route": "/lesson",
    "source": "grammar_training_front_text",
    "scenario": "lesson-acquaintance-grammar",
    "screens": [
      "grammar-answer"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered"
  },
  {
    "id": "variation:acquaintance-grammar-presentation",
    "kind": "variation",
    "route": "/lesson",
    "source": "AcquaintanceStage",
    "scenario": "lesson-acquaintance-grammar",
    "screens": [
      "grammar-presentation",
      "grammar-details"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered"
  },
  {
    "id": "variation:acquaintance-counter-slide",
    "kind": "variation",
    "route": "/lesson",
    "source": "AcquaintanceSlideData",
    "scenario": "acquaintance-counter-slide",
    "screens": [
      "counter-presentation",
      "counter-training-answer"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered"
  },
  {
    "id": "variation:lesson-example",
    "kind": "variation",
    "route": "/lesson",
    "source": "Example",
    "scenario": "lesson-example",
    "screens": [
      "acquaintance-example"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered"
  },
  {
    "id": "variation:lesson-example-recall",
    "kind": "variation",
    "route": "/lesson",
    "source": "ExampleRecall",
    "scenario": "lesson-example-recall",
    "screens": [
      "example-question",
      "example-answer"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered"
  },
  {
    "id": "variation:lesson-example-audio",
    "kind": "variation",
    "route": "/lesson",
    "source": "lesson-example-audio",
    "scenario": "lesson-example-audio",
    "screens": [
      "example-audio-question"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered"
  },
  {
    "id": "variation:lesson-phrase-listen",
    "kind": "variation",
    "route": "/lesson",
    "source": "phrase-audio-player",
    "scenario": "lesson-phrase-listen",
    "screens": [
      "phrase-listen-question",
      "phrase-listen-answer"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered"
  },
  {
    "id": "variation:lesson-audio-recall",
    "kind": "variation",
    "route": "/lesson",
    "source": "audio-recall-card-root",
    "scenario": "lesson-audio-recall",
    "screens": [
      "audio-recall-question",
      "audio-recall-answer"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered"
  },
  {
    "id": "variation:lesson-quiz-single",
    "kind": "variation",
    "route": "/lesson",
    "source": "QuizVariant",
    "scenario": "lesson-reading-quiz",
    "screens": [
      "quiz-question",
      "quiz-answer"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered"
  },
  {
    "id": "variation:lesson-quiz-multi",
    "kind": "variation",
    "route": "/lesson",
    "source": "quiz-option",
    "scenario": "lesson-quiz-multi",
    "screens": [
      "multi-quiz-question",
      "multi-quiz-result"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered"
  },
  {
    "id": "variation:lesson-writing-card",
    "kind": "variation",
    "route": "/lesson",
    "source": "Writing",
    "scenario": "lesson-reading-quiz",
    "screens": [
      "writing-card"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered"
  },
  {
    "id": "variation:lesson-yesno-result",
    "kind": "variation",
    "route": "/lesson",
    "source": "YesNoResult",
    "scenario": "lesson-yesno-result",
    "screens": [
      "yesno-result",
      "yesno-result-expanded",
      "quiz-result",
      "quiz-result-expanded"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered"
  },
  {
    "id": "variation:counters-lesson",
    "kind": "variation",
    "route": "/lesson",
    "source": "lesson-complete-screen",
    "scenario": "counters-lesson",
    "screens": [
      "home-before",
      "lesson-complete",
      "home-after"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered"
  },
  {
    "id": "variation:lesson-counter-pack",
    "kind": "variation",
    "route": "/lesson",
    "source": "CounterBindings",
    "scenario": "lesson-counter-pack",
    "screens": [
      "pack-front",
      "pack-answer",
      "pack-answer-table"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered"
  },
  {
    "id": "variation:lesson-complete",
    "kind": "variation",
    "route": "/lesson",
    "source": "LessonCompleteScreen",
    "scenario": "lesson-unification",
    "screens": [
      "lesson-complete"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered"
  },
  {
    "id": "variation:lesson-review-body-quiz",
    "kind": "variation",
    "route": "/lesson",
    "source": "quiz-option",
    "scenario": "lesson-review-body",
    "screens": [
      "review-body-quiz-*"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered"
  },
  {
    "id": "variation:lesson-review-body-normal",
    "kind": "variation",
    "route": "/lesson",
    "source": "lesson-show-answer-btn",
    "scenario": "lesson-review-body",
    "screens": [
      "review-body-normal-*"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered"
  },
  {
    "id": "variation:lesson-review-body-yesno",
    "kind": "variation",
    "route": "/lesson",
    "source": "yesno-yes-btn",
    "scenario": "lesson-review-body",
    "screens": [
      "review-body-yesno-*"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered"
  },
  {
    "id": "variation:lesson-review-body-audio-recall",
    "kind": "variation",
    "route": "/lesson",
    "source": "audio-recall-card-root",
    "scenario": "lesson-audio-recall",
    "screens": [
      "audio-recall-question",
      "audio-recall-answer"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered"
  },
  {
    "id": "variation:lesson-review-body-counter-bindings",
    "kind": "variation",
    "route": "/lesson",
    "source": "counter-binding-front",
    "scenario": "lesson-counter-pack",
    "screens": [
      "pack-front"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered"
  },
  {
    "id": "variation:lesson-review-body-writing",
    "kind": "variation",
    "route": "/lesson",
    "source": "kanji-drawing-canvas",
    "scenario": "lesson-reading-quiz",
    "screens": [
      "writing-card"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered"
  },
  {
    "id": "variation:lesson-card-reversed",
    "kind": "variation",
    "route": "/lesson",
    "source": "LessonCardView::Reversed",
    "scenario": "lesson-card-reversed",
    "screens": [
      "card-reversed-front",
      "card-reversed-answer"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered"
  },
  {
    "id": "variation:lesson-card-grammar-mutated",
    "kind": "variation",
    "route": "/lesson",
    "source": "LessonCardView::GrammarMutated",
    "scenario": "lesson-grammar-mutated",
    "screens": [
      "grammar-mutated-front",
      "grammar-mutated-answer"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered"
  },
  {
    "id": "variation:lesson-grammar-quiz",
    "kind": "variation",
    "route": "/lesson",
    "source": "QuizVariant::Grammar",
    "scenario": "lesson-grammar-quiz",
    "screens": [
      "grammar-quiz-question",
      "grammar-quiz-answer"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered"
  },
  {
    "id": "variation:words-filters-inbox",
    "kind": "variation",
    "route": "/words",
    "source": "card_list_page",
    "scenario": null,
    "screens": [
      "words-filters",
      "words-inbox"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "excluded",
    "exclusion": {
      "code": "owner-question",
      "reason": "сценарий words снимает только words/words-full, сценарий sets — sets-filters; экраны words-filters/words-inbox нигде не испускаются — исключено до появления сценария (uwuwu#1691)",
      "source": "card_list_page"
    }
  },
  {
    "id": "variation:sets-import-empty",
    "kind": "variation",
    "route": "/sets",
    "source": "sets-import-drawer",
    "scenario": null,
    "screens": [
      "sets-import-empty"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "excluded",
    "exclusion": {
      "code": "owner-question",
      "reason": "сценарий sets снимает sets-import-found, но не пустое состояние импорта; экрана sets-import-empty нет ни в одном сценарии — исключено до появления сценария (uwuwu#1691)",
      "source": "sets-import-drawer"
    }
  },
  {
    "id": "variation:grammar-practice-answer-complete",
    "kind": "variation",
    "route": "/grammar/:id",
    "source": "grammar-practice-complete",
    "scenario": "grammar-detail",
    "screens": [
      "grammar-practice-answer",
      "grammar-practice-answer-correct",
      "grammar-practice-complete"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered"
  },
  {
    "id": "surface:download-consent",
    "kind": "surface",
    "route": null,
    "source": "ResourceDownloadConsent",
    "scenario": "consent",
    "screens": [
      "consent-screen"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered"
  },
  {
    "id": "surface:lesson-empty",
    "kind": "surface",
    "route": "/lesson",
    "source": "LessonEmptyState",
    "scenario": "lesson-empty",
    "screens": [
      "lesson-empty"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered"
  },
  {
    "id": "surface:lists-empty",
    "kind": "surface",
    "route": "/words",
    "source": "is_empty",
    "scenario": "lists-empty",
    "screens": [
      "words-empty"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered"
  },
  {
    "id": "excluded:kanji-animation",
    "kind": "variation",
    "route": "/kanji/:id",
    "source": "kanji_frames",
    "scenario": null,
    "screens": [],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "excluded",
    "exclusion": {
      "code": "animation",
      "reason": "исключено словом владельца 26.11"
    }
  },
  {
    "id": "excluded:loading-overlay",
    "kind": "surface",
    "route": null,
    "source": "LoadingOverlay",
    "scenario": null,
    "screens": [],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "excluded",
    "exclusion": {
      "code": "loading",
      "reason": "исключено словом владельца 26.11"
    }
  },
  {
    "id": "excluded:load-error",
    "kind": "surface",
    "route": null,
    "source": "LoadErrorScreen",
    "scenario": null,
    "screens": [],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "excluded",
    "exclusion": {
      "code": "error",
      "reason": "исключено словом владельца 26.11"
    }
  },
  {
    "id": "excluded:tauri-native-file",
    "kind": "surface",
    "route": null,
    "source": "native_file_button",
    "scenario": null,
    "screens": [],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "excluded",
    "exclusion": {
      "code": "tauri-only",
      "reason": "нативная ветка недостижима в браузерной сборке",
      "source": "native_file_button"
    }
  },
  {
    "id": "excluded:tauri-oauth-buttons",
    "kind": "surface",
    "route": "/login",
    "source": "oauth_buttons",
    "scenario": null,
    "screens": [],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "excluded",
    "exclusion": {
      "code": "tauri-only",
      "reason": "нативные OAuth-кнопки недоступны в браузерной сборке",
      "source": "oauth_buttons"
    }
  },
  {
    "id": "excluded:tauri-ocr-device-ai",
    "kind": "variation",
    "route": "/words",
    "source": "ocr_device_ai",
    "scenario": null,
    "screens": [],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "excluded",
    "exclusion": {
      "code": "tauri-only",
      "reason": "нативный OCR через device-ai недоступен в браузерной сборке",
      "source": "ocr_device_ai"
    }
  },
  {
    "id": "excluded:grammar-practice-mode",
    "kind": "variation",
    "route": "/lesson",
    "source": "grammar_practice_lesson_mode",
    "scenario": null,
    "screens": [],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "excluded",
    "exclusion": {
      "code": "feature-off",
      "reason": "режим под выключенным флагом; обязателен при включении",
      "source": "grammar_practice_lesson_mode"
    }
  }
];

/** Full inventory states including feature and published links. */
export const states: InventoryState[] = [
  {
    "id": "page:root",
    "kind": "page",
    "route": "/",
    "source": "AppRoutes",
    "scenario": "home",
    "screens": [
      "home"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered",
    "aliasOf": "/home",
    "feature": "home",
    "published": []
  },
  {
    "id": "page:login",
    "kind": "page",
    "route": "/login",
    "source": "Login",
    "scenario": "login",
    "screens": [
      "login"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered",
    "feature": "auth",
    "published": []
  },
  {
    "id": "page:onboarding",
    "kind": "page",
    "route": "/onboarding",
    "source": "Onboarding",
    "scenario": "onboarding-import-progress",
    "screens": [
      "progress",
      "scoring"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered",
    "feature": "onboarding",
    "published": []
  },
  {
    "id": "page:home",
    "kind": "page",
    "route": "/home",
    "source": "Home",
    "scenario": "home",
    "screens": [
      "home"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered",
    "feature": "home",
    "published": [
      {
        "frame": "home--home--desktop--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/store-refresh-2487c/home--home--desktop-3e7b4592.png",
        "uploadedSha256": "3e7b4592be1dc34db338d18288bcdd07c6592815cc159ee4f35332106b420c56",
        "uploadedAt": "2026-12-14T17:19:38.071Z"
      },
      {
        "frame": "home--home--mobile--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/store-refresh-2487c/home--home--mobile-23af5d63.png",
        "uploadedSha256": "23af5d63cdfc36dfee98eabae2eaa3fbc0f8c4f1abb42360a2f00211e2ad3eef",
        "uploadedAt": "2026-12-14T17:19:39.311Z"
      }
    ]
  },
  {
    "id": "page:profile",
    "kind": "page",
    "route": "/profile",
    "source": "Profile",
    "scenario": "profile",
    "screens": [
      "profile-form",
      "profile-settings"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered",
    "feature": "profile",
    "published": []
  },
  {
    "id": "page:words",
    "kind": "page",
    "route": "/words",
    "source": "Words",
    "scenario": "words",
    "screens": [
      "words",
      "words-full"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered",
    "feature": "words",
    "published": []
  },
  {
    "id": "page:word-detail",
    "kind": "page",
    "route": "/words/:word",
    "source": "WordDetail",
    "scenario": "word-examples",
    "screens": [
      "detail-full",
      "detail-viewport"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered",
    "feature": "words",
    "published": []
  },
  {
    "id": "page:grammar-detail",
    "kind": "page",
    "route": "/grammar/:id",
    "source": "GrammarDetail",
    "scenario": "grammar-detail",
    "screens": [
      "grammar-detail-overview"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered",
    "feature": "grammar",
    "published": [
      {
        "frame": "grammar-detail--grammar-detail-overview--desktop--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/task-2025-r9/grammar-detail--grammar-detail-overview--desktop-05481235.png",
        "uploadedSha256": "054812358010390163625656e5e4922c6d4e3fa7c2bdf00a9f91d38d689ecf62",
        "uploadedAt": "2026-12-12T15:48:43.792Z"
      },
      {
        "frame": "grammar-detail--grammar-detail-overview--mobile--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/task-2025-r9/grammar-detail--grammar-detail-overview--mobile-61249454.png",
        "uploadedSha256": "612494542eb3f3fb94e7f04ae72d2231f14362cbb556541499ae1903034f80e0",
        "uploadedAt": "2026-12-12T15:48:48.522Z"
      }
    ]
  },
  {
    "id": "page:grammar",
    "kind": "page",
    "route": "/grammar",
    "source": "Grammar",
    "scenario": "grammar-page",
    "screens": [
      "grid-full",
      "grid-viewport"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered",
    "feature": "grammar",
    "published": []
  },
  {
    "id": "page:phrases",
    "kind": "page",
    "route": "/phrases",
    "source": "Phrases",
    "scenario": "token-popup",
    "screens": [
      "token-popup-report"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered",
    "feature": "phrases",
    "published": []
  },
  {
    "id": "page:examples",
    "kind": "page",
    "route": "/examples",
    "source": "Examples",
    "scenario": "examples",
    "screens": [
      "examples-list"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered",
    "feature": "examples",
    "published": []
  },
  {
    "id": "page:counters-detail",
    "kind": "page",
    "route": "/counters/:id",
    "source": "CountersDetail",
    "scenario": "counters-detail",
    "screens": [
      "detail-full",
      "detail-viewport"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered",
    "feature": "counters",
    "published": []
  },
  {
    "id": "page:counters",
    "kind": "page",
    "route": "/counters",
    "source": "Counters",
    "scenario": "counters",
    "screens": [
      "counters-list"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered",
    "feature": "counters",
    "published": []
  },
  {
    "id": "page:kanji-detail",
    "kind": "page",
    "route": "/kanji/:id",
    "source": "KanjiDetail",
    "scenario": "kanji-writing-practice",
    "screens": [
      "kanji-writing-practice"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered",
    "feature": "kanji",
    "published": []
  },
  {
    "id": "page:kanji",
    "kind": "page",
    "route": "/kanji",
    "source": "Kanji",
    "scenario": "kanji",
    "screens": [
      "kanji-list"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered",
    "feature": "kanji",
    "published": []
  },
  {
    "id": "page:lesson",
    "kind": "page",
    "route": "/lesson",
    "source": "Lesson",
    "scenario": "lesson-unification",
    "screens": [
      "acquaintance-presentation",
      "lesson-complete",
      "acquaintance-training-answer-*"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered",
    "feature": "lesson",
    "published": [
      {
        "frame": "lesson-unification--acquaintance-presentation--desktop--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/store-refresh-2487c/lesson-unification--acquaintance-presentation--desktop-c55f534e.png",
        "uploadedSha256": "c55f534e00db700671795abc52b66e359570f8c7e8fe10627b62f7f0b0189e8b",
        "uploadedAt": "2026-12-14T17:19:40.543Z"
      },
      {
        "frame": "lesson-unification--acquaintance-training-answer-1--desktop--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/store-refresh-2487c/lesson-unification--acquaintance-training-answer-1--desktop-2db346b4.png",
        "uploadedSha256": "2db346b496496c4a30b716a1bc9fc6ce1c612240b6a7d1a7bd463287b958284f",
        "uploadedAt": "2026-12-14T17:19:41.408Z"
      },
      {
        "frame": "lesson-unification--acquaintance-training-answer-2--desktop--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/store-refresh-2487c/lesson-unification--acquaintance-training-answer-2--desktop-80b47420.png",
        "uploadedSha256": "80b47420061b6c891f408f7c26ce7910d49c07a26d3ff10fb59689d0618ce4b6",
        "uploadedAt": "2026-12-14T17:19:42.058Z"
      },
      {
        "frame": "lesson-unification--lesson-complete--desktop--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/store-refresh-2487c/lesson-unification--lesson-complete--desktop-f81aa1f7.png",
        "uploadedSha256": "f81aa1f7f926e6e79c5237cded668f3700f45dd4eb96cc884e9e1d2de76fc8ff",
        "uploadedAt": "2026-12-14T17:19:42.844Z"
      },
      {
        "frame": "lesson-unification--acquaintance-presentation--mobile--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/store-refresh-2487c/lesson-unification--acquaintance-presentation--mobile-e30f2b25.png",
        "uploadedSha256": "e30f2b253b97426132797eb27dba0cb212f3a6b9423382851e7970ccf426ac01",
        "uploadedAt": "2026-12-14T17:19:43.825Z"
      },
      {
        "frame": "lesson-unification--acquaintance-training-answer-1--mobile--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/store-refresh-2487c/lesson-unification--acquaintance-training-answer-1--mobile-e8571f92.png",
        "uploadedSha256": "e8571f92862a970ff3e71521b2d7e424200dc5a7f2ab752e4f94a15cabbfa0a9",
        "uploadedAt": "2026-12-14T17:19:44.409Z"
      },
      {
        "frame": "lesson-unification--acquaintance-training-answer-2--mobile--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/store-refresh-2487c/lesson-unification--acquaintance-training-answer-2--mobile-3af44cab.png",
        "uploadedSha256": "3af44cabf2380139a53f771559a195b4d268c52db83d51eed6a650e4ce583fa6",
        "uploadedAt": "2026-12-14T17:19:44.930Z"
      },
      {
        "frame": "lesson-unification--lesson-complete--mobile--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/store-refresh-2487c/lesson-unification--lesson-complete--mobile-17b3064b.png",
        "uploadedSha256": "17b3064ba79cbe937e2a52de040feaed333563cd025225f9d8c668075171f5c4",
        "uploadedAt": "2026-12-14T17:19:45.538Z"
      }
    ]
  },
  {
    "id": "page:sets",
    "kind": "page",
    "route": "/sets",
    "source": "Sets",
    "scenario": "sets",
    "screens": [
      "sets-list"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered",
    "feature": "sets",
    "published": []
  },
  {
    "id": "variation:home-due-counter",
    "kind": "variation",
    "route": "/home",
    "source": "today-overview",
    "scenario": "home-due-counter",
    "screens": [
      "due-counter",
      "due-day-one"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered",
    "feature": "home",
    "published": []
  },
  {
    "id": "variation:home-accuracy",
    "kind": "variation",
    "route": "/home",
    "source": "home-stats",
    "scenario": "home-accuracy-chart",
    "screens": [
      "accuracy-chart"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered",
    "feature": "home",
    "published": []
  },
  {
    "id": "variation:home-jlpt",
    "kind": "variation",
    "route": "/home",
    "source": "home-jlpt-progress",
    "scenario": "home-jlpt-details",
    "screens": [
      "home-jlpt-details"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered",
    "feature": "home",
    "published": []
  },
  {
    "id": "variation:home-jft",
    "kind": "variation",
    "route": "/home",
    "source": "home-jft-readiness",
    "scenario": "jft-card",
    "screens": [
      "home-jft"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered",
    "feature": "home",
    "published": []
  },
  {
    "id": "variation:sets-jft-badge",
    "kind": "variation",
    "route": "/sets",
    "source": "Sets",
    "scenario": "jft-card",
    "screens": [
      "sets-jft-badge"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered",
    "feature": "sets",
    "published": []
  },
  {
    "id": "variation:words-grid",
    "kind": "variation",
    "route": "/words",
    "source": "Words",
    "scenario": "words-grid",
    "screens": [
      "grid-full",
      "grid-viewport"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered",
    "feature": "words",
    "published": []
  },
  {
    "id": "variation:words-add-wizard",
    "kind": "variation",
    "route": "/words",
    "source": "AddWordsPreviewModal",
    "scenario": "words-add",
    "screens": [
      "words-add-input",
      "words-add-preview",
      "words-add-anki",
      "words-add-image",
      "words-add-audio"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered",
    "feature": "words",
    "published": []
  },
  {
    "id": "variation:counters-add-drawer",
    "kind": "variation",
    "route": "/counters",
    "source": "AddCountersDrawer",
    "scenario": "counters",
    "screens": [
      "counters-add-drawer"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered",
    "feature": "counters",
    "published": []
  },
  {
    "id": "variation:kanji-add-modal",
    "kind": "variation",
    "route": "/kanji",
    "source": "Kanji",
    "scenario": "kanji",
    "screens": [
      "kanji-add-drawer"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered",
    "feature": "kanji",
    "published": []
  },
  {
    "id": "variation:kanji-detail-tabs",
    "kind": "variation",
    "route": "/kanji/:id",
    "source": "KanjiDetail",
    "scenario": "kanji",
    "screens": [
      "kanji-detail-tabs",
      "kanji-detail-overview"
    ],
    "viewports": [
      "mobile"
    ],
    "viewportsReason": "табы кандзи — мобильная навигация; на desktop блок скрыт CSS",
    "status": "covered",
    "feature": "kanji",
    "published": []
  },
  {
    "id": "variation:grammar-practice",
    "kind": "variation",
    "route": "/grammar/:id",
    "source": "GrammarPracticeSession",
    "scenario": "grammar-detail",
    "screens": [
      "grammar-detail-overview",
      "grammar-practice-question",
      "grammar-delete-modal"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered",
    "feature": "grammar",
    "published": [
      {
        "frame": "grammar-detail--grammar-delete-modal--desktop--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/task-2025-r9/grammar-detail--grammar-delete-modal--desktop-dfe62dd9.png",
        "uploadedSha256": "dfe62dd9f9b2e09239cfcebd14a4bb0b6c7aa53e2c75eefb09bd613b37b55de9",
        "uploadedAt": "2026-12-12T15:48:47.543Z"
      },
      {
        "frame": "grammar-detail--grammar-delete-modal--mobile--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/task-2025-r9/grammar-detail--grammar-delete-modal--mobile-a14d5f43.png",
        "uploadedSha256": "a14d5f4347ba54a5600a04212074683a9cab7209aebb59a8bc2a5526a442dbaf",
        "uploadedAt": "2026-12-12T15:48:53.670Z"
      },
      {
        "frame": "grammar-detail--grammar-practice-question--desktop--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/task-2025-r9/grammar-detail--grammar-practice-question--desktop-8c3231a3.png",
        "uploadedSha256": "8c3231a3473004ee80034b45a794c8f08aae128f861d371e6548a0a6fd987d8d",
        "uploadedAt": "2026-12-12T15:48:44.506Z"
      },
      {
        "frame": "grammar-detail--grammar-practice-question--mobile--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/task-2025-r9/grammar-detail--grammar-practice-question--mobile-68ba3e51.png",
        "uploadedSha256": "68ba3e51aa2a14e8080b73950450dfb0c0ffd410a55c166a49ea4af3222c3c46",
        "uploadedAt": "2026-12-12T15:48:49.118Z"
      }
    ]
  },
  {
    "id": "variation:sets-import",
    "kind": "variation",
    "route": "/sets",
    "source": "ImportSetPreviewModal",
    "scenario": "sets",
    "screens": [
      "sets-filters",
      "sets-import-found"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered",
    "feature": "sets",
    "published": []
  },
  {
    "id": "variation:onboarding-counter-scoring",
    "kind": "variation",
    "route": "/onboarding",
    "source": "scoring_card_view",
    "scenario": "counter-scoring",
    "screens": [
      "card-*"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered",
    "feature": "onboarding",
    "published": []
  },
  {
    "id": "variation:onboarding-import-progress",
    "kind": "variation",
    "route": "/onboarding",
    "source": "onboarding_state",
    "scenario": "onboarding-import-progress",
    "screens": [
      "progress"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered",
    "feature": "onboarding",
    "published": []
  },
  {
    "id": "variation:onboarding-steps",
    "kind": "variation",
    "route": "/onboarding",
    "source": "OnboardingStep",
    "scenario": "onboarding-steps",
    "screens": [
      "step-intro",
      "step-load",
      "step-jlpt",
      "step-apps",
      "step-progress",
      "step-summary"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered",
    "feature": "onboarding",
    "published": [
      {
        "frame": "onboarding-steps--step-jlpt--mobile--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/store-refresh-2487d/onboarding-steps--step-jlpt--mobile-7edc158f.png",
        "uploadedSha256": "7edc158f261aa19365ace68510be4ef201c95acecb7fd2240dd867b2943025f1",
        "uploadedAt": "2026-12-14T17:23:23.617Z"
      }
    ]
  },
  {
    "id": "variation:feedback-form",
    "kind": "variation",
    "route": "/lesson",
    "source": "captureFeedback",
    "scenario": "feedback-form",
    "screens": [
      "lesson-header-report-disabled",
      "feedback-modal-subject",
      "feedback-modal-reasons",
      "feedback-modal-focus",
      "feedback-modal-filled"
    ],
    "viewports": [
      "desktop",
      "mobile",
      "mobile-short"
    ],
    "viewportsReason": "короткая высота 390x400 — класс высотного контракта общей модалки (uwuwu#2435): шапка и pinned footer обязаны остаться в видимой области",
    "status": "covered",
    "feature": "lesson",
    "published": []
  },
  {
    "id": "variation:token-popup",
    "kind": "variation",
    "route": "/phrases",
    "source": "token-popup",
    "scenario": "token-popup",
    "screens": [
      "token-popup-report"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered",
    "feature": "phrases",
    "published": []
  },
  {
    "id": "variation:token-popup-add",
    "kind": "variation",
    "route": "/words/:word",
    "source": "token-popup",
    "scenario": "token-popup-add",
    "screens": [
      "token-popup-add-hidden",
      "token-popup-add-visible",
      "token-popup-add-after"
    ],
    "viewports": [
      "desktop"
    ],
    "viewportsReason": "state proof runs on desktop; mobile popup layout is covered by variation:token-popup",
    "status": "covered",
    "feature": "words",
    "published": [
      {
        "frame": "token-popup-add--token-popup-add-after--desktop--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/task-2456-final/token-popup-add--token-popup-add-after--desktop-7ab6fa64.png",
        "uploadedSha256": "7ab6fa649c282108d26fb36a0d3f2eb25876b593db516c0b021a83fe4610d446",
        "uploadedAt": "2026-12-14T00:17:20.679Z"
      },
      {
        "frame": "token-popup-add--token-popup-add-hidden--desktop--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/task-2456-final/token-popup-add--token-popup-add-hidden--desktop-583b778c.png",
        "uploadedSha256": "583b778c83770457a1fcc79b7f238c4c7b3403331de4e4f5b1a654644c9ea941",
        "uploadedAt": "2026-12-14T00:17:19.121Z"
      },
      {
        "frame": "token-popup-add--token-popup-add-visible--desktop--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/task-2456-final/token-popup-add--token-popup-add-visible--desktop-c57709dd.png",
        "uploadedSha256": "c57709dd384fdd8987f63227710b6e52d971c2ca975e31ec1c4bfa13b6350114",
        "uploadedAt": "2026-12-14T00:17:19.814Z"
      }
    ]
  },
  {
    "id": "variation:phrase-dash",
    "kind": "variation",
    "route": "/phrases",
    "source": "phrase_card_item",
    "scenario": "phrase-dash-run",
    "screens": [
      "phrases-list-clean",
      "lesson-phrase-question-clean"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered",
    "feature": "phrases",
    "published": []
  },
  {
    "id": "variation:acquaintance-word-presentation",
    "kind": "variation",
    "route": "/lesson",
    "source": "AcquaintanceStage",
    "scenario": "lesson-acquaintance-word",
    "screens": [
      "word-presentation"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered",
    "feature": "lesson",
    "published": [
      {
        "frame": "lesson-acquaintance-word--word-presentation--desktop--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/task-2025-r9/lesson-acquaintance-word--word-presentation--desktop-f5debe9f.png",
        "uploadedSha256": "f5debe9f281ede0c943c82bead2bacd355ed4acaccaf2af64389a360ac026eab",
        "uploadedAt": "2026-12-12T15:49:02.456Z"
      },
      {
        "frame": "lesson-acquaintance-word--word-presentation--mobile--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/task-2025-r9/lesson-acquaintance-word--word-presentation--mobile-204ab92c.png",
        "uploadedSha256": "204ab92c8751a98fb80ac10a77dcf4821b1262de689995b6e02f5430244043ba",
        "uploadedAt": "2026-12-12T15:49:06.336Z"
      }
    ]
  },
  {
    "id": "variation:acquaintance-word-reading-agreement",
    "kind": "variation",
    "route": "/lesson",
    "source": "WordSlide",
    "scenario": "lesson-acquaintance-word-reading",
    "screens": [
      "word-presentation"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered",
    "feature": "lesson",
    "published": [
      {
        "frame": "lesson-acquaintance-word-reading--word-presentation--desktop--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/task-1982/lesson-acquaintance-word-reading--word-presentation--desktop-c3149f66.png",
        "uploadedSha256": "c3149f664f2855a8f9bf814ef2b3464dd226cf300101ad031ff1a543edcf6b39",
        "uploadedAt": "2026-12-11T14:20:52.286Z"
      },
      {
        "frame": "lesson-acquaintance-word-reading--word-presentation--mobile--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/task-1982/lesson-acquaintance-word-reading--word-presentation--mobile-f10f6126.png",
        "uploadedSha256": "f10f61269f9b4274266f1225a67182a47358618f0c51670b01878f48d4146820",
        "uploadedAt": "2026-12-11T14:20:53.307Z"
      }
    ]
  },
  {
    "id": "variation:acquaintance-word-audio-front",
    "kind": "variation",
    "route": "/lesson",
    "source": "resolve_audio_front",
    "scenario": "lesson-acquaintance-word",
    "screens": [
      "word-training-audio-front"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered",
    "feature": "lesson",
    "published": [
      {
        "frame": "lesson-acquaintance-word--word-training-audio-front--desktop--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/task-2025-r9/lesson-acquaintance-word--word-training-audio-front--desktop-8a76ed72.png",
        "uploadedSha256": "8a76ed7228a466d921adc310f52850586f43b0cf1015075842b3d2f160304226",
        "uploadedAt": "2026-12-12T15:49:04.282Z"
      },
      {
        "frame": "lesson-acquaintance-word--word-training-audio-front--mobile--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/task-2025-r9/lesson-acquaintance-word--word-training-audio-front--mobile-bdbd8d20.png",
        "uploadedSha256": "bdbd8d20e94f4366fdad129dceb29ffae96b8a21d59fefdc744bdc8bfdc94db5",
        "uploadedAt": "2026-12-12T15:49:08.710Z"
      }
    ]
  },
  {
    "id": "variation:acquaintance-word-fronts",
    "kind": "variation",
    "route": "/lesson",
    "source": "TrainingFrontSlide",
    "scenario": "lesson-acquaintance-word",
    "screens": [
      "word-training-front",
      "word-training-answer"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered",
    "feature": "lesson",
    "published": [
      {
        "frame": "lesson-acquaintance-word--word-training-answer--desktop--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/task-2025-r9/lesson-acquaintance-word--word-training-answer--desktop-bf10355d.png",
        "uploadedSha256": "bf10355dca17927a9281706da5755f49e8b9a3c548973ef92cee951c87fa2404",
        "uploadedAt": "2026-12-12T15:49:03.274Z"
      },
      {
        "frame": "lesson-acquaintance-word--word-training-answer--mobile--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/task-2025-r9/lesson-acquaintance-word--word-training-answer--mobile-c4781251.png",
        "uploadedSha256": "c47812510385030fafb2ba16ac182dc6e9d99ba8f9a33f7a9f045a131aca2f6c",
        "uploadedAt": "2026-12-12T15:49:08.217Z"
      },
      {
        "frame": "lesson-acquaintance-word--word-training-front--desktop--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/task-2025-r9/lesson-acquaintance-word--word-training-front--desktop-4fe27e7e.png",
        "uploadedSha256": "4fe27e7e148c889abcee1d167069d8ca7daa59a718c29fcbb5dc54db755b0c8e",
        "uploadedAt": "2026-12-12T15:49:05.201Z"
      },
      {
        "frame": "lesson-acquaintance-word--word-training-front--mobile--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/task-2025-r9/lesson-acquaintance-word--word-training-front--mobile-c5ee1b3d.png",
        "uploadedSha256": "c5ee1b3d8bd9e65e38718484a1696e718563cde4ee1109d7200c3037e06176bd",
        "uploadedAt": "2026-12-12T15:49:07.565Z"
      }
    ]
  },
  {
    "id": "variation:acquaintance-long-translations",
    "kind": "variation",
    "route": "/lesson",
    "source": "WordTranslations",
    "scenario": "lesson-acquaintance-long-translations",
    "screens": [
      "word-presentation-long"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered",
    "feature": "lesson",
    "published": []
  },
  {
    "id": "variation:acquaintance-kanji-presentation",
    "kind": "variation",
    "route": "/lesson",
    "source": "AcquaintanceSlideData",
    "scenario": "lesson-acquaintance-kanji",
    "screens": [
      "kanji-presentation"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered",
    "feature": "lesson",
    "published": []
  },
  {
    "id": "variation:acquaintance-grammar-answer",
    "kind": "variation",
    "route": "/lesson",
    "source": "grammar_training_front_text",
    "scenario": "lesson-acquaintance-grammar",
    "screens": [
      "grammar-answer"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered",
    "feature": "lesson",
    "published": [
      {
        "frame": "lesson-acquaintance-grammar--grammar-answer--desktop--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/task-2025-r9/lesson-acquaintance-grammar--grammar-answer--desktop-3e6b1dac.png",
        "uploadedSha256": "3e6b1dac5668b3fd1210c95f2466f2e7cd27029c76e33790fb7c57dc61c61f41",
        "uploadedAt": "2026-12-12T15:48:57.435Z"
      },
      {
        "frame": "lesson-acquaintance-grammar--grammar-answer--mobile--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/task-2025-r9/lesson-acquaintance-grammar--grammar-answer--mobile-bfa32665.png",
        "uploadedSha256": "bfa32665d287f8118d96d0b8b30fcd1a08096349c1d278274a066343233fd188",
        "uploadedAt": "2026-12-12T15:49:00.673Z"
      }
    ]
  },
  {
    "id": "variation:acquaintance-grammar-presentation",
    "kind": "variation",
    "route": "/lesson",
    "source": "AcquaintanceStage",
    "scenario": "lesson-acquaintance-grammar",
    "screens": [
      "grammar-presentation",
      "grammar-details"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered",
    "feature": "lesson",
    "published": [
      {
        "frame": "lesson-acquaintance-grammar--grammar-details--desktop--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/task-2025-r9/lesson-acquaintance-grammar--grammar-details--desktop-b035f442.png",
        "uploadedSha256": "b035f4425b2364267c2852e0201dc71b5a4ea6d19fdfd474ae674638a47a26cd",
        "uploadedAt": "2026-12-12T15:48:58.458Z"
      },
      {
        "frame": "lesson-acquaintance-grammar--grammar-details--mobile--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/task-2025-r9/lesson-acquaintance-grammar--grammar-details--mobile-f004d8f8.png",
        "uploadedSha256": "f004d8f8eb1f3308e3a92fb1117cc0939a93e552ec30b9b6e1297dc0ced74d06",
        "uploadedAt": "2026-12-12T15:49:01.224Z"
      },
      {
        "frame": "lesson-acquaintance-grammar--grammar-presentation--desktop--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/task-2025-r9/lesson-acquaintance-grammar--grammar-presentation--desktop-5b65e512.png",
        "uploadedSha256": "5b65e512958c95975f933cf8d69ffe0f2407748ae435b2e8d45d2b87b69b00ca",
        "uploadedAt": "2026-12-12T15:48:56.421Z"
      },
      {
        "frame": "lesson-acquaintance-grammar--grammar-presentation--mobile--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/task-2025-r9/lesson-acquaintance-grammar--grammar-presentation--mobile-abe18b28.png",
        "uploadedSha256": "abe18b28d80e449eb1c2edda7e179128be6b0b3cce97bef978284914af5195aa",
        "uploadedAt": "2026-12-12T15:48:59.919Z"
      }
    ]
  },
  {
    "id": "variation:acquaintance-counter-slide",
    "kind": "variation",
    "route": "/lesson",
    "source": "AcquaintanceSlideData",
    "scenario": "acquaintance-counter-slide",
    "screens": [
      "counter-presentation",
      "counter-training-answer"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered",
    "feature": "lesson",
    "published": [
      {
        "frame": "acquaintance-counter-slide--counter-presentation--desktop--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/task-2025-r9/acquaintance-counter-slide--counter-presentation--desktop-53e0105c.png",
        "uploadedSha256": "53e0105c6aac12bf89106032e6ed01d5a17e568cdf213aae288c872e1c40a145",
        "uploadedAt": "2026-12-12T15:48:40.285Z"
      },
      {
        "frame": "acquaintance-counter-slide--counter-presentation--mobile--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/task-2025-r9/acquaintance-counter-slide--counter-presentation--mobile-018de2bf.png",
        "uploadedSha256": "018de2bf90a6e7185972b2a3fadf5c6715eb59d0a1be1e996326b882940fefc8",
        "uploadedAt": "2026-12-12T15:48:41.540Z"
      },
      {
        "frame": "acquaintance-counter-slide--counter-training-answer--desktop--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/task-2025-r9/acquaintance-counter-slide--counter-training-answer--desktop-b9d7481e.png",
        "uploadedSha256": "b9d7481e08e96bdecf72d132db2ce3d8c0d4c9e66e1de4f95af21469c66cf38e",
        "uploadedAt": "2026-12-12T15:48:40.950Z"
      },
      {
        "frame": "acquaintance-counter-slide--counter-training-answer--mobile--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/task-2025-r9/acquaintance-counter-slide--counter-training-answer--mobile-762066b1.png",
        "uploadedSha256": "762066b11f8497fbc71b95386ee3e5b321e6fad5e573a15c5fd03b597f102060",
        "uploadedAt": "2026-12-12T15:48:42.622Z"
      }
    ]
  },
  {
    "id": "variation:lesson-example",
    "kind": "variation",
    "route": "/lesson",
    "source": "Example",
    "scenario": "lesson-example",
    "screens": [
      "acquaintance-example"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered",
    "feature": "lesson",
    "published": []
  },
  {
    "id": "variation:lesson-example-recall",
    "kind": "variation",
    "route": "/lesson",
    "source": "ExampleRecall",
    "scenario": "lesson-example-recall",
    "screens": [
      "example-question",
      "example-answer"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered",
    "feature": "lesson",
    "published": []
  },
  {
    "id": "variation:lesson-example-audio",
    "kind": "variation",
    "route": "/lesson",
    "source": "lesson-example-audio",
    "scenario": "lesson-example-audio",
    "screens": [
      "example-audio-question"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered",
    "feature": "lesson",
    "published": []
  },
  {
    "id": "variation:lesson-phrase-listen",
    "kind": "variation",
    "route": "/lesson",
    "source": "phrase-audio-player",
    "scenario": "lesson-phrase-listen",
    "screens": [
      "phrase-listen-question",
      "phrase-listen-answer"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered",
    "feature": "lesson",
    "published": []
  },
  {
    "id": "variation:lesson-audio-recall",
    "kind": "variation",
    "route": "/lesson",
    "source": "audio-recall-card-root",
    "scenario": "lesson-audio-recall",
    "screens": [
      "audio-recall-question",
      "audio-recall-answer"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered",
    "feature": "lesson",
    "published": []
  },
  {
    "id": "variation:lesson-quiz-single",
    "kind": "variation",
    "route": "/lesson",
    "source": "QuizVariant",
    "scenario": "lesson-reading-quiz",
    "screens": [
      "quiz-question",
      "quiz-answer"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered",
    "feature": "lesson",
    "published": []
  },
  {
    "id": "variation:lesson-quiz-multi",
    "kind": "variation",
    "route": "/lesson",
    "source": "quiz-option",
    "scenario": "lesson-quiz-multi",
    "screens": [
      "multi-quiz-question",
      "multi-quiz-result"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered",
    "feature": "lesson",
    "published": []
  },
  {
    "id": "variation:lesson-writing-card",
    "kind": "variation",
    "route": "/lesson",
    "source": "Writing",
    "scenario": "lesson-reading-quiz",
    "screens": [
      "writing-card"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered",
    "feature": "lesson",
    "published": []
  },
  {
    "id": "variation:lesson-yesno-result",
    "kind": "variation",
    "route": "/lesson",
    "source": "YesNoResult",
    "scenario": "lesson-yesno-result",
    "screens": [
      "yesno-result",
      "yesno-result-expanded",
      "quiz-result",
      "quiz-result-expanded"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered",
    "feature": "lesson",
    "published": []
  },
  {
    "id": "variation:counters-lesson",
    "kind": "variation",
    "route": "/lesson",
    "source": "lesson-complete-screen",
    "scenario": "counters-lesson",
    "screens": [
      "home-before",
      "lesson-complete",
      "home-after"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered",
    "feature": "lesson",
    "published": [
      {
        "frame": "counters-lesson--home-before--desktop--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2487-doc/counters-lesson--home-before--desktop-e14e8690.png",
        "uploadedSha256": "e14e8690a9992e91299d7582e2dd4c39fe947b8733f826f117ef85097cab88fe",
        "uploadedAt": "2026-12-14T17:17:15.604Z"
      },
      {
        "frame": "counters-lesson--lesson-complete--desktop--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2487-doc/counters-lesson--lesson-complete--desktop-14f24c73.png",
        "uploadedSha256": "14f24c7327e95b470ea921839d4da27b6963ead6b7238ba4e8a130a622f50a89",
        "uploadedAt": "2026-12-14T17:17:16.807Z"
      },
      {
        "frame": "counters-lesson--home-after--desktop--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2487-doc/counters-lesson--home-after--desktop-a997123e.png",
        "uploadedSha256": "a997123ee2c9309066b6e19514abdbcdd9b8083a4e9ce2590125d807fd408832",
        "uploadedAt": "2026-12-14T17:17:17.844Z"
      },
      {
        "frame": "counters-lesson--home-before--mobile--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2487-doc/counters-lesson--home-before--mobile-879ed22d.png",
        "uploadedSha256": "879ed22dbc1fad7ce99b198a8ed6e103608d2a36c1c445adecd5a8c5969debaa",
        "uploadedAt": "2026-12-14T17:17:18.424Z"
      },
      {
        "frame": "counters-lesson--lesson-complete--mobile--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2487-doc/counters-lesson--lesson-complete--mobile-8d15f91a.png",
        "uploadedSha256": "8d15f91a026d27fa25032082d8f74b3b4e72399787d577672cbe6dc6c733c2ab",
        "uploadedAt": "2026-12-14T17:17:19.439Z"
      },
      {
        "frame": "counters-lesson--home-after--mobile--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2487-doc/counters-lesson--home-after--mobile-55ea1d45.png",
        "uploadedSha256": "55ea1d451faff036f2ad215c0b359a69e099e5803cd8d7b21ccb9a41789248ce",
        "uploadedAt": "2026-12-14T17:17:20.270Z"
      }
    ]
  },
  {
    "id": "variation:lesson-counter-pack",
    "kind": "variation",
    "route": "/lesson",
    "source": "CounterBindings",
    "scenario": "lesson-counter-pack",
    "screens": [
      "pack-front",
      "pack-answer",
      "pack-answer-table"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered",
    "feature": "lesson",
    "published": []
  },
  {
    "id": "variation:lesson-complete",
    "kind": "variation",
    "route": "/lesson",
    "source": "LessonCompleteScreen",
    "scenario": "lesson-unification",
    "screens": [
      "lesson-complete"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered",
    "feature": "lesson",
    "published": [
      {
        "frame": "lesson-unification--lesson-complete--desktop--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/store-refresh-2487c/lesson-unification--lesson-complete--desktop-f81aa1f7.png",
        "uploadedSha256": "f81aa1f7f926e6e79c5237cded668f3700f45dd4eb96cc884e9e1d2de76fc8ff",
        "uploadedAt": "2026-12-14T17:19:42.844Z"
      },
      {
        "frame": "lesson-unification--lesson-complete--mobile--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/store-refresh-2487c/lesson-unification--lesson-complete--mobile-17b3064b.png",
        "uploadedSha256": "17b3064ba79cbe937e2a52de040feaed333563cd025225f9d8c668075171f5c4",
        "uploadedAt": "2026-12-14T17:19:45.538Z"
      }
    ]
  },
  {
    "id": "variation:lesson-review-body-quiz",
    "kind": "variation",
    "route": "/lesson",
    "source": "quiz-option",
    "scenario": "lesson-review-body",
    "screens": [
      "review-body-quiz-*"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered",
    "feature": "lesson",
    "published": [
      {
        "frame": "lesson-review-body--review-body-quiz-1--desktop--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/uwuwu-1768/lesson-review-body--review-body-quiz-1--desktop-dafb8130.png",
        "uploadedSha256": "dafb8130e55c09bd3a238b130b04e07cccde472cd4929c84ed12d42271ef28f7",
        "uploadedAt": "2026-12-01T17:39:21.171Z"
      },
      {
        "frame": "lesson-review-body--review-body-quiz-13--mobile--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/uwuwu-1768/lesson-review-body--review-body-quiz-13--mobile-c6fa5794.png",
        "uploadedSha256": "c6fa57949b3104997d3ad4e3646bb45c28ef1f3246e0322f79fc92f2e042cc18",
        "uploadedAt": "2026-12-01T10:58:35.584Z"
      },
      {
        "frame": "lesson-review-body--review-body-quiz-14--mobile--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/uwuwu-1768/lesson-review-body--review-body-quiz-14--mobile-0d3c3a83.png",
        "uploadedSha256": "0d3c3a838704f8196f3504c04b310884abfd5f43b03d92b7323082a8ba1ccb4d",
        "uploadedAt": "2026-12-01T10:58:36.438Z"
      },
      {
        "frame": "lesson-review-body--review-body-quiz-18--mobile--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/uwuwu-1768/lesson-review-body--review-body-quiz-18--mobile-b322065b.png",
        "uploadedSha256": "b322065b3e7d266ef01674c5f70b0b8a4828c91dbdd56eb82d9e7773f41d7557",
        "uploadedAt": "2026-12-01T10:58:39.794Z"
      },
      {
        "frame": "lesson-review-body--review-body-quiz-2--desktop--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/uwuwu-1768/lesson-review-body--review-body-quiz-2--desktop-7b0f67e6.png",
        "uploadedSha256": "7b0f67e684e2b02a35229759fcea7834d7276099dcf70ab6c7ced96f5210d227",
        "uploadedAt": "2026-12-01T17:39:21.943Z"
      },
      {
        "frame": "lesson-review-body--review-body-quiz-4--mobile--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/uwuwu-1768/lesson-review-body--review-body-quiz-4--mobile-d5b9ca9a.png",
        "uploadedSha256": "d5b9ca9af07a890c195d50dde85b74442c8a7217f4a6f8babdad5048e3641085",
        "uploadedAt": "2026-12-01T10:58:27.806Z"
      },
      {
        "frame": "lesson-review-body--review-body-quiz-6--mobile--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/uwuwu-1768/lesson-review-body--review-body-quiz-6--mobile-7a6e9a82.png",
        "uploadedSha256": "7a6e9a8233e0ca339d246f4fa624bddef529f9ef04467497349a9fe7312f4ea8",
        "uploadedAt": "2026-12-01T10:58:29.620Z"
      },
      {
        "frame": "lesson-review-body--review-body-quiz-8--mobile--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/uwuwu-1768/lesson-review-body--review-body-quiz-8--mobile-c8c29e78.png",
        "uploadedSha256": "c8c29e78d2a8d1b40a853e3beea7ff20eea568b2aa9a8827e7fe8fe4487f3a81",
        "uploadedAt": "2026-12-01T10:58:31.228Z"
      },
      {
        "frame": "lesson-review-body--review-body-quiz-9--mobile--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/uwuwu-1768/lesson-review-body--review-body-quiz-9--mobile-899ff372.png",
        "uploadedSha256": "899ff3724d917012d0e8c11182a7b7dadf95592cc66df9aa102786b3a4415b7b",
        "uploadedAt": "2026-12-01T10:58:31.986Z"
      }
    ]
  },
  {
    "id": "variation:lesson-review-body-normal",
    "kind": "variation",
    "route": "/lesson",
    "source": "lesson-show-answer-btn",
    "scenario": "lesson-review-body",
    "screens": [
      "review-body-normal-*"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered",
    "feature": "lesson",
    "published": [
      {
        "frame": "lesson-review-body--review-body-normal-1--mobile--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/uwuwu-1768/lesson-review-body--review-body-normal-1--mobile-1c565f99.png",
        "uploadedSha256": "1c565f995331a4319c2b7371fed15e52516b378869a4054ea00092aa0a1bff95",
        "uploadedAt": "2026-12-01T17:39:23.598Z"
      },
      {
        "frame": "lesson-review-body--review-body-normal-10--mobile--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/uwuwu-1768/lesson-review-body--review-body-normal-10--mobile-ae05d48a.png",
        "uploadedSha256": "ae05d48ade5082d747bdf2d06cf31ad5b9974652f8bb89aea6bf3706998e1cae",
        "uploadedAt": "2026-12-01T10:58:32.784Z"
      },
      {
        "frame": "lesson-review-body--review-body-normal-11--mobile--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/uwuwu-1768/lesson-review-body--review-body-normal-11--mobile-47fd16b7.png",
        "uploadedSha256": "47fd16b717c3e9970c384ddaacfd433d56949a5e5291224ba56d357f81bcfc36",
        "uploadedAt": "2026-12-01T10:58:33.931Z"
      },
      {
        "frame": "lesson-review-body--review-body-normal-12--mobile--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/uwuwu-1768/lesson-review-body--review-body-normal-12--mobile-86752960.png",
        "uploadedSha256": "86752960c9c310f02d66cb6b97756ab9cd4b97152722b70e36421987b6966243",
        "uploadedAt": "2026-12-01T10:58:34.780Z"
      },
      {
        "frame": "lesson-review-body--review-body-normal-17--mobile--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/uwuwu-1768/lesson-review-body--review-body-normal-17--mobile-310d9c1c.png",
        "uploadedSha256": "310d9c1c6e069540ff1932a177df7eaa2e2859d0b9d08f445b9cac02ddc9d00f",
        "uploadedAt": "2026-12-01T10:58:39.075Z"
      },
      {
        "frame": "lesson-review-body--review-body-normal-2--mobile--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/uwuwu-1768/lesson-review-body--review-body-normal-2--mobile-fbd9b732.png",
        "uploadedSha256": "fbd9b732ed8073241460898bbdd7e2d8152d2c66da8b014501fb1d1e252c11dc",
        "uploadedAt": "2026-12-01T10:58:25.877Z"
      },
      {
        "frame": "lesson-review-body--review-body-normal-20--mobile--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/uwuwu-1768/lesson-review-body--review-body-normal-20--mobile-cdfb1bc5.png",
        "uploadedSha256": "cdfb1bc5cbcce924daf4222d79f9bec8a52108ecd9f6725c3d972fc73c14e021",
        "uploadedAt": "2026-12-01T10:58:40.470Z"
      },
      {
        "frame": "lesson-review-body--review-body-normal-7--mobile--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/uwuwu-1768/lesson-review-body--review-body-normal-7--mobile-876e4378.png",
        "uploadedSha256": "876e43781c58b99c309e7ba2a7209c5ef8baca0dcd34ea857b5ecd22658a24c3",
        "uploadedAt": "2026-12-01T10:58:30.449Z"
      }
    ]
  },
  {
    "id": "variation:lesson-review-body-yesno",
    "kind": "variation",
    "route": "/lesson",
    "source": "yesno-yes-btn",
    "scenario": "lesson-review-body",
    "screens": [
      "review-body-yesno-*"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered",
    "feature": "lesson",
    "published": []
  },
  {
    "id": "variation:lesson-review-body-audio-recall",
    "kind": "variation",
    "route": "/lesson",
    "source": "audio-recall-card-root",
    "scenario": "lesson-audio-recall",
    "screens": [
      "audio-recall-question",
      "audio-recall-answer"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered",
    "feature": "lesson",
    "published": []
  },
  {
    "id": "variation:lesson-review-body-counter-bindings",
    "kind": "variation",
    "route": "/lesson",
    "source": "counter-binding-front",
    "scenario": "lesson-counter-pack",
    "screens": [
      "pack-front"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered",
    "feature": "lesson",
    "published": []
  },
  {
    "id": "variation:lesson-review-body-writing",
    "kind": "variation",
    "route": "/lesson",
    "source": "kanji-drawing-canvas",
    "scenario": "lesson-reading-quiz",
    "screens": [
      "writing-card"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered",
    "feature": "lesson",
    "published": []
  },
  {
    "id": "variation:lesson-card-reversed",
    "kind": "variation",
    "route": "/lesson",
    "source": "LessonCardView::Reversed",
    "scenario": "lesson-card-reversed",
    "screens": [
      "card-reversed-front",
      "card-reversed-answer"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered",
    "feature": "lesson",
    "published": []
  },
  {
    "id": "variation:lesson-card-grammar-mutated",
    "kind": "variation",
    "route": "/lesson",
    "source": "LessonCardView::GrammarMutated",
    "scenario": "lesson-grammar-mutated",
    "screens": [
      "grammar-mutated-front",
      "grammar-mutated-answer"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered",
    "feature": "lesson",
    "published": [
      {
        "frame": "lesson-grammar-mutated--grammar-mutated-answer--desktop--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/task2103/lesson-grammar-mutated--grammar-mutated-answer--desktop-182194f1.png",
        "uploadedSha256": "182194f1cdef47738adff33b4a566cae5a196ca71c8ebffd292fad931cb77c62",
        "uploadedAt": "2026-12-10T23:41:43.180Z"
      },
      {
        "frame": "lesson-grammar-mutated--grammar-mutated-answer--mobile--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/task2103/lesson-grammar-mutated--grammar-mutated-answer--mobile-cfcc74bd.png",
        "uploadedSha256": "cfcc74bd0514ac7a25e2a0c87f53e4f6a5f5a88db0158b8c9457cc151147c0de",
        "uploadedAt": "2026-12-10T23:41:44.614Z"
      },
      {
        "frame": "lesson-grammar-mutated--grammar-mutated-front--desktop--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/task2103/lesson-grammar-mutated--grammar-mutated-front--desktop-34d07de3.png",
        "uploadedSha256": "34d07de3071009f4221a6267a9ad7a2b528526f84b2f87e0c713daa9969f1712",
        "uploadedAt": "2026-12-10T23:41:42.534Z"
      },
      {
        "frame": "lesson-grammar-mutated--grammar-mutated-front--mobile--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/task2103/lesson-grammar-mutated--grammar-mutated-front--mobile-77d2f3cb.png",
        "uploadedSha256": "77d2f3cb139c90e8a7ddf246599ca4bfed51e8c8458fc220d3b7960c9a63a82c",
        "uploadedAt": "2026-12-10T23:41:43.858Z"
      }
    ]
  },
  {
    "id": "variation:lesson-grammar-quiz",
    "kind": "variation",
    "route": "/lesson",
    "source": "QuizVariant::Grammar",
    "scenario": "lesson-grammar-quiz",
    "screens": [
      "grammar-quiz-question",
      "grammar-quiz-answer"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered",
    "feature": "lesson",
    "published": [
      {
        "frame": "lesson-grammar-quiz--grammar-quiz-answer--desktop--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/task2103/lesson-grammar-quiz--grammar-quiz-answer--desktop-e7cfe671.png",
        "uploadedSha256": "e7cfe671d00139875526b36dfd15faf6b12e6f84d80e621a59914f74cfa231a7",
        "uploadedAt": "2026-12-10T23:41:45.936Z"
      },
      {
        "frame": "lesson-grammar-quiz--grammar-quiz-answer--mobile--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/task2103/lesson-grammar-quiz--grammar-quiz-answer--mobile-6f9c73d9.png",
        "uploadedSha256": "6f9c73d92ae2b5bafcfe3fdbd3b3a1b17cbc8135a56e25aad94910d62aff7a30",
        "uploadedAt": "2026-12-10T23:41:47.779Z"
      },
      {
        "frame": "lesson-grammar-quiz--grammar-quiz-question--desktop--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/task2103/lesson-grammar-quiz--grammar-quiz-question--desktop-b513c11f.png",
        "uploadedSha256": "b513c11f238abd32d732b62274241d0d20a072d6ea6a05736e54060102a8d473",
        "uploadedAt": "2026-12-10T23:41:45.226Z"
      },
      {
        "frame": "lesson-grammar-quiz--grammar-quiz-question--mobile--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/task2103/lesson-grammar-quiz--grammar-quiz-question--mobile-ff49a6b5.png",
        "uploadedSha256": "ff49a6b5b4f8bbaa731de871c920c8aed77016a048ad2ffb957dc2fe8f5d9ec8",
        "uploadedAt": "2026-12-10T23:41:46.972Z"
      }
    ]
  },
  {
    "id": "variation:words-filters-inbox",
    "kind": "variation",
    "route": "/words",
    "source": "card_list_page",
    "scenario": null,
    "screens": [
      "words-filters",
      "words-inbox"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "excluded",
    "feature": "words",
    "published": [],
    "exclusion": {
      "code": "owner-question",
      "reason": "сценарий words снимает только words/words-full, сценарий sets — sets-filters; экраны words-filters/words-inbox нигде не испускаются — исключено до появления сценария (uwuwu#1691)",
      "source": "card_list_page"
    }
  },
  {
    "id": "variation:sets-import-empty",
    "kind": "variation",
    "route": "/sets",
    "source": "sets-import-drawer",
    "scenario": null,
    "screens": [
      "sets-import-empty"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "excluded",
    "feature": "sets",
    "published": [],
    "exclusion": {
      "code": "owner-question",
      "reason": "сценарий sets снимает sets-import-found, но не пустое состояние импорта; экрана sets-import-empty нет ни в одном сценарии — исключено до появления сценария (uwuwu#1691)",
      "source": "sets-import-drawer"
    }
  },
  {
    "id": "variation:grammar-practice-answer-complete",
    "kind": "variation",
    "route": "/grammar/:id",
    "source": "grammar-practice-complete",
    "scenario": "grammar-detail",
    "screens": [
      "grammar-practice-answer",
      "grammar-practice-answer-correct",
      "grammar-practice-complete"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered",
    "feature": "grammar",
    "published": [
      {
        "frame": "grammar-detail--grammar-practice-answer--desktop--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/task-2025-r9/grammar-detail--grammar-practice-answer--desktop-6f8f2511.png",
        "uploadedSha256": "6f8f2511c41bcf99cac15698b42347bbfdbf63a596f2f1cce9e3ce4e6986cb93",
        "uploadedAt": "2026-12-12T15:48:46.202Z"
      },
      {
        "frame": "grammar-detail--grammar-practice-answer--mobile--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/task-2025-r9/grammar-detail--grammar-practice-answer--mobile-a2bcd9ee.png",
        "uploadedSha256": "a2bcd9ee25be232ebfe8b95d9aec13103d3df493fdf295f1dff553cb8cd929ea",
        "uploadedAt": "2026-12-12T15:48:51.400Z"
      },
      {
        "frame": "grammar-detail--grammar-practice-answer-correct--desktop--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/task-2025-r9/grammar-detail--grammar-practice-answer-correct--desktop-848f5e09.png",
        "uploadedSha256": "848f5e09aebc79daf95d57139faa4758e137794bbd137ccedfc4356669ed8960",
        "uploadedAt": "2026-12-12T15:48:45.401Z"
      },
      {
        "frame": "grammar-detail--grammar-practice-answer-correct--mobile--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/task-2025-r9/grammar-detail--grammar-practice-answer-correct--mobile-9910d994.png",
        "uploadedSha256": "9910d99447392b7ecf65057d74732372e68ccb92b217d0d31f6c5cdfbca1191e",
        "uploadedAt": "2026-12-12T15:48:52.057Z"
      },
      {
        "frame": "grammar-detail--grammar-practice-complete--desktop--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/task-2025-r9/grammar-detail--grammar-practice-complete--desktop-b0b71180.png",
        "uploadedSha256": "b0b71180aea03bb334da642cd5c70af6334ee1ab46a9a9bbc585f9678717fa4f",
        "uploadedAt": "2026-12-12T15:48:47.024Z"
      },
      {
        "frame": "grammar-detail--grammar-practice-complete--mobile--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/task-2025-r9/grammar-detail--grammar-practice-complete--mobile-8992abdd.png",
        "uploadedSha256": "8992abdd178c60b82e69091a0fde5cd7cba29401172fd0e4ca6b02b930ab25a5",
        "uploadedAt": "2026-12-12T15:48:53.029Z"
      }
    ]
  },
  {
    "id": "surface:download-consent",
    "kind": "surface",
    "route": null,
    "source": "ResourceDownloadConsent",
    "scenario": "consent",
    "screens": [
      "consent-screen"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered",
    "feature": "auth",
    "published": []
  },
  {
    "id": "surface:lesson-empty",
    "kind": "surface",
    "route": "/lesson",
    "source": "LessonEmptyState",
    "scenario": "lesson-empty",
    "screens": [
      "lesson-empty"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered",
    "feature": "lesson",
    "published": [
      {
        "frame": "lesson-empty--lesson-empty--desktop--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/task-2262-pr2/lesson-empty--lesson-empty--desktop-74affc2c.png",
        "uploadedSha256": "74affc2c0ec882d42d1edfb7c3443a1d3c7cd5750a4ebf3ed80cb1fb4925e16a",
        "uploadedAt": "2026-12-11T08:56:41.757Z"
      },
      {
        "frame": "lesson-empty--lesson-empty--mobile--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/task-2262-pr2/lesson-empty--lesson-empty--mobile-d6b2099b.png",
        "uploadedSha256": "d6b2099b693aa85a00eaba09fe5ea9dcb6668d91177bd4d923ea26ae7573c26f",
        "uploadedAt": "2026-12-11T08:56:42.816Z"
      }
    ]
  },
  {
    "id": "surface:lists-empty",
    "kind": "surface",
    "route": "/words",
    "source": "is_empty",
    "scenario": "lists-empty",
    "screens": [
      "words-empty"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered",
    "feature": "words",
    "published": []
  },
  {
    "id": "excluded:kanji-animation",
    "kind": "variation",
    "route": "/kanji/:id",
    "source": "kanji_frames",
    "scenario": null,
    "screens": [],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "excluded",
    "feature": "kanji",
    "published": [],
    "exclusion": {
      "code": "animation",
      "reason": "исключено словом владельца 26.11"
    }
  },
  {
    "id": "excluded:loading-overlay",
    "kind": "surface",
    "route": null,
    "source": "LoadingOverlay",
    "scenario": null,
    "screens": [],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "excluded",
    "feature": "home",
    "published": [],
    "exclusion": {
      "code": "loading",
      "reason": "исключено словом владельца 26.11"
    }
  },
  {
    "id": "excluded:load-error",
    "kind": "surface",
    "route": null,
    "source": "LoadErrorScreen",
    "scenario": null,
    "screens": [],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "excluded",
    "feature": "home",
    "published": [],
    "exclusion": {
      "code": "error",
      "reason": "исключено словом владельца 26.11"
    }
  },
  {
    "id": "excluded:tauri-native-file",
    "kind": "surface",
    "route": null,
    "source": "native_file_button",
    "scenario": null,
    "screens": [],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "excluded",
    "feature": "words",
    "published": [],
    "exclusion": {
      "code": "tauri-only",
      "reason": "нативная ветка недостижима в браузерной сборке",
      "source": "native_file_button"
    }
  },
  {
    "id": "excluded:tauri-oauth-buttons",
    "kind": "surface",
    "route": "/login",
    "source": "oauth_buttons",
    "scenario": null,
    "screens": [],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "excluded",
    "feature": "auth",
    "published": [],
    "exclusion": {
      "code": "tauri-only",
      "reason": "нативные OAuth-кнопки недоступны в браузерной сборке",
      "source": "oauth_buttons"
    }
  },
  {
    "id": "excluded:tauri-ocr-device-ai",
    "kind": "variation",
    "route": "/words",
    "source": "ocr_device_ai",
    "scenario": null,
    "screens": [],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "excluded",
    "feature": "words",
    "published": [],
    "exclusion": {
      "code": "tauri-only",
      "reason": "нативный OCR через device-ai недоступен в браузерной сборке",
      "source": "ocr_device_ai"
    }
  },
  {
    "id": "excluded:grammar-practice-mode",
    "kind": "variation",
    "route": "/lesson",
    "source": "grammar_practice_lesson_mode",
    "scenario": null,
    "screens": [],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "excluded",
    "feature": "grammar",
    "published": [],
    "exclusion": {
      "code": "feature-off",
      "reason": "режим под выключенным флагом; обязателен при включении",
      "source": "grammar_practice_lesson_mode"
    }
  }
];

/** Published CDN links keyed by full frame key. */
export const publishedByFrame: Record<
  string,
  { url: string; uploadedSha256: string; uploadedAt: string }
> = {
  "home--home--desktop--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/store-refresh-2487c/home--home--desktop-3e7b4592.png",
    "uploadedSha256": "3e7b4592be1dc34db338d18288bcdd07c6592815cc159ee4f35332106b420c56",
    "uploadedAt": "2026-12-14T17:19:38.071Z"
  },
  "home--home--mobile--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/store-refresh-2487c/home--home--mobile-23af5d63.png",
    "uploadedSha256": "23af5d63cdfc36dfee98eabae2eaa3fbc0f8c4f1abb42360a2f00211e2ad3eef",
    "uploadedAt": "2026-12-14T17:19:39.311Z"
  },
  "grammar-detail--grammar-detail-overview--desktop--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/task-2025-r9/grammar-detail--grammar-detail-overview--desktop-05481235.png",
    "uploadedSha256": "054812358010390163625656e5e4922c6d4e3fa7c2bdf00a9f91d38d689ecf62",
    "uploadedAt": "2026-12-12T15:48:43.792Z"
  },
  "grammar-detail--grammar-detail-overview--mobile--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/task-2025-r9/grammar-detail--grammar-detail-overview--mobile-61249454.png",
    "uploadedSha256": "612494542eb3f3fb94e7f04ae72d2231f14362cbb556541499ae1903034f80e0",
    "uploadedAt": "2026-12-12T15:48:48.522Z"
  },
  "lesson-unification--acquaintance-presentation--desktop--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/store-refresh-2487c/lesson-unification--acquaintance-presentation--desktop-c55f534e.png",
    "uploadedSha256": "c55f534e00db700671795abc52b66e359570f8c7e8fe10627b62f7f0b0189e8b",
    "uploadedAt": "2026-12-14T17:19:40.543Z"
  },
  "lesson-unification--acquaintance-training-answer-1--desktop--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/store-refresh-2487c/lesson-unification--acquaintance-training-answer-1--desktop-2db346b4.png",
    "uploadedSha256": "2db346b496496c4a30b716a1bc9fc6ce1c612240b6a7d1a7bd463287b958284f",
    "uploadedAt": "2026-12-14T17:19:41.408Z"
  },
  "lesson-unification--acquaintance-training-answer-2--desktop--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/store-refresh-2487c/lesson-unification--acquaintance-training-answer-2--desktop-80b47420.png",
    "uploadedSha256": "80b47420061b6c891f408f7c26ce7910d49c07a26d3ff10fb59689d0618ce4b6",
    "uploadedAt": "2026-12-14T17:19:42.058Z"
  },
  "lesson-unification--lesson-complete--desktop--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/store-refresh-2487c/lesson-unification--lesson-complete--desktop-f81aa1f7.png",
    "uploadedSha256": "f81aa1f7f926e6e79c5237cded668f3700f45dd4eb96cc884e9e1d2de76fc8ff",
    "uploadedAt": "2026-12-14T17:19:42.844Z"
  },
  "lesson-unification--acquaintance-presentation--mobile--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/store-refresh-2487c/lesson-unification--acquaintance-presentation--mobile-e30f2b25.png",
    "uploadedSha256": "e30f2b253b97426132797eb27dba0cb212f3a6b9423382851e7970ccf426ac01",
    "uploadedAt": "2026-12-14T17:19:43.825Z"
  },
  "lesson-unification--acquaintance-training-answer-1--mobile--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/store-refresh-2487c/lesson-unification--acquaintance-training-answer-1--mobile-e8571f92.png",
    "uploadedSha256": "e8571f92862a970ff3e71521b2d7e424200dc5a7f2ab752e4f94a15cabbfa0a9",
    "uploadedAt": "2026-12-14T17:19:44.409Z"
  },
  "lesson-unification--acquaintance-training-answer-2--mobile--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/store-refresh-2487c/lesson-unification--acquaintance-training-answer-2--mobile-3af44cab.png",
    "uploadedSha256": "3af44cabf2380139a53f771559a195b4d268c52db83d51eed6a650e4ce583fa6",
    "uploadedAt": "2026-12-14T17:19:44.930Z"
  },
  "lesson-unification--lesson-complete--mobile--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/store-refresh-2487c/lesson-unification--lesson-complete--mobile-17b3064b.png",
    "uploadedSha256": "17b3064ba79cbe937e2a52de040feaed333563cd025225f9d8c668075171f5c4",
    "uploadedAt": "2026-12-14T17:19:45.538Z"
  },
  "grammar-detail--grammar-delete-modal--desktop--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/task-2025-r9/grammar-detail--grammar-delete-modal--desktop-dfe62dd9.png",
    "uploadedSha256": "dfe62dd9f9b2e09239cfcebd14a4bb0b6c7aa53e2c75eefb09bd613b37b55de9",
    "uploadedAt": "2026-12-12T15:48:47.543Z"
  },
  "grammar-detail--grammar-delete-modal--mobile--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/task-2025-r9/grammar-detail--grammar-delete-modal--mobile-a14d5f43.png",
    "uploadedSha256": "a14d5f4347ba54a5600a04212074683a9cab7209aebb59a8bc2a5526a442dbaf",
    "uploadedAt": "2026-12-12T15:48:53.670Z"
  },
  "grammar-detail--grammar-practice-question--desktop--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/task-2025-r9/grammar-detail--grammar-practice-question--desktop-8c3231a3.png",
    "uploadedSha256": "8c3231a3473004ee80034b45a794c8f08aae128f861d371e6548a0a6fd987d8d",
    "uploadedAt": "2026-12-12T15:48:44.506Z"
  },
  "grammar-detail--grammar-practice-question--mobile--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/task-2025-r9/grammar-detail--grammar-practice-question--mobile-68ba3e51.png",
    "uploadedSha256": "68ba3e51aa2a14e8080b73950450dfb0c0ffd410a55c166a49ea4af3222c3c46",
    "uploadedAt": "2026-12-12T15:48:49.118Z"
  },
  "onboarding-steps--step-jlpt--mobile--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/store-refresh-2487d/onboarding-steps--step-jlpt--mobile-7edc158f.png",
    "uploadedSha256": "7edc158f261aa19365ace68510be4ef201c95acecb7fd2240dd867b2943025f1",
    "uploadedAt": "2026-12-14T17:23:23.617Z"
  },
  "token-popup-add--token-popup-add-after--desktop--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/task-2456-final/token-popup-add--token-popup-add-after--desktop-7ab6fa64.png",
    "uploadedSha256": "7ab6fa649c282108d26fb36a0d3f2eb25876b593db516c0b021a83fe4610d446",
    "uploadedAt": "2026-12-14T00:17:20.679Z"
  },
  "token-popup-add--token-popup-add-hidden--desktop--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/task-2456-final/token-popup-add--token-popup-add-hidden--desktop-583b778c.png",
    "uploadedSha256": "583b778c83770457a1fcc79b7f238c4c7b3403331de4e4f5b1a654644c9ea941",
    "uploadedAt": "2026-12-14T00:17:19.121Z"
  },
  "token-popup-add--token-popup-add-visible--desktop--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/task-2456-final/token-popup-add--token-popup-add-visible--desktop-c57709dd.png",
    "uploadedSha256": "c57709dd384fdd8987f63227710b6e52d971c2ca975e31ec1c4bfa13b6350114",
    "uploadedAt": "2026-12-14T00:17:19.814Z"
  },
  "lesson-acquaintance-word--word-presentation--desktop--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/task-2025-r9/lesson-acquaintance-word--word-presentation--desktop-f5debe9f.png",
    "uploadedSha256": "f5debe9f281ede0c943c82bead2bacd355ed4acaccaf2af64389a360ac026eab",
    "uploadedAt": "2026-12-12T15:49:02.456Z"
  },
  "lesson-acquaintance-word--word-presentation--mobile--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/task-2025-r9/lesson-acquaintance-word--word-presentation--mobile-204ab92c.png",
    "uploadedSha256": "204ab92c8751a98fb80ac10a77dcf4821b1262de689995b6e02f5430244043ba",
    "uploadedAt": "2026-12-12T15:49:06.336Z"
  },
  "lesson-acquaintance-word-reading--word-presentation--desktop--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/task-1982/lesson-acquaintance-word-reading--word-presentation--desktop-c3149f66.png",
    "uploadedSha256": "c3149f664f2855a8f9bf814ef2b3464dd226cf300101ad031ff1a543edcf6b39",
    "uploadedAt": "2026-12-11T14:20:52.286Z"
  },
  "lesson-acquaintance-word-reading--word-presentation--mobile--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/task-1982/lesson-acquaintance-word-reading--word-presentation--mobile-f10f6126.png",
    "uploadedSha256": "f10f61269f9b4274266f1225a67182a47358618f0c51670b01878f48d4146820",
    "uploadedAt": "2026-12-11T14:20:53.307Z"
  },
  "lesson-acquaintance-word--word-training-audio-front--desktop--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/task-2025-r9/lesson-acquaintance-word--word-training-audio-front--desktop-8a76ed72.png",
    "uploadedSha256": "8a76ed7228a466d921adc310f52850586f43b0cf1015075842b3d2f160304226",
    "uploadedAt": "2026-12-12T15:49:04.282Z"
  },
  "lesson-acquaintance-word--word-training-audio-front--mobile--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/task-2025-r9/lesson-acquaintance-word--word-training-audio-front--mobile-bdbd8d20.png",
    "uploadedSha256": "bdbd8d20e94f4366fdad129dceb29ffae96b8a21d59fefdc744bdc8bfdc94db5",
    "uploadedAt": "2026-12-12T15:49:08.710Z"
  },
  "lesson-acquaintance-word--word-training-answer--desktop--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/task-2025-r9/lesson-acquaintance-word--word-training-answer--desktop-bf10355d.png",
    "uploadedSha256": "bf10355dca17927a9281706da5755f49e8b9a3c548973ef92cee951c87fa2404",
    "uploadedAt": "2026-12-12T15:49:03.274Z"
  },
  "lesson-acquaintance-word--word-training-answer--mobile--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/task-2025-r9/lesson-acquaintance-word--word-training-answer--mobile-c4781251.png",
    "uploadedSha256": "c47812510385030fafb2ba16ac182dc6e9d99ba8f9a33f7a9f045a131aca2f6c",
    "uploadedAt": "2026-12-12T15:49:08.217Z"
  },
  "lesson-acquaintance-word--word-training-front--desktop--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/task-2025-r9/lesson-acquaintance-word--word-training-front--desktop-4fe27e7e.png",
    "uploadedSha256": "4fe27e7e148c889abcee1d167069d8ca7daa59a718c29fcbb5dc54db755b0c8e",
    "uploadedAt": "2026-12-12T15:49:05.201Z"
  },
  "lesson-acquaintance-word--word-training-front--mobile--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/task-2025-r9/lesson-acquaintance-word--word-training-front--mobile-c5ee1b3d.png",
    "uploadedSha256": "c5ee1b3d8bd9e65e38718484a1696e718563cde4ee1109d7200c3037e06176bd",
    "uploadedAt": "2026-12-12T15:49:07.565Z"
  },
  "lesson-acquaintance-grammar--grammar-answer--desktop--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/task-2025-r9/lesson-acquaintance-grammar--grammar-answer--desktop-3e6b1dac.png",
    "uploadedSha256": "3e6b1dac5668b3fd1210c95f2466f2e7cd27029c76e33790fb7c57dc61c61f41",
    "uploadedAt": "2026-12-12T15:48:57.435Z"
  },
  "lesson-acquaintance-grammar--grammar-answer--mobile--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/task-2025-r9/lesson-acquaintance-grammar--grammar-answer--mobile-bfa32665.png",
    "uploadedSha256": "bfa32665d287f8118d96d0b8b30fcd1a08096349c1d278274a066343233fd188",
    "uploadedAt": "2026-12-12T15:49:00.673Z"
  },
  "lesson-acquaintance-grammar--grammar-details--desktop--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/task-2025-r9/lesson-acquaintance-grammar--grammar-details--desktop-b035f442.png",
    "uploadedSha256": "b035f4425b2364267c2852e0201dc71b5a4ea6d19fdfd474ae674638a47a26cd",
    "uploadedAt": "2026-12-12T15:48:58.458Z"
  },
  "lesson-acquaintance-grammar--grammar-details--mobile--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/task-2025-r9/lesson-acquaintance-grammar--grammar-details--mobile-f004d8f8.png",
    "uploadedSha256": "f004d8f8eb1f3308e3a92fb1117cc0939a93e552ec30b9b6e1297dc0ced74d06",
    "uploadedAt": "2026-12-12T15:49:01.224Z"
  },
  "lesson-acquaintance-grammar--grammar-presentation--desktop--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/task-2025-r9/lesson-acquaintance-grammar--grammar-presentation--desktop-5b65e512.png",
    "uploadedSha256": "5b65e512958c95975f933cf8d69ffe0f2407748ae435b2e8d45d2b87b69b00ca",
    "uploadedAt": "2026-12-12T15:48:56.421Z"
  },
  "lesson-acquaintance-grammar--grammar-presentation--mobile--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/task-2025-r9/lesson-acquaintance-grammar--grammar-presentation--mobile-abe18b28.png",
    "uploadedSha256": "abe18b28d80e449eb1c2edda7e179128be6b0b3cce97bef978284914af5195aa",
    "uploadedAt": "2026-12-12T15:48:59.919Z"
  },
  "acquaintance-counter-slide--counter-presentation--desktop--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/task-2025-r9/acquaintance-counter-slide--counter-presentation--desktop-53e0105c.png",
    "uploadedSha256": "53e0105c6aac12bf89106032e6ed01d5a17e568cdf213aae288c872e1c40a145",
    "uploadedAt": "2026-12-12T15:48:40.285Z"
  },
  "acquaintance-counter-slide--counter-presentation--mobile--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/task-2025-r9/acquaintance-counter-slide--counter-presentation--mobile-018de2bf.png",
    "uploadedSha256": "018de2bf90a6e7185972b2a3fadf5c6715eb59d0a1be1e996326b882940fefc8",
    "uploadedAt": "2026-12-12T15:48:41.540Z"
  },
  "acquaintance-counter-slide--counter-training-answer--desktop--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/task-2025-r9/acquaintance-counter-slide--counter-training-answer--desktop-b9d7481e.png",
    "uploadedSha256": "b9d7481e08e96bdecf72d132db2ce3d8c0d4c9e66e1de4f95af21469c66cf38e",
    "uploadedAt": "2026-12-12T15:48:40.950Z"
  },
  "acquaintance-counter-slide--counter-training-answer--mobile--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/task-2025-r9/acquaintance-counter-slide--counter-training-answer--mobile-762066b1.png",
    "uploadedSha256": "762066b11f8497fbc71b95386ee3e5b321e6fad5e573a15c5fd03b597f102060",
    "uploadedAt": "2026-12-12T15:48:42.622Z"
  },
  "counters-lesson--home-before--desktop--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2487-doc/counters-lesson--home-before--desktop-e14e8690.png",
    "uploadedSha256": "e14e8690a9992e91299d7582e2dd4c39fe947b8733f826f117ef85097cab88fe",
    "uploadedAt": "2026-12-14T17:17:15.604Z"
  },
  "counters-lesson--lesson-complete--desktop--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2487-doc/counters-lesson--lesson-complete--desktop-14f24c73.png",
    "uploadedSha256": "14f24c7327e95b470ea921839d4da27b6963ead6b7238ba4e8a130a622f50a89",
    "uploadedAt": "2026-12-14T17:17:16.807Z"
  },
  "counters-lesson--home-after--desktop--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2487-doc/counters-lesson--home-after--desktop-a997123e.png",
    "uploadedSha256": "a997123ee2c9309066b6e19514abdbcdd9b8083a4e9ce2590125d807fd408832",
    "uploadedAt": "2026-12-14T17:17:17.844Z"
  },
  "counters-lesson--home-before--mobile--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2487-doc/counters-lesson--home-before--mobile-879ed22d.png",
    "uploadedSha256": "879ed22dbc1fad7ce99b198a8ed6e103608d2a36c1c445adecd5a8c5969debaa",
    "uploadedAt": "2026-12-14T17:17:18.424Z"
  },
  "counters-lesson--lesson-complete--mobile--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2487-doc/counters-lesson--lesson-complete--mobile-8d15f91a.png",
    "uploadedSha256": "8d15f91a026d27fa25032082d8f74b3b4e72399787d577672cbe6dc6c733c2ab",
    "uploadedAt": "2026-12-14T17:17:19.439Z"
  },
  "counters-lesson--home-after--mobile--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2487-doc/counters-lesson--home-after--mobile-55ea1d45.png",
    "uploadedSha256": "55ea1d451faff036f2ad215c0b359a69e099e5803cd8d7b21ccb9a41789248ce",
    "uploadedAt": "2026-12-14T17:17:20.270Z"
  },
  "lesson-review-body--review-body-quiz-1--desktop--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/uwuwu-1768/lesson-review-body--review-body-quiz-1--desktop-dafb8130.png",
    "uploadedSha256": "dafb8130e55c09bd3a238b130b04e07cccde472cd4929c84ed12d42271ef28f7",
    "uploadedAt": "2026-12-01T17:39:21.171Z"
  },
  "lesson-review-body--review-body-quiz-13--mobile--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/uwuwu-1768/lesson-review-body--review-body-quiz-13--mobile-c6fa5794.png",
    "uploadedSha256": "c6fa57949b3104997d3ad4e3646bb45c28ef1f3246e0322f79fc92f2e042cc18",
    "uploadedAt": "2026-12-01T10:58:35.584Z"
  },
  "lesson-review-body--review-body-quiz-14--mobile--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/uwuwu-1768/lesson-review-body--review-body-quiz-14--mobile-0d3c3a83.png",
    "uploadedSha256": "0d3c3a838704f8196f3504c04b310884abfd5f43b03d92b7323082a8ba1ccb4d",
    "uploadedAt": "2026-12-01T10:58:36.438Z"
  },
  "lesson-review-body--review-body-quiz-18--mobile--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/uwuwu-1768/lesson-review-body--review-body-quiz-18--mobile-b322065b.png",
    "uploadedSha256": "b322065b3e7d266ef01674c5f70b0b8a4828c91dbdd56eb82d9e7773f41d7557",
    "uploadedAt": "2026-12-01T10:58:39.794Z"
  },
  "lesson-review-body--review-body-quiz-2--desktop--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/uwuwu-1768/lesson-review-body--review-body-quiz-2--desktop-7b0f67e6.png",
    "uploadedSha256": "7b0f67e684e2b02a35229759fcea7834d7276099dcf70ab6c7ced96f5210d227",
    "uploadedAt": "2026-12-01T17:39:21.943Z"
  },
  "lesson-review-body--review-body-quiz-4--mobile--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/uwuwu-1768/lesson-review-body--review-body-quiz-4--mobile-d5b9ca9a.png",
    "uploadedSha256": "d5b9ca9af07a890c195d50dde85b74442c8a7217f4a6f8babdad5048e3641085",
    "uploadedAt": "2026-12-01T10:58:27.806Z"
  },
  "lesson-review-body--review-body-quiz-6--mobile--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/uwuwu-1768/lesson-review-body--review-body-quiz-6--mobile-7a6e9a82.png",
    "uploadedSha256": "7a6e9a8233e0ca339d246f4fa624bddef529f9ef04467497349a9fe7312f4ea8",
    "uploadedAt": "2026-12-01T10:58:29.620Z"
  },
  "lesson-review-body--review-body-quiz-8--mobile--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/uwuwu-1768/lesson-review-body--review-body-quiz-8--mobile-c8c29e78.png",
    "uploadedSha256": "c8c29e78d2a8d1b40a853e3beea7ff20eea568b2aa9a8827e7fe8fe4487f3a81",
    "uploadedAt": "2026-12-01T10:58:31.228Z"
  },
  "lesson-review-body--review-body-quiz-9--mobile--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/uwuwu-1768/lesson-review-body--review-body-quiz-9--mobile-899ff372.png",
    "uploadedSha256": "899ff3724d917012d0e8c11182a7b7dadf95592cc66df9aa102786b3a4415b7b",
    "uploadedAt": "2026-12-01T10:58:31.986Z"
  },
  "lesson-review-body--review-body-normal-1--mobile--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/uwuwu-1768/lesson-review-body--review-body-normal-1--mobile-1c565f99.png",
    "uploadedSha256": "1c565f995331a4319c2b7371fed15e52516b378869a4054ea00092aa0a1bff95",
    "uploadedAt": "2026-12-01T17:39:23.598Z"
  },
  "lesson-review-body--review-body-normal-10--mobile--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/uwuwu-1768/lesson-review-body--review-body-normal-10--mobile-ae05d48a.png",
    "uploadedSha256": "ae05d48ade5082d747bdf2d06cf31ad5b9974652f8bb89aea6bf3706998e1cae",
    "uploadedAt": "2026-12-01T10:58:32.784Z"
  },
  "lesson-review-body--review-body-normal-11--mobile--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/uwuwu-1768/lesson-review-body--review-body-normal-11--mobile-47fd16b7.png",
    "uploadedSha256": "47fd16b717c3e9970c384ddaacfd433d56949a5e5291224ba56d357f81bcfc36",
    "uploadedAt": "2026-12-01T10:58:33.931Z"
  },
  "lesson-review-body--review-body-normal-12--mobile--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/uwuwu-1768/lesson-review-body--review-body-normal-12--mobile-86752960.png",
    "uploadedSha256": "86752960c9c310f02d66cb6b97756ab9cd4b97152722b70e36421987b6966243",
    "uploadedAt": "2026-12-01T10:58:34.780Z"
  },
  "lesson-review-body--review-body-normal-17--mobile--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/uwuwu-1768/lesson-review-body--review-body-normal-17--mobile-310d9c1c.png",
    "uploadedSha256": "310d9c1c6e069540ff1932a177df7eaa2e2859d0b9d08f445b9cac02ddc9d00f",
    "uploadedAt": "2026-12-01T10:58:39.075Z"
  },
  "lesson-review-body--review-body-normal-2--mobile--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/uwuwu-1768/lesson-review-body--review-body-normal-2--mobile-fbd9b732.png",
    "uploadedSha256": "fbd9b732ed8073241460898bbdd7e2d8152d2c66da8b014501fb1d1e252c11dc",
    "uploadedAt": "2026-12-01T10:58:25.877Z"
  },
  "lesson-review-body--review-body-normal-20--mobile--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/uwuwu-1768/lesson-review-body--review-body-normal-20--mobile-cdfb1bc5.png",
    "uploadedSha256": "cdfb1bc5cbcce924daf4222d79f9bec8a52108ecd9f6725c3d972fc73c14e021",
    "uploadedAt": "2026-12-01T10:58:40.470Z"
  },
  "lesson-review-body--review-body-normal-7--mobile--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/uwuwu-1768/lesson-review-body--review-body-normal-7--mobile-876e4378.png",
    "uploadedSha256": "876e43781c58b99c309e7ba2a7209c5ef8baca0dcd34ea857b5ecd22658a24c3",
    "uploadedAt": "2026-12-01T10:58:30.449Z"
  },
  "lesson-grammar-mutated--grammar-mutated-answer--desktop--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/task2103/lesson-grammar-mutated--grammar-mutated-answer--desktop-182194f1.png",
    "uploadedSha256": "182194f1cdef47738adff33b4a566cae5a196ca71c8ebffd292fad931cb77c62",
    "uploadedAt": "2026-12-10T23:41:43.180Z"
  },
  "lesson-grammar-mutated--grammar-mutated-answer--mobile--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/task2103/lesson-grammar-mutated--grammar-mutated-answer--mobile-cfcc74bd.png",
    "uploadedSha256": "cfcc74bd0514ac7a25e2a0c87f53e4f6a5f5a88db0158b8c9457cc151147c0de",
    "uploadedAt": "2026-12-10T23:41:44.614Z"
  },
  "lesson-grammar-mutated--grammar-mutated-front--desktop--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/task2103/lesson-grammar-mutated--grammar-mutated-front--desktop-34d07de3.png",
    "uploadedSha256": "34d07de3071009f4221a6267a9ad7a2b528526f84b2f87e0c713daa9969f1712",
    "uploadedAt": "2026-12-10T23:41:42.534Z"
  },
  "lesson-grammar-mutated--grammar-mutated-front--mobile--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/task2103/lesson-grammar-mutated--grammar-mutated-front--mobile-77d2f3cb.png",
    "uploadedSha256": "77d2f3cb139c90e8a7ddf246599ca4bfed51e8c8458fc220d3b7960c9a63a82c",
    "uploadedAt": "2026-12-10T23:41:43.858Z"
  },
  "lesson-grammar-quiz--grammar-quiz-answer--desktop--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/task2103/lesson-grammar-quiz--grammar-quiz-answer--desktop-e7cfe671.png",
    "uploadedSha256": "e7cfe671d00139875526b36dfd15faf6b12e6f84d80e621a59914f74cfa231a7",
    "uploadedAt": "2026-12-10T23:41:45.936Z"
  },
  "lesson-grammar-quiz--grammar-quiz-answer--mobile--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/task2103/lesson-grammar-quiz--grammar-quiz-answer--mobile-6f9c73d9.png",
    "uploadedSha256": "6f9c73d92ae2b5bafcfe3fdbd3b3a1b17cbc8135a56e25aad94910d62aff7a30",
    "uploadedAt": "2026-12-10T23:41:47.779Z"
  },
  "lesson-grammar-quiz--grammar-quiz-question--desktop--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/task2103/lesson-grammar-quiz--grammar-quiz-question--desktop-b513c11f.png",
    "uploadedSha256": "b513c11f238abd32d732b62274241d0d20a072d6ea6a05736e54060102a8d473",
    "uploadedAt": "2026-12-10T23:41:45.226Z"
  },
  "lesson-grammar-quiz--grammar-quiz-question--mobile--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/task2103/lesson-grammar-quiz--grammar-quiz-question--mobile-ff49a6b5.png",
    "uploadedSha256": "ff49a6b5b4f8bbaa731de871c920c8aed77016a048ad2ffb957dc2fe8f5d9ec8",
    "uploadedAt": "2026-12-10T23:41:46.972Z"
  },
  "grammar-detail--grammar-practice-answer--desktop--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/task-2025-r9/grammar-detail--grammar-practice-answer--desktop-6f8f2511.png",
    "uploadedSha256": "6f8f2511c41bcf99cac15698b42347bbfdbf63a596f2f1cce9e3ce4e6986cb93",
    "uploadedAt": "2026-12-12T15:48:46.202Z"
  },
  "grammar-detail--grammar-practice-answer--mobile--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/task-2025-r9/grammar-detail--grammar-practice-answer--mobile-a2bcd9ee.png",
    "uploadedSha256": "a2bcd9ee25be232ebfe8b95d9aec13103d3df493fdf295f1dff553cb8cd929ea",
    "uploadedAt": "2026-12-12T15:48:51.400Z"
  },
  "grammar-detail--grammar-practice-answer-correct--desktop--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/task-2025-r9/grammar-detail--grammar-practice-answer-correct--desktop-848f5e09.png",
    "uploadedSha256": "848f5e09aebc79daf95d57139faa4758e137794bbd137ccedfc4356669ed8960",
    "uploadedAt": "2026-12-12T15:48:45.401Z"
  },
  "grammar-detail--grammar-practice-answer-correct--mobile--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/task-2025-r9/grammar-detail--grammar-practice-answer-correct--mobile-9910d994.png",
    "uploadedSha256": "9910d99447392b7ecf65057d74732372e68ccb92b217d0d31f6c5cdfbca1191e",
    "uploadedAt": "2026-12-12T15:48:52.057Z"
  },
  "grammar-detail--grammar-practice-complete--desktop--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/task-2025-r9/grammar-detail--grammar-practice-complete--desktop-b0b71180.png",
    "uploadedSha256": "b0b71180aea03bb334da642cd5c70af6334ee1ab46a9a9bbc585f9678717fa4f",
    "uploadedAt": "2026-12-12T15:48:47.024Z"
  },
  "grammar-detail--grammar-practice-complete--mobile--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/task-2025-r9/grammar-detail--grammar-practice-complete--mobile-8992abdd.png",
    "uploadedSha256": "8992abdd178c60b82e69091a0fde5cd7cba29401172fd0e4ca6b02b930ab25a5",
    "uploadedAt": "2026-12-12T15:48:53.029Z"
  },
  "lesson-empty--lesson-empty--desktop--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/task-2262-pr2/lesson-empty--lesson-empty--desktop-74affc2c.png",
    "uploadedSha256": "74affc2c0ec882d42d1edfb7c3443a1d3c7cd5750a4ebf3ed80cb1fb4925e16a",
    "uploadedAt": "2026-12-11T08:56:41.757Z"
  },
  "lesson-empty--lesson-empty--mobile--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/task-2262-pr2/lesson-empty--lesson-empty--mobile-d6b2099b.png",
    "uploadedSha256": "d6b2099b693aa85a00eaba09fe5ea9dcb6668d91177bd4d923ea26ae7573c26f",
    "uploadedAt": "2026-12-11T08:56:42.816Z"
  }
};

/** Scenario id -> documentation feature folder. */
export const scenarioFeatures: Record<string, string> = {
  "acquaintance-counter-slide": "lesson",
  "consent": "auth",
  "counter-scoring": "onboarding",
  "counters": "counters",
  "counters-detail": "counters",
  "counters-lesson": "lesson",
  "examples": "examples",
  "feedback-form": "capture",
  "grammar-detail": "grammar",
  "grammar-page": "grammar",
  "home": "home",
  "home-accuracy-chart": "home",
  "home-due-counter": "home",
  "home-jlpt-details": "home",
  "jft-card": "capture",
  "kanji": "kanji",
  "kanji-writing-practice": "kanji",
  "lesson-acquaintance-grammar": "lesson",
  "lesson-acquaintance-kanji": "lesson",
  "lesson-acquaintance-long-translations": "lesson",
  "lesson-acquaintance-word": "lesson",
  "lesson-acquaintance-word-reading": "lesson",
  "lesson-audio-recall": "lesson",
  "lesson-card-reversed": "lesson",
  "lesson-counter-pack": "lesson",
  "lesson-empty": "lesson",
  "lesson-example": "lesson",
  "lesson-example-audio": "lesson",
  "lesson-example-recall": "lesson",
  "lesson-grammar-mutated": "lesson",
  "lesson-grammar-quiz": "lesson",
  "lesson-phrase-listen": "lesson",
  "lesson-quiz-multi": "lesson",
  "lesson-reading-quiz": "lesson",
  "lesson-review-body": "lesson",
  "lesson-unification": "lesson",
  "lesson-yesno-result": "lesson",
  "lists-empty": "words",
  "login": "auth",
  "onboarding-import-progress": "onboarding",
  "onboarding-steps": "onboarding",
  "phrase-dash-run": "phrases",
  "profile": "profile",
  "sets": "sets",
  "token-popup": "capture",
  "token-popup-add": "capture",
  "word-examples": "words",
  "words": "words",
  "words-add": "words",
  "words-grid": "words"
};
