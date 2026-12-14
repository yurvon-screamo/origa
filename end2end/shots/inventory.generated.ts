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
    "published": []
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
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2451/grammar-detail--grammar-detail-overview--desktop-4920aaa4.png",
        "uploadedSha256": "4920aaa460e30e14f6008ec76b9585b678daecd7ec223ef310c257d10543f316",
        "uploadedAt": "2026-12-14T17:32:21.218Z"
      },
      {
        "frame": "grammar-detail--grammar-detail-overview--mobile--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2451/grammar-detail--grammar-detail-overview--mobile-5fffa95c.png",
        "uploadedSha256": "5fffa95cef24c5bd82e01adffab72836bb6bb5dbed89481ab74b83ce8ac8dbed",
        "uploadedAt": "2026-12-14T17:32:25.019Z"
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
    "published": [
      {
        "frame": "counters--counters-list--desktop--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2451/counters--counters-list--desktop-e0ffe33f.png",
        "uploadedSha256": "e0ffe33f2eebe28da7123286ce26be41ea410bf69fb248f06c2437bf968d97d9",
        "uploadedAt": "2026-12-14T17:32:16.159Z"
      },
      {
        "frame": "counters--counters-list--mobile--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2451/counters--counters-list--mobile-4d3df62f.png",
        "uploadedSha256": "4d3df62fa6e3855502616c8bc2b3bfa1cccbc7f0cf5b995179ca1a800132f9a0",
        "uploadedAt": "2026-12-14T17:32:17.508Z"
      }
    ]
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
    "published": [
      {
        "frame": "kanji--kanji-list--desktop--en-US",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2451/kanji--kanji-list--desktop-995e7c03.png",
        "uploadedSha256": "995e7c03bb7c6946fe705ad7eb9e92c4acbd2151c7f86aa48b517f68d87905a7",
        "uploadedAt": "2026-12-14T17:32:29.307Z"
      },
      {
        "frame": "kanji--kanji-list--mobile--en-US",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2451/kanji--kanji-list--mobile-3602857a.png",
        "uploadedSha256": "3602857accdd98b7e1eb681616736d52867a928759c2fe6fd8fe057eeb9894f6",
        "uploadedAt": "2026-12-14T17:32:30.602Z"
      }
    ]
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
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/task-2025-r9/lesson-unification--acquaintance-presentation--desktop-25b8e4fb.png",
        "uploadedSha256": "25b8e4fbd8c0a09876279d27addd71f1bc4e84d296ee4f0c2e429fc2773b201d",
        "uploadedAt": "2026-12-12T15:49:09.240Z"
      },
      {
        "frame": "lesson-unification--acquaintance-presentation--mobile--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/task-2025-r9/lesson-unification--acquaintance-presentation--mobile-bd7a70dc.png",
        "uploadedSha256": "bd7a70dc7e6ff9a47a36b60e103c27ef10e2646c75813618b82e7187fc1dd467",
        "uploadedAt": "2026-12-12T15:49:12.066Z"
      },
      {
        "frame": "lesson-unification--acquaintance-training-answer-1--desktop--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/task-2025-r9/lesson-unification--acquaintance-training-answer-1--desktop-c6b3921a.png",
        "uploadedSha256": "c6b3921a3a6ae53263281e5c77f6b21c753a6a7d84dda848388410f10f79c668",
        "uploadedAt": "2026-12-12T15:49:09.804Z"
      },
      {
        "frame": "lesson-unification--acquaintance-training-answer-1--mobile--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/task-2025-r9/lesson-unification--acquaintance-training-answer-1--mobile-fa031348.png",
        "uploadedSha256": "fa031348478a9e51e23567c72a3588ef5921ff8ff5f6b527d6617e7d5008d7a5",
        "uploadedAt": "2026-12-12T15:49:12.581Z"
      },
      {
        "frame": "lesson-unification--acquaintance-training-answer-2--desktop--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/task-2025-r9/lesson-unification--acquaintance-training-answer-2--desktop-a21b1819.png",
        "uploadedSha256": "a21b1819d7e05115bb97a0b764a4c169935ff22ac7b5a3287a0023291653e988",
        "uploadedAt": "2026-12-12T15:49:10.358Z"
      },
      {
        "frame": "lesson-unification--acquaintance-training-answer-2--mobile--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/task-2025-r9/lesson-unification--acquaintance-training-answer-2--mobile-0fa51d8d.png",
        "uploadedSha256": "0fa51d8df9215e84fa5b961878af48986982610b70e8f766966f6215818f5875",
        "uploadedAt": "2026-12-12T15:49:13.106Z"
      },
      {
        "frame": "lesson-unification--lesson-complete--desktop--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/task-2025-r9/lesson-unification--lesson-complete--desktop-3f29d231.png",
        "uploadedSha256": "3f29d2311445f6c5d2264238abe36cce7734a05a7ff978e5bce41b9403aaead8",
        "uploadedAt": "2026-12-12T15:49:11.495Z"
      },
      {
        "frame": "lesson-unification--lesson-complete--mobile--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/task-2025-r9/lesson-unification--lesson-complete--mobile-d8b978f1.png",
        "uploadedSha256": "d8b978f171e03867e20cdc65e202e23e344353e8bb5bcf6317861b38023f043a",
        "uploadedAt": "2026-12-12T15:49:13.703Z"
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
    "published": [
      {
        "frame": "sets--sets-list--desktop--en-US",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2451/sets--sets-list--desktop-95682257.png",
        "uploadedSha256": "956822573f1e2c7b82af99ed681efa021d715b2eaf105176554f5ac599a388cf",
        "uploadedAt": "2026-12-14T17:32:33.203Z"
      },
      {
        "frame": "sets--sets-list--mobile--en-US",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2451/sets--sets-list--mobile-aef0ea7d.png",
        "uploadedSha256": "aef0ea7db5ba91092512be357f75ba06a7acc3a6d3b085e712f3a7631937ae2b",
        "uploadedAt": "2026-12-14T17:32:35.062Z"
      }
    ]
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
    "published": [
      {
        "frame": "words-add--words-add-input--desktop--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2451/words-add--words-add-input--desktop-e88279f8.png",
        "uploadedSha256": "e88279f8f25ddad206687a04593ba877f5095aa02b3480301eaed43cb1bb962b",
        "uploadedAt": "2026-12-14T17:32:37.537Z"
      },
      {
        "frame": "words-add--words-add-anki--desktop--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2451/words-add--words-add-anki--desktop-515b4d2d.png",
        "uploadedSha256": "515b4d2d5f19888f2380eeaaf05d930d440102be1e4454ce644c043e2cb4e3a7",
        "uploadedAt": "2026-12-14T17:32:38.656Z"
      },
      {
        "frame": "words-add--words-add-image--desktop--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2451/words-add--words-add-image--desktop-cb29905c.png",
        "uploadedSha256": "cb29905c8278fda5b631b26da542f726ac88e17e36c3164256b1bd07e9ec2a8d",
        "uploadedAt": "2026-12-14T17:32:39.326Z"
      },
      {
        "frame": "words-add--words-add-audio--desktop--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2451/words-add--words-add-audio--desktop-b5e1c6e9.png",
        "uploadedSha256": "b5e1c6e95d24499bb87255b59be7eeaf21398101b813c68300b2099d2139371b",
        "uploadedAt": "2026-12-14T17:32:39.855Z"
      },
      {
        "frame": "words-add--words-add-preview--desktop--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2451/words-add--words-add-preview--desktop-160c1654.png",
        "uploadedSha256": "160c165484155eb76290db880536382943ea480882707e227afac6e64ddecccd",
        "uploadedAt": "2026-12-14T17:32:40.374Z"
      },
      {
        "frame": "words-add--words-add-input--mobile--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2451/words-add--words-add-input--mobile-7c8d517b.png",
        "uploadedSha256": "7c8d517bd8d009ffc243c7262dc3219843ffb6864f82dc8ae788eae2605c7d58",
        "uploadedAt": "2026-12-14T17:32:40.903Z"
      },
      {
        "frame": "words-add--words-add-anki--mobile--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2451/words-add--words-add-anki--mobile-25bf0abd.png",
        "uploadedSha256": "25bf0abd4af2fd716fdc915355aae30982eab437a376ec907fd15ead1d095b4d",
        "uploadedAt": "2026-12-14T17:32:41.502Z"
      },
      {
        "frame": "words-add--words-add-image--mobile--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2451/words-add--words-add-image--mobile-a463818b.png",
        "uploadedSha256": "a463818b1881dfa4f538f18cb501d786109810c46d48bb654d8f2582e45bdfe3",
        "uploadedAt": "2026-12-14T17:32:41.964Z"
      },
      {
        "frame": "words-add--words-add-audio--mobile--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2451/words-add--words-add-audio--mobile-0c21f9ac.png",
        "uploadedSha256": "0c21f9acac79e53aef0e330cf351100679bdebf828bbd6d0d1a4f01fb12ca478",
        "uploadedAt": "2026-12-14T17:32:42.720Z"
      },
      {
        "frame": "words-add--words-add-preview--mobile--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2451/words-add--words-add-preview--mobile-539fa72b.png",
        "uploadedSha256": "539fa72b51b911d317b4acb8bfbe84df3abdb090d6f53ad28768bd61e4300478",
        "uploadedAt": "2026-12-14T17:32:43.493Z"
      }
    ]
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
    "published": [
      {
        "frame": "counters--counters-add-drawer--desktop--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2451/counters--counters-add-drawer--desktop-f4d18d24.png",
        "uploadedSha256": "f4d18d249eab9d0fad859b72957cd42d9de0774bc0b638aa3f308398dcf403b9",
        "uploadedAt": "2026-12-14T17:32:16.931Z"
      },
      {
        "frame": "counters--counters-add-drawer--mobile--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2451/counters--counters-add-drawer--mobile-a47d2522.png",
        "uploadedSha256": "a47d2522391aa74ba3a2e6b4175a88ad60f27e63da1d7acfda54c65bd933b228",
        "uploadedAt": "2026-12-14T17:32:17.999Z"
      }
    ]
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
    "published": [
      {
        "frame": "kanji--kanji-add-drawer--desktop--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/store-refresh/kanji--kanji-add-drawer--desktop-2f02a0f5.png",
        "uploadedSha256": "2f02a0f562006d1460451f2a83e9f84f55228f960c81dfa91c347a7d0a810059",
        "uploadedAt": "2026-12-14T17:25:38.496Z"
      },
      {
        "frame": "kanji--kanji-add-drawer--mobile--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/store-refresh/kanji--kanji-add-drawer--mobile-36decb2d.png",
        "uploadedSha256": "36decb2d2a3c8d52065e2a4366ef043edf4394025404a73e8fe515d5e6509b34",
        "uploadedAt": "2026-12-14T17:25:39.585Z"
      },
      {
        "frame": "kanji--kanji-add-drawer--desktop--en-US",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2451/kanji--kanji-add-drawer--desktop-9d141b87.png",
        "uploadedSha256": "9d141b87740620597ad1fb285734921776ff59275090ace391116d04007f41f3",
        "uploadedAt": "2026-12-14T17:32:29.911Z"
      },
      {
        "frame": "kanji--kanji-add-drawer--mobile--en-US",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2451/kanji--kanji-add-drawer--mobile-b487657c.png",
        "uploadedSha256": "b487657c144c01ab42d6cc066c98c5504a411a29aafba65a98d75c91db6d5b2f",
        "uploadedAt": "2026-12-14T17:32:31.129Z"
      }
    ]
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
    "published": [
      {
        "frame": "kanji--kanji-detail-tabs--mobile--en-US",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2451/kanji--kanji-detail-tabs--mobile-30adf1f9.png",
        "uploadedSha256": "30adf1f9ce4be010f046790d9594ba3bf2cedfc2de311f92af0c8631fe36dbad",
        "uploadedAt": "2026-12-14T17:32:31.755Z"
      },
      {
        "frame": "kanji--kanji-detail-overview--mobile--en-US",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2451/kanji--kanji-detail-overview--mobile-cead23eb.png",
        "uploadedSha256": "cead23eb6bfbebab8229b2a99e6d7edd9737175333983ef74014467e09d91cab",
        "uploadedAt": "2026-12-14T17:32:32.413Z"
      }
    ]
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
        "frame": "grammar-detail--grammar-detail-overview--desktop--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2451/grammar-detail--grammar-detail-overview--desktop-4920aaa4.png",
        "uploadedSha256": "4920aaa460e30e14f6008ec76b9585b678daecd7ec223ef310c257d10543f316",
        "uploadedAt": "2026-12-14T17:32:21.218Z"
      },
      {
        "frame": "grammar-detail--grammar-practice-question--desktop--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2451/grammar-detail--grammar-practice-question--desktop-a720c1a7.png",
        "uploadedSha256": "a720c1a7ac9ae6162907318da407683bf94afbf18f11e33b545ffe8ef5018f87",
        "uploadedAt": "2026-12-14T17:32:21.824Z"
      },
      {
        "frame": "grammar-detail--grammar-delete-modal--desktop--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2451/grammar-detail--grammar-delete-modal--desktop-a8bac75d.png",
        "uploadedSha256": "a8bac75d85504b5e657d2b6902dc1c357a596c2046fb66bd28696942a971b7ff",
        "uploadedAt": "2026-12-14T17:32:24.336Z"
      },
      {
        "frame": "grammar-detail--grammar-detail-overview--mobile--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2451/grammar-detail--grammar-detail-overview--mobile-5fffa95c.png",
        "uploadedSha256": "5fffa95cef24c5bd82e01adffab72836bb6bb5dbed89481ab74b83ce8ac8dbed",
        "uploadedAt": "2026-12-14T17:32:25.019Z"
      },
      {
        "frame": "grammar-detail--grammar-practice-question--mobile--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2451/grammar-detail--grammar-practice-question--mobile-750d876f.png",
        "uploadedSha256": "750d876f334ce1e333f8a18263007b7021679cb4fffe7861dc791b9a3e5ff05d",
        "uploadedAt": "2026-12-14T17:32:25.741Z"
      },
      {
        "frame": "grammar-detail--grammar-delete-modal--mobile--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2451/grammar-detail--grammar-delete-modal--mobile-60f7edf5.png",
        "uploadedSha256": "60f7edf50e07d858c100abda871dab8365b61294c97ca2e832fd6a4a602029f5",
        "uploadedAt": "2026-12-14T17:32:28.400Z"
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
    "published": [
      {
        "frame": "sets--sets-import-found--desktop--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/store-refresh/sets--sets-import-found--desktop-0c0dda8e.png",
        "uploadedSha256": "0c0dda8ec1f2486d5fcc8d8c8ba72a7142fd2f652cf1f7257c63b2eb5a146487",
        "uploadedAt": "2026-12-14T17:25:59.794Z"
      },
      {
        "frame": "sets--sets-import-found--mobile--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/store-refresh/sets--sets-import-found--mobile-b9263431.png",
        "uploadedSha256": "b9263431e45b6be270c68871c4d125628b43094afb639c484cfab22f2354d2dc",
        "uploadedAt": "2026-12-14T17:26:01.804Z"
      },
      {
        "frame": "sets--sets-filters--desktop--en-US",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2451/sets--sets-filters--desktop-b79e06c4.png",
        "uploadedSha256": "b79e06c4b3d39d8749bf211d2a22404c1cf2353cb308fd7b431d78ca68f68ccf",
        "uploadedAt": "2026-12-14T17:32:33.811Z"
      },
      {
        "frame": "sets--sets-import-found--desktop--en-US",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2451/sets--sets-import-found--desktop-bd0334ab.png",
        "uploadedSha256": "bd0334abea50893c1f51e1a7087a540224030ba601b59c1cda74887c87c21ead",
        "uploadedAt": "2026-12-14T17:32:34.343Z"
      },
      {
        "frame": "sets--sets-filters--mobile--en-US",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2451/sets--sets-filters--mobile-34f21b2e.png",
        "uploadedSha256": "34f21b2e957837cac47f9e6febec76a3eaccbe701f115befa1af80611d9f7560",
        "uploadedAt": "2026-12-14T17:32:36.368Z"
      },
      {
        "frame": "sets--sets-import-found--mobile--en-US",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2451/sets--sets-import-found--mobile-9044438c.png",
        "uploadedSha256": "9044438c29bec1ace546afb9bd289cc3a073fe4f360c84075e78a80d47cdcbb6",
        "uploadedAt": "2026-12-14T17:32:37.065Z"
      }
    ]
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
    "published": []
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
    "published": [
      {
        "frame": "feedback-form--lesson-header-report-disabled--desktop--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2451/feedback-form--lesson-header-report-disabled--desktop-4830b69a.png",
        "uploadedSha256": "4830b69a704bf6e7177bf83f092863d91bb6dc0ea71a281cedc7f461bdf8f24e",
        "uploadedAt": "2026-12-14T17:28:53.724Z"
      },
      {
        "frame": "feedback-form--feedback-modal-subject--desktop--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2451/feedback-form--feedback-modal-subject--desktop-69e2e4a3.png",
        "uploadedSha256": "69e2e4a36b0de52d2aff6b7b3f7abdd7a5cee175399d7a7e6ee99b0cf99c5276",
        "uploadedAt": "2026-12-14T17:28:54.236Z"
      },
      {
        "frame": "feedback-form--feedback-modal-reasons--desktop--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2451/feedback-form--feedback-modal-reasons--desktop-3b22b3bd.png",
        "uploadedSha256": "3b22b3bd29667caee87f0fb2d643fbc12da101ea70f3f6a0bc6dc81d222d7566",
        "uploadedAt": "2026-12-14T17:28:55.193Z"
      },
      {
        "frame": "feedback-form--feedback-modal-focus--desktop--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2451/feedback-form--feedback-modal-focus--desktop-8bd34cac.png",
        "uploadedSha256": "8bd34cac6909c12b170d54b5649fd63eaafd64c39b14cd5d5ede661d2cd96c6f",
        "uploadedAt": "2026-12-14T17:28:55.686Z"
      },
      {
        "frame": "feedback-form--feedback-modal-filled--desktop--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2451/feedback-form--feedback-modal-filled--desktop-069bd20c.png",
        "uploadedSha256": "069bd20ca1af917e014ec5f7c65be4cea265b90909cc92b9c84b1e8f356e2ec9",
        "uploadedAt": "2026-12-14T17:28:56.165Z"
      },
      {
        "frame": "feedback-form--lesson-header-report-disabled--mobile--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2451/feedback-form--lesson-header-report-disabled--mobile-fe36a6be.png",
        "uploadedSha256": "fe36a6becfd65c184247aa9182d1e7a6ef8cc66152987a3a2f4f3da5fe73105f",
        "uploadedAt": "2026-12-14T17:28:56.727Z"
      },
      {
        "frame": "feedback-form--feedback-modal-subject--mobile--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2451/feedback-form--feedback-modal-subject--mobile-8c654ef2.png",
        "uploadedSha256": "8c654ef2fdb721e026712129cdd6c636b776eadb8a0fe06616a4ea1b57df6909",
        "uploadedAt": "2026-12-14T17:28:57.286Z"
      },
      {
        "frame": "feedback-form--feedback-modal-reasons--mobile--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2451/feedback-form--feedback-modal-reasons--mobile-f1ac75b5.png",
        "uploadedSha256": "f1ac75b5db1b36d1aacce3521aff34925096f31e0cfd6e8dd8c7e6763f369513",
        "uploadedAt": "2026-12-14T17:28:57.961Z"
      },
      {
        "frame": "feedback-form--feedback-modal-focus--mobile--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2451/feedback-form--feedback-modal-focus--mobile-df5f3b3c.png",
        "uploadedSha256": "df5f3b3cd45cc721fce06cf13d868c2b0a2322494742e185c9a68b822105fce5",
        "uploadedAt": "2026-12-14T17:28:58.555Z"
      },
      {
        "frame": "feedback-form--feedback-modal-filled--mobile--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2451/feedback-form--feedback-modal-filled--mobile-6d61c28a.png",
        "uploadedSha256": "6d61c28a505eb84a87035e1a8c971140dde21bb7fa08c636f461a89c106535ae",
        "uploadedAt": "2026-12-14T17:28:59.068Z"
      },
      {
        "frame": "feedback-form--lesson-header-report-disabled--mobile-short--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2451/feedback-form--lesson-header-report-disabled--mobile-short-b43c660f.png",
        "uploadedSha256": "b43c660fe407b4326ad86308160e3bf577c47973b00eac7cccc377213c529938",
        "uploadedAt": "2026-12-14T17:32:18.579Z"
      },
      {
        "frame": "feedback-form--feedback-modal-subject--mobile-short--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2451/feedback-form--feedback-modal-subject--mobile-short-821c3cbe.png",
        "uploadedSha256": "821c3cbe32ea6769537f82feecc35cbd3536a8be04eb0fed9e5ea39064eef72c",
        "uploadedAt": "2026-12-14T17:32:19.060Z"
      },
      {
        "frame": "feedback-form--feedback-modal-reasons--mobile-short--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2451/feedback-form--feedback-modal-reasons--mobile-short-26f256ed.png",
        "uploadedSha256": "26f256ed3729c00dc305167381b62e96e58c99fa9d2e3b6c26e99c4fcfc9a89c",
        "uploadedAt": "2026-12-14T17:32:19.568Z"
      },
      {
        "frame": "feedback-form--feedback-modal-focus--mobile-short--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2451/feedback-form--feedback-modal-focus--mobile-short-825f3bc8.png",
        "uploadedSha256": "825f3bc8827175db4e25e6541ff061e373ff657331341b681c2177b6e6334efc",
        "uploadedAt": "2026-12-14T17:32:20.156Z"
      },
      {
        "frame": "feedback-form--feedback-modal-filled--mobile-short--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2451/feedback-form--feedback-modal-filled--mobile-short-ea8af228.png",
        "uploadedSha256": "ea8af228d8c35d1d338bc78e676f6900a132558eac13bd0abcffd76c7ce96df8",
        "uploadedAt": "2026-12-14T17:32:20.648Z"
      }
    ]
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
    "published": []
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
        "frame": "grammar-detail--grammar-practice-answer-correct--desktop--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2451/grammar-detail--grammar-practice-answer-correct--desktop-48423960.png",
        "uploadedSha256": "4842396010c634428a01e2622e5845bbcd2bb303376ae458f90ce09508ebbb11",
        "uploadedAt": "2026-12-14T17:32:22.633Z"
      },
      {
        "frame": "grammar-detail--grammar-practice-answer--desktop--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2451/grammar-detail--grammar-practice-answer--desktop-8a006470.png",
        "uploadedSha256": "8a0064707446126fc1a8957afb0c1eeb670e323d4e798978eeb5ed5b3294f532",
        "uploadedAt": "2026-12-14T17:32:23.267Z"
      },
      {
        "frame": "grammar-detail--grammar-practice-complete--desktop--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2451/grammar-detail--grammar-practice-complete--desktop-1527a7e8.png",
        "uploadedSha256": "1527a7e8146d952fa39569fb57189db180b1efdab413d4e6631fca1b71a947b4",
        "uploadedAt": "2026-12-14T17:32:23.847Z"
      },
      {
        "frame": "grammar-detail--grammar-practice-answer--mobile--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2451/grammar-detail--grammar-practice-answer--mobile-15bb0040.png",
        "uploadedSha256": "15bb0040de357925053d25309af5cc90a9922eab7d1901158faa3c3ca2f41688",
        "uploadedAt": "2026-12-14T17:32:26.545Z"
      },
      {
        "frame": "grammar-detail--grammar-practice-answer-correct--mobile--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2451/grammar-detail--grammar-practice-answer-correct--mobile-c2aff551.png",
        "uploadedSha256": "c2aff551eb0dbed1bc885f6a2af3ba654b5a093489e6149894aed735ae678267",
        "uploadedAt": "2026-12-14T17:32:27.148Z"
      },
      {
        "frame": "grammar-detail--grammar-practice-complete--mobile--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2451/grammar-detail--grammar-practice-complete--mobile-1e9af15f.png",
        "uploadedSha256": "1e9af15fc4a91908a1c4a0a6ee898431ad022d3af5c8717f1e78512c75430298",
        "uploadedAt": "2026-12-14T17:32:27.761Z"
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
  "grammar-detail--grammar-detail-overview--desktop--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2451/grammar-detail--grammar-detail-overview--desktop-4920aaa4.png",
    "uploadedSha256": "4920aaa460e30e14f6008ec76b9585b678daecd7ec223ef310c257d10543f316",
    "uploadedAt": "2026-12-14T17:32:21.218Z"
  },
  "grammar-detail--grammar-detail-overview--mobile--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2451/grammar-detail--grammar-detail-overview--mobile-5fffa95c.png",
    "uploadedSha256": "5fffa95cef24c5bd82e01adffab72836bb6bb5dbed89481ab74b83ce8ac8dbed",
    "uploadedAt": "2026-12-14T17:32:25.019Z"
  },
  "counters--counters-list--desktop--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2451/counters--counters-list--desktop-e0ffe33f.png",
    "uploadedSha256": "e0ffe33f2eebe28da7123286ce26be41ea410bf69fb248f06c2437bf968d97d9",
    "uploadedAt": "2026-12-14T17:32:16.159Z"
  },
  "counters--counters-list--mobile--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2451/counters--counters-list--mobile-4d3df62f.png",
    "uploadedSha256": "4d3df62fa6e3855502616c8bc2b3bfa1cccbc7f0cf5b995179ca1a800132f9a0",
    "uploadedAt": "2026-12-14T17:32:17.508Z"
  },
  "kanji--kanji-list--desktop--en-US": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2451/kanji--kanji-list--desktop-995e7c03.png",
    "uploadedSha256": "995e7c03bb7c6946fe705ad7eb9e92c4acbd2151c7f86aa48b517f68d87905a7",
    "uploadedAt": "2026-12-14T17:32:29.307Z"
  },
  "kanji--kanji-list--mobile--en-US": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2451/kanji--kanji-list--mobile-3602857a.png",
    "uploadedSha256": "3602857accdd98b7e1eb681616736d52867a928759c2fe6fd8fe057eeb9894f6",
    "uploadedAt": "2026-12-14T17:32:30.602Z"
  },
  "lesson-unification--acquaintance-presentation--desktop--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/task-2025-r9/lesson-unification--acquaintance-presentation--desktop-25b8e4fb.png",
    "uploadedSha256": "25b8e4fbd8c0a09876279d27addd71f1bc4e84d296ee4f0c2e429fc2773b201d",
    "uploadedAt": "2026-12-12T15:49:09.240Z"
  },
  "lesson-unification--acquaintance-presentation--mobile--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/task-2025-r9/lesson-unification--acquaintance-presentation--mobile-bd7a70dc.png",
    "uploadedSha256": "bd7a70dc7e6ff9a47a36b60e103c27ef10e2646c75813618b82e7187fc1dd467",
    "uploadedAt": "2026-12-12T15:49:12.066Z"
  },
  "lesson-unification--acquaintance-training-answer-1--desktop--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/task-2025-r9/lesson-unification--acquaintance-training-answer-1--desktop-c6b3921a.png",
    "uploadedSha256": "c6b3921a3a6ae53263281e5c77f6b21c753a6a7d84dda848388410f10f79c668",
    "uploadedAt": "2026-12-12T15:49:09.804Z"
  },
  "lesson-unification--acquaintance-training-answer-1--mobile--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/task-2025-r9/lesson-unification--acquaintance-training-answer-1--mobile-fa031348.png",
    "uploadedSha256": "fa031348478a9e51e23567c72a3588ef5921ff8ff5f6b527d6617e7d5008d7a5",
    "uploadedAt": "2026-12-12T15:49:12.581Z"
  },
  "lesson-unification--acquaintance-training-answer-2--desktop--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/task-2025-r9/lesson-unification--acquaintance-training-answer-2--desktop-a21b1819.png",
    "uploadedSha256": "a21b1819d7e05115bb97a0b764a4c169935ff22ac7b5a3287a0023291653e988",
    "uploadedAt": "2026-12-12T15:49:10.358Z"
  },
  "lesson-unification--acquaintance-training-answer-2--mobile--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/task-2025-r9/lesson-unification--acquaintance-training-answer-2--mobile-0fa51d8d.png",
    "uploadedSha256": "0fa51d8df9215e84fa5b961878af48986982610b70e8f766966f6215818f5875",
    "uploadedAt": "2026-12-12T15:49:13.106Z"
  },
  "lesson-unification--lesson-complete--desktop--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/task-2025-r9/lesson-unification--lesson-complete--desktop-3f29d231.png",
    "uploadedSha256": "3f29d2311445f6c5d2264238abe36cce7734a05a7ff978e5bce41b9403aaead8",
    "uploadedAt": "2026-12-12T15:49:11.495Z"
  },
  "lesson-unification--lesson-complete--mobile--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/task-2025-r9/lesson-unification--lesson-complete--mobile-d8b978f1.png",
    "uploadedSha256": "d8b978f171e03867e20cdc65e202e23e344353e8bb5bcf6317861b38023f043a",
    "uploadedAt": "2026-12-12T15:49:13.703Z"
  },
  "sets--sets-list--desktop--en-US": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2451/sets--sets-list--desktop-95682257.png",
    "uploadedSha256": "956822573f1e2c7b82af99ed681efa021d715b2eaf105176554f5ac599a388cf",
    "uploadedAt": "2026-12-14T17:32:33.203Z"
  },
  "sets--sets-list--mobile--en-US": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2451/sets--sets-list--mobile-aef0ea7d.png",
    "uploadedSha256": "aef0ea7db5ba91092512be357f75ba06a7acc3a6d3b085e712f3a7631937ae2b",
    "uploadedAt": "2026-12-14T17:32:35.062Z"
  },
  "words-add--words-add-input--desktop--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2451/words-add--words-add-input--desktop-e88279f8.png",
    "uploadedSha256": "e88279f8f25ddad206687a04593ba877f5095aa02b3480301eaed43cb1bb962b",
    "uploadedAt": "2026-12-14T17:32:37.537Z"
  },
  "words-add--words-add-anki--desktop--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2451/words-add--words-add-anki--desktop-515b4d2d.png",
    "uploadedSha256": "515b4d2d5f19888f2380eeaaf05d930d440102be1e4454ce644c043e2cb4e3a7",
    "uploadedAt": "2026-12-14T17:32:38.656Z"
  },
  "words-add--words-add-image--desktop--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2451/words-add--words-add-image--desktop-cb29905c.png",
    "uploadedSha256": "cb29905c8278fda5b631b26da542f726ac88e17e36c3164256b1bd07e9ec2a8d",
    "uploadedAt": "2026-12-14T17:32:39.326Z"
  },
  "words-add--words-add-audio--desktop--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2451/words-add--words-add-audio--desktop-b5e1c6e9.png",
    "uploadedSha256": "b5e1c6e95d24499bb87255b59be7eeaf21398101b813c68300b2099d2139371b",
    "uploadedAt": "2026-12-14T17:32:39.855Z"
  },
  "words-add--words-add-preview--desktop--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2451/words-add--words-add-preview--desktop-160c1654.png",
    "uploadedSha256": "160c165484155eb76290db880536382943ea480882707e227afac6e64ddecccd",
    "uploadedAt": "2026-12-14T17:32:40.374Z"
  },
  "words-add--words-add-input--mobile--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2451/words-add--words-add-input--mobile-7c8d517b.png",
    "uploadedSha256": "7c8d517bd8d009ffc243c7262dc3219843ffb6864f82dc8ae788eae2605c7d58",
    "uploadedAt": "2026-12-14T17:32:40.903Z"
  },
  "words-add--words-add-anki--mobile--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2451/words-add--words-add-anki--mobile-25bf0abd.png",
    "uploadedSha256": "25bf0abd4af2fd716fdc915355aae30982eab437a376ec907fd15ead1d095b4d",
    "uploadedAt": "2026-12-14T17:32:41.502Z"
  },
  "words-add--words-add-image--mobile--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2451/words-add--words-add-image--mobile-a463818b.png",
    "uploadedSha256": "a463818b1881dfa4f538f18cb501d786109810c46d48bb654d8f2582e45bdfe3",
    "uploadedAt": "2026-12-14T17:32:41.964Z"
  },
  "words-add--words-add-audio--mobile--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2451/words-add--words-add-audio--mobile-0c21f9ac.png",
    "uploadedSha256": "0c21f9acac79e53aef0e330cf351100679bdebf828bbd6d0d1a4f01fb12ca478",
    "uploadedAt": "2026-12-14T17:32:42.720Z"
  },
  "words-add--words-add-preview--mobile--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2451/words-add--words-add-preview--mobile-539fa72b.png",
    "uploadedSha256": "539fa72b51b911d317b4acb8bfbe84df3abdb090d6f53ad28768bd61e4300478",
    "uploadedAt": "2026-12-14T17:32:43.493Z"
  },
  "counters--counters-add-drawer--desktop--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2451/counters--counters-add-drawer--desktop-f4d18d24.png",
    "uploadedSha256": "f4d18d249eab9d0fad859b72957cd42d9de0774bc0b638aa3f308398dcf403b9",
    "uploadedAt": "2026-12-14T17:32:16.931Z"
  },
  "counters--counters-add-drawer--mobile--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2451/counters--counters-add-drawer--mobile-a47d2522.png",
    "uploadedSha256": "a47d2522391aa74ba3a2e6b4175a88ad60f27e63da1d7acfda54c65bd933b228",
    "uploadedAt": "2026-12-14T17:32:17.999Z"
  },
  "kanji--kanji-add-drawer--desktop--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/store-refresh/kanji--kanji-add-drawer--desktop-2f02a0f5.png",
    "uploadedSha256": "2f02a0f562006d1460451f2a83e9f84f55228f960c81dfa91c347a7d0a810059",
    "uploadedAt": "2026-12-14T17:25:38.496Z"
  },
  "kanji--kanji-add-drawer--mobile--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/store-refresh/kanji--kanji-add-drawer--mobile-36decb2d.png",
    "uploadedSha256": "36decb2d2a3c8d52065e2a4366ef043edf4394025404a73e8fe515d5e6509b34",
    "uploadedAt": "2026-12-14T17:25:39.585Z"
  },
  "kanji--kanji-add-drawer--desktop--en-US": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2451/kanji--kanji-add-drawer--desktop-9d141b87.png",
    "uploadedSha256": "9d141b87740620597ad1fb285734921776ff59275090ace391116d04007f41f3",
    "uploadedAt": "2026-12-14T17:32:29.911Z"
  },
  "kanji--kanji-add-drawer--mobile--en-US": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2451/kanji--kanji-add-drawer--mobile-b487657c.png",
    "uploadedSha256": "b487657c144c01ab42d6cc066c98c5504a411a29aafba65a98d75c91db6d5b2f",
    "uploadedAt": "2026-12-14T17:32:31.129Z"
  },
  "kanji--kanji-detail-tabs--mobile--en-US": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2451/kanji--kanji-detail-tabs--mobile-30adf1f9.png",
    "uploadedSha256": "30adf1f9ce4be010f046790d9594ba3bf2cedfc2de311f92af0c8631fe36dbad",
    "uploadedAt": "2026-12-14T17:32:31.755Z"
  },
  "kanji--kanji-detail-overview--mobile--en-US": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2451/kanji--kanji-detail-overview--mobile-cead23eb.png",
    "uploadedSha256": "cead23eb6bfbebab8229b2a99e6d7edd9737175333983ef74014467e09d91cab",
    "uploadedAt": "2026-12-14T17:32:32.413Z"
  },
  "grammar-detail--grammar-practice-question--desktop--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2451/grammar-detail--grammar-practice-question--desktop-a720c1a7.png",
    "uploadedSha256": "a720c1a7ac9ae6162907318da407683bf94afbf18f11e33b545ffe8ef5018f87",
    "uploadedAt": "2026-12-14T17:32:21.824Z"
  },
  "grammar-detail--grammar-delete-modal--desktop--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2451/grammar-detail--grammar-delete-modal--desktop-a8bac75d.png",
    "uploadedSha256": "a8bac75d85504b5e657d2b6902dc1c357a596c2046fb66bd28696942a971b7ff",
    "uploadedAt": "2026-12-14T17:32:24.336Z"
  },
  "grammar-detail--grammar-practice-question--mobile--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2451/grammar-detail--grammar-practice-question--mobile-750d876f.png",
    "uploadedSha256": "750d876f334ce1e333f8a18263007b7021679cb4fffe7861dc791b9a3e5ff05d",
    "uploadedAt": "2026-12-14T17:32:25.741Z"
  },
  "grammar-detail--grammar-delete-modal--mobile--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2451/grammar-detail--grammar-delete-modal--mobile-60f7edf5.png",
    "uploadedSha256": "60f7edf50e07d858c100abda871dab8365b61294c97ca2e832fd6a4a602029f5",
    "uploadedAt": "2026-12-14T17:32:28.400Z"
  },
  "sets--sets-import-found--desktop--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/store-refresh/sets--sets-import-found--desktop-0c0dda8e.png",
    "uploadedSha256": "0c0dda8ec1f2486d5fcc8d8c8ba72a7142fd2f652cf1f7257c63b2eb5a146487",
    "uploadedAt": "2026-12-14T17:25:59.794Z"
  },
  "sets--sets-import-found--mobile--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/store-refresh/sets--sets-import-found--mobile-b9263431.png",
    "uploadedSha256": "b9263431e45b6be270c68871c4d125628b43094afb639c484cfab22f2354d2dc",
    "uploadedAt": "2026-12-14T17:26:01.804Z"
  },
  "sets--sets-filters--desktop--en-US": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2451/sets--sets-filters--desktop-b79e06c4.png",
    "uploadedSha256": "b79e06c4b3d39d8749bf211d2a22404c1cf2353cb308fd7b431d78ca68f68ccf",
    "uploadedAt": "2026-12-14T17:32:33.811Z"
  },
  "sets--sets-import-found--desktop--en-US": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2451/sets--sets-import-found--desktop-bd0334ab.png",
    "uploadedSha256": "bd0334abea50893c1f51e1a7087a540224030ba601b59c1cda74887c87c21ead",
    "uploadedAt": "2026-12-14T17:32:34.343Z"
  },
  "sets--sets-filters--mobile--en-US": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2451/sets--sets-filters--mobile-34f21b2e.png",
    "uploadedSha256": "34f21b2e957837cac47f9e6febec76a3eaccbe701f115befa1af80611d9f7560",
    "uploadedAt": "2026-12-14T17:32:36.368Z"
  },
  "sets--sets-import-found--mobile--en-US": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2451/sets--sets-import-found--mobile-9044438c.png",
    "uploadedSha256": "9044438c29bec1ace546afb9bd289cc3a073fe4f360c84075e78a80d47cdcbb6",
    "uploadedAt": "2026-12-14T17:32:37.065Z"
  },
  "feedback-form--lesson-header-report-disabled--desktop--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2451/feedback-form--lesson-header-report-disabled--desktop-4830b69a.png",
    "uploadedSha256": "4830b69a704bf6e7177bf83f092863d91bb6dc0ea71a281cedc7f461bdf8f24e",
    "uploadedAt": "2026-12-14T17:28:53.724Z"
  },
  "feedback-form--feedback-modal-subject--desktop--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2451/feedback-form--feedback-modal-subject--desktop-69e2e4a3.png",
    "uploadedSha256": "69e2e4a36b0de52d2aff6b7b3f7abdd7a5cee175399d7a7e6ee99b0cf99c5276",
    "uploadedAt": "2026-12-14T17:28:54.236Z"
  },
  "feedback-form--feedback-modal-reasons--desktop--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2451/feedback-form--feedback-modal-reasons--desktop-3b22b3bd.png",
    "uploadedSha256": "3b22b3bd29667caee87f0fb2d643fbc12da101ea70f3f6a0bc6dc81d222d7566",
    "uploadedAt": "2026-12-14T17:28:55.193Z"
  },
  "feedback-form--feedback-modal-focus--desktop--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2451/feedback-form--feedback-modal-focus--desktop-8bd34cac.png",
    "uploadedSha256": "8bd34cac6909c12b170d54b5649fd63eaafd64c39b14cd5d5ede661d2cd96c6f",
    "uploadedAt": "2026-12-14T17:28:55.686Z"
  },
  "feedback-form--feedback-modal-filled--desktop--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2451/feedback-form--feedback-modal-filled--desktop-069bd20c.png",
    "uploadedSha256": "069bd20ca1af917e014ec5f7c65be4cea265b90909cc92b9c84b1e8f356e2ec9",
    "uploadedAt": "2026-12-14T17:28:56.165Z"
  },
  "feedback-form--lesson-header-report-disabled--mobile--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2451/feedback-form--lesson-header-report-disabled--mobile-fe36a6be.png",
    "uploadedSha256": "fe36a6becfd65c184247aa9182d1e7a6ef8cc66152987a3a2f4f3da5fe73105f",
    "uploadedAt": "2026-12-14T17:28:56.727Z"
  },
  "feedback-form--feedback-modal-subject--mobile--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2451/feedback-form--feedback-modal-subject--mobile-8c654ef2.png",
    "uploadedSha256": "8c654ef2fdb721e026712129cdd6c636b776eadb8a0fe06616a4ea1b57df6909",
    "uploadedAt": "2026-12-14T17:28:57.286Z"
  },
  "feedback-form--feedback-modal-reasons--mobile--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2451/feedback-form--feedback-modal-reasons--mobile-f1ac75b5.png",
    "uploadedSha256": "f1ac75b5db1b36d1aacce3521aff34925096f31e0cfd6e8dd8c7e6763f369513",
    "uploadedAt": "2026-12-14T17:28:57.961Z"
  },
  "feedback-form--feedback-modal-focus--mobile--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2451/feedback-form--feedback-modal-focus--mobile-df5f3b3c.png",
    "uploadedSha256": "df5f3b3cd45cc721fce06cf13d868c2b0a2322494742e185c9a68b822105fce5",
    "uploadedAt": "2026-12-14T17:28:58.555Z"
  },
  "feedback-form--feedback-modal-filled--mobile--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2451/feedback-form--feedback-modal-filled--mobile-6d61c28a.png",
    "uploadedSha256": "6d61c28a505eb84a87035e1a8c971140dde21bb7fa08c636f461a89c106535ae",
    "uploadedAt": "2026-12-14T17:28:59.068Z"
  },
  "feedback-form--lesson-header-report-disabled--mobile-short--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2451/feedback-form--lesson-header-report-disabled--mobile-short-b43c660f.png",
    "uploadedSha256": "b43c660fe407b4326ad86308160e3bf577c47973b00eac7cccc377213c529938",
    "uploadedAt": "2026-12-14T17:32:18.579Z"
  },
  "feedback-form--feedback-modal-subject--mobile-short--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2451/feedback-form--feedback-modal-subject--mobile-short-821c3cbe.png",
    "uploadedSha256": "821c3cbe32ea6769537f82feecc35cbd3536a8be04eb0fed9e5ea39064eef72c",
    "uploadedAt": "2026-12-14T17:32:19.060Z"
  },
  "feedback-form--feedback-modal-reasons--mobile-short--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2451/feedback-form--feedback-modal-reasons--mobile-short-26f256ed.png",
    "uploadedSha256": "26f256ed3729c00dc305167381b62e96e58c99fa9d2e3b6c26e99c4fcfc9a89c",
    "uploadedAt": "2026-12-14T17:32:19.568Z"
  },
  "feedback-form--feedback-modal-focus--mobile-short--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2451/feedback-form--feedback-modal-focus--mobile-short-825f3bc8.png",
    "uploadedSha256": "825f3bc8827175db4e25e6541ff061e373ff657331341b681c2177b6e6334efc",
    "uploadedAt": "2026-12-14T17:32:20.156Z"
  },
  "feedback-form--feedback-modal-filled--mobile-short--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2451/feedback-form--feedback-modal-filled--mobile-short-ea8af228.png",
    "uploadedSha256": "ea8af228d8c35d1d338bc78e676f6900a132558eac13bd0abcffd76c7ce96df8",
    "uploadedAt": "2026-12-14T17:32:20.648Z"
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
  "grammar-detail--grammar-practice-answer-correct--desktop--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2451/grammar-detail--grammar-practice-answer-correct--desktop-48423960.png",
    "uploadedSha256": "4842396010c634428a01e2622e5845bbcd2bb303376ae458f90ce09508ebbb11",
    "uploadedAt": "2026-12-14T17:32:22.633Z"
  },
  "grammar-detail--grammar-practice-answer--desktop--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2451/grammar-detail--grammar-practice-answer--desktop-8a006470.png",
    "uploadedSha256": "8a0064707446126fc1a8957afb0c1eeb670e323d4e798978eeb5ed5b3294f532",
    "uploadedAt": "2026-12-14T17:32:23.267Z"
  },
  "grammar-detail--grammar-practice-complete--desktop--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2451/grammar-detail--grammar-practice-complete--desktop-1527a7e8.png",
    "uploadedSha256": "1527a7e8146d952fa39569fb57189db180b1efdab413d4e6631fca1b71a947b4",
    "uploadedAt": "2026-12-14T17:32:23.847Z"
  },
  "grammar-detail--grammar-practice-answer--mobile--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2451/grammar-detail--grammar-practice-answer--mobile-15bb0040.png",
    "uploadedSha256": "15bb0040de357925053d25309af5cc90a9922eab7d1901158faa3c3ca2f41688",
    "uploadedAt": "2026-12-14T17:32:26.545Z"
  },
  "grammar-detail--grammar-practice-answer-correct--mobile--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2451/grammar-detail--grammar-practice-answer-correct--mobile-c2aff551.png",
    "uploadedSha256": "c2aff551eb0dbed1bc885f6a2af3ba654b5a093489e6149894aed735ae678267",
    "uploadedAt": "2026-12-14T17:32:27.148Z"
  },
  "grammar-detail--grammar-practice-complete--mobile--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/issue-2451/grammar-detail--grammar-practice-complete--mobile-1e9af15f.png",
    "uploadedSha256": "1e9af15fc4a91908a1c4a0a6ee898431ad022d3af5c8717f1e78512c75430298",
    "uploadedAt": "2026-12-14T17:32:27.761Z"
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
