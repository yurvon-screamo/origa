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
    "preset": "due-corpus",
    "lessonSeed": {
      "seed": 8,
      "expect": {
        "kind": "normal",
        "withinCards": 1,
        "atCard": 1
      },
      "note": "seed 8 deals the Normal view on card 1 (kanji 験, exam) on desktop and mobile (measured, uwuwu#2747); the frames document that card and its report modal"
    }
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
    "preset": "acquaintance-hand",
    "lessonSeed": {
      "seed": 1,
      "acquaintance": {
        "grammarCardId": "01JCAJMJK83RHY1KNMBDTKB7SY"
      },
      "note": "seed-only pin: seed 1 deals grammar card 01JCAJMJK83RHY1KNMBDTKB7SY first in presentation and training on both profiles (measured, #2844)"
    }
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
      "seed": 11,
      "expect": {
        "kind": "yesno",
        "withinCards": 8
      },
      "note": "seed 11 deals yesno on card 1 and all four framed kinds (yesno, example, normal, quiz) within 8 cards on desktop and mobile (measured, uwuwu#2863); the walk frames the first card of each kind only; quiz-8 and example-5 card content is not seed-stable between captures — changed verdicts on them are capture noise, not UI drift (review round 3)"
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
    "id": "variation:lesson-review-body-example",
    "kind": "variation",
    "route": "/lesson",
    "source": "lesson-example-reveal",
    "scenario": "lesson-review-body",
    "screens": [
      "review-body-example-5"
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
      "review-body-quiz-8"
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
      "review-body-normal-7"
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
      "review-body-yesno-1"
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
    "published": []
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
    "published": []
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
    "published": []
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
    "published": []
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
    "published": []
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
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865/lesson-acquaintance-word-reading--word-presentation--desktop-1aadd5c7.png",
        "uploadedSha256": "1aadd5c74b2900a5e63b194e11c45081c7e6ae67fa472a093f2f7a40a8a569c0",
        "uploadedAt": "2026-12-21T23:26:59.222Z"
      },
      {
        "frame": "lesson-acquaintance-word-reading--word-presentation--mobile--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865/lesson-acquaintance-word-reading--word-presentation--mobile-e07692c5.png",
        "uploadedSha256": "e07692c518c062ec8c90e1af6e101a8ac44a475c5f606081ab72e031286477cb",
        "uploadedAt": "2026-12-21T23:27:02.173Z"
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
    "published": []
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
    "published": []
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
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865/lesson-acquaintance-grammar--grammar-answer--desktop-5f3ef35f.png",
        "uploadedSha256": "5f3ef35f11ebd4d9b3315c385b9766ffe56a4f1bde1c0b3082b2e4f239fe8c37",
        "uploadedAt": "2026-12-21T23:26:44.142Z"
      },
      {
        "frame": "lesson-acquaintance-grammar--grammar-answer--mobile--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865/lesson-acquaintance-grammar--grammar-answer--mobile-4ffc6042.png",
        "uploadedSha256": "4ffc6042ff28d65502b087c8a95b3b353cc6190f7957371b4a823397d7638105",
        "uploadedAt": "2026-12-21T23:26:53.218Z"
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
        "frame": "lesson-acquaintance-grammar--grammar-presentation--desktop--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865/lesson-acquaintance-grammar--grammar-presentation--desktop-e5b88c5a.png",
        "uploadedSha256": "e5b88c5a82812b15cfe5fcdd79e023e2244e22231f2a568bafb800c2f9c56938",
        "uploadedAt": "2026-12-21T23:26:41.742Z"
      },
      {
        "frame": "lesson-acquaintance-grammar--grammar-details--desktop--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865/lesson-acquaintance-grammar--grammar-details--desktop-ba617063.png",
        "uploadedSha256": "ba61706342d58cf9bff755e5a182cc5bf1973ceb9f88b98a6fb855eb7354fefc",
        "uploadedAt": "2026-12-21T23:26:46.863Z"
      },
      {
        "frame": "lesson-acquaintance-grammar--grammar-presentation--mobile--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865/lesson-acquaintance-grammar--grammar-presentation--mobile-348d5759.png",
        "uploadedSha256": "348d575977d990c240a7f0683fc33fad4e5a05c9020e6e3294618ea92da7cc9d",
        "uploadedAt": "2026-12-21T23:26:50.189Z"
      },
      {
        "frame": "lesson-acquaintance-grammar--grammar-details--mobile--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865/lesson-acquaintance-grammar--grammar-details--mobile-5c63caa0.png",
        "uploadedSha256": "5c63caa0976bf9b4128376fa97e14d2aa9df2b9715c04c0cbd25f8b68eec52cb",
        "uploadedAt": "2026-12-21T23:26:56.147Z"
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
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865/acquaintance-counter-slide--counter-presentation--desktop-892b3d1c.png",
        "uploadedSha256": "892b3d1c7fbf2042c3e180b1280fcc516e92cdeb232c7ae2caed1bf7fa26afbd",
        "uploadedAt": "2026-12-21T23:26:31.432Z"
      },
      {
        "frame": "acquaintance-counter-slide--counter-training-answer--desktop--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865/acquaintance-counter-slide--counter-training-answer--desktop-6efa9a43.png",
        "uploadedSha256": "6efa9a4319894c8ffe0ea4396b4c713a9df24b540f8f273c783deec0a8a103b3",
        "uploadedAt": "2026-12-21T23:26:34.545Z"
      },
      {
        "frame": "acquaintance-counter-slide--counter-presentation--mobile--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865/acquaintance-counter-slide--counter-presentation--mobile-8d93bed5.png",
        "uploadedSha256": "8d93bed58c4704e927eb7f1f24c8e5f488b91b51ea469a85b09d43ca5ad5f525",
        "uploadedAt": "2026-12-21T23:26:36.549Z"
      },
      {
        "frame": "acquaintance-counter-slide--counter-training-answer--mobile--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865/acquaintance-counter-slide--counter-training-answer--mobile-dfe61010.png",
        "uploadedSha256": "dfe61010bb85d87c194421058442595d2ea3d965cbd68cc98c82fc4c27ed5612",
        "uploadedAt": "2026-12-21T23:26:38.993Z"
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
    "id": "variation:lesson-review-body-example",
    "kind": "variation",
    "route": "/lesson",
    "source": "lesson-example-reveal",
    "scenario": "lesson-review-body",
    "screens": [
      "review-body-example-5"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered",
    "feature": "lesson",
    "published": [
      {
        "frame": "lesson-review-body--review-body-example-5--desktop--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865/lesson-review-body--review-body-example-5--desktop-da435f19.png",
        "uploadedSha256": "da435f19bb1340340b712ffed267a67a377180b8e1a17041f0c770df7466cddb",
        "uploadedAt": "2026-12-21T23:27:24.974Z"
      },
      {
        "frame": "lesson-review-body--review-body-example-5--mobile--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865/lesson-review-body--review-body-example-5--mobile-8b07f692.png",
        "uploadedSha256": "8b07f692627f1926227eb4d4973717fa3bd5d9b82c06299775db9c1694b718ed",
        "uploadedAt": "2026-12-21T23:27:36.272Z"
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
      "review-body-quiz-8"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered",
    "feature": "lesson",
    "published": [
      {
        "frame": "lesson-review-body--review-body-quiz-8--desktop--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865/lesson-review-body--review-body-quiz-8--desktop-9d24d80b.png",
        "uploadedSha256": "9d24d80b6df946b9ae3a2d404f5d5b6e2d3d3f989460618b58b32e97bb6ba80d",
        "uploadedAt": "2026-12-21T23:27:31.681Z"
      },
      {
        "frame": "lesson-review-body--review-body-quiz-8--mobile--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865/lesson-review-body--review-body-quiz-8--mobile-b62e41fd.png",
        "uploadedSha256": "b62e41fd78f05f44c4f585213285352887697760036d318e4e28b73759bc606f",
        "uploadedAt": "2026-12-21T23:27:42.026Z"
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
      "review-body-normal-7"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered",
    "feature": "lesson",
    "published": [
      {
        "frame": "lesson-review-body--review-body-normal-7--desktop--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865/lesson-review-body--review-body-normal-7--desktop-9c800648.png",
        "uploadedSha256": "9c8006487fda4db2dfdb9730c50ec98f830d97bb105b39ba2ec3b0fce86e9a29",
        "uploadedAt": "2026-12-21T23:27:27.869Z"
      },
      {
        "frame": "lesson-review-body--review-body-normal-7--mobile--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865/lesson-review-body--review-body-normal-7--mobile-f7cbf4f8.png",
        "uploadedSha256": "f7cbf4f89fd972c6df3d3b70480cf76eca24495b164155376bff5d3a8426bd56",
        "uploadedAt": "2026-12-21T23:27:39.407Z"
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
      "review-body-yesno-1"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered",
    "feature": "lesson",
    "published": [
      {
        "frame": "lesson-review-body--review-body-yesno-1--desktop--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865/lesson-review-body--review-body-yesno-1--desktop-06d6c0c2.png",
        "uploadedSha256": "06d6c0c260bfd0e148952df3e331be6c4782743c5cb813cd79a74950977e743c",
        "uploadedAt": "2026-12-21T23:27:22.242Z"
      },
      {
        "frame": "lesson-review-body--review-body-yesno-1--mobile--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865/lesson-review-body--review-body-yesno-1--mobile-bb49132a.png",
        "uploadedSha256": "bb49132a49a4c1553ecd230c4701d778d00be46634bb45cc5a5ffe0285713dda",
        "uploadedAt": "2026-12-21T23:27:33.568Z"
      }
    ]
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
        "frame": "lesson-grammar-mutated--grammar-mutated-front--desktop--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865/lesson-grammar-mutated--grammar-mutated-front--desktop-5e1e8bb9.png",
        "uploadedSha256": "5e1e8bb90d07d30dd3afe07b9813541b096edd4c3347feb6384efbc9a30e5278",
        "uploadedAt": "2026-12-21T23:27:12.700Z"
      },
      {
        "frame": "lesson-grammar-mutated--grammar-mutated-answer--desktop--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865/lesson-grammar-mutated--grammar-mutated-answer--desktop-f3a0caa7.png",
        "uploadedSha256": "f3a0caa767aac80df94b17c78d052358a3baa4ca2ddf5dde9d8bf335347fa4b6",
        "uploadedAt": "2026-12-21T23:27:16.122Z"
      },
      {
        "frame": "lesson-grammar-mutated--grammar-mutated-front--mobile--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865/lesson-grammar-mutated--grammar-mutated-front--mobile-51b51777.png",
        "uploadedSha256": "51b51777cd317aad1df41cad9f2a9fd5ad3664a9acd9e6158ba5e606341140da",
        "uploadedAt": "2026-12-21T23:27:17.148Z"
      },
      {
        "frame": "lesson-grammar-mutated--grammar-mutated-answer--mobile--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865/lesson-grammar-mutated--grammar-mutated-answer--mobile-67441c13.png",
        "uploadedSha256": "67441c138a533904817fa0f600165c602d080f50e15c1112abe6c5298e7b51ea",
        "uploadedAt": "2026-12-21T23:27:19.512Z"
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
    "published": []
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
    "published": []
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
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865/lesson-empty--lesson-empty--desktop-4b4320d2.png",
        "uploadedSha256": "4b4320d2f632d36bd9244a507c3fccc375227ab167744d5dd439cd06c5884fcc",
        "uploadedAt": "2026-12-21T23:27:06.115Z"
      },
      {
        "frame": "lesson-empty--lesson-empty--mobile--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865/lesson-empty--lesson-empty--mobile-ac29f5d5.png",
        "uploadedSha256": "ac29f5d5a93c565c00562566025241f01bcd44e621400c68543a99ff0bd840b3",
        "uploadedAt": "2026-12-21T23:27:09.893Z"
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
  "lesson-acquaintance-word-reading--word-presentation--desktop--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865/lesson-acquaintance-word-reading--word-presentation--desktop-1aadd5c7.png",
    "uploadedSha256": "1aadd5c74b2900a5e63b194e11c45081c7e6ae67fa472a093f2f7a40a8a569c0",
    "uploadedAt": "2026-12-21T23:26:59.222Z"
  },
  "lesson-acquaintance-word-reading--word-presentation--mobile--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865/lesson-acquaintance-word-reading--word-presentation--mobile-e07692c5.png",
    "uploadedSha256": "e07692c518c062ec8c90e1af6e101a8ac44a475c5f606081ab72e031286477cb",
    "uploadedAt": "2026-12-21T23:27:02.173Z"
  },
  "lesson-acquaintance-grammar--grammar-answer--desktop--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865/lesson-acquaintance-grammar--grammar-answer--desktop-5f3ef35f.png",
    "uploadedSha256": "5f3ef35f11ebd4d9b3315c385b9766ffe56a4f1bde1c0b3082b2e4f239fe8c37",
    "uploadedAt": "2026-12-21T23:26:44.142Z"
  },
  "lesson-acquaintance-grammar--grammar-answer--mobile--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865/lesson-acquaintance-grammar--grammar-answer--mobile-4ffc6042.png",
    "uploadedSha256": "4ffc6042ff28d65502b087c8a95b3b353cc6190f7957371b4a823397d7638105",
    "uploadedAt": "2026-12-21T23:26:53.218Z"
  },
  "lesson-acquaintance-grammar--grammar-presentation--desktop--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865/lesson-acquaintance-grammar--grammar-presentation--desktop-e5b88c5a.png",
    "uploadedSha256": "e5b88c5a82812b15cfe5fcdd79e023e2244e22231f2a568bafb800c2f9c56938",
    "uploadedAt": "2026-12-21T23:26:41.742Z"
  },
  "lesson-acquaintance-grammar--grammar-details--desktop--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865/lesson-acquaintance-grammar--grammar-details--desktop-ba617063.png",
    "uploadedSha256": "ba61706342d58cf9bff755e5a182cc5bf1973ceb9f88b98a6fb855eb7354fefc",
    "uploadedAt": "2026-12-21T23:26:46.863Z"
  },
  "lesson-acquaintance-grammar--grammar-presentation--mobile--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865/lesson-acquaintance-grammar--grammar-presentation--mobile-348d5759.png",
    "uploadedSha256": "348d575977d990c240a7f0683fc33fad4e5a05c9020e6e3294618ea92da7cc9d",
    "uploadedAt": "2026-12-21T23:26:50.189Z"
  },
  "lesson-acquaintance-grammar--grammar-details--mobile--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865/lesson-acquaintance-grammar--grammar-details--mobile-5c63caa0.png",
    "uploadedSha256": "5c63caa0976bf9b4128376fa97e14d2aa9df2b9715c04c0cbd25f8b68eec52cb",
    "uploadedAt": "2026-12-21T23:26:56.147Z"
  },
  "acquaintance-counter-slide--counter-presentation--desktop--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865/acquaintance-counter-slide--counter-presentation--desktop-892b3d1c.png",
    "uploadedSha256": "892b3d1c7fbf2042c3e180b1280fcc516e92cdeb232c7ae2caed1bf7fa26afbd",
    "uploadedAt": "2026-12-21T23:26:31.432Z"
  },
  "acquaintance-counter-slide--counter-training-answer--desktop--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865/acquaintance-counter-slide--counter-training-answer--desktop-6efa9a43.png",
    "uploadedSha256": "6efa9a4319894c8ffe0ea4396b4c713a9df24b540f8f273c783deec0a8a103b3",
    "uploadedAt": "2026-12-21T23:26:34.545Z"
  },
  "acquaintance-counter-slide--counter-presentation--mobile--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865/acquaintance-counter-slide--counter-presentation--mobile-8d93bed5.png",
    "uploadedSha256": "8d93bed58c4704e927eb7f1f24c8e5f488b91b51ea469a85b09d43ca5ad5f525",
    "uploadedAt": "2026-12-21T23:26:36.549Z"
  },
  "acquaintance-counter-slide--counter-training-answer--mobile--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865/acquaintance-counter-slide--counter-training-answer--mobile-dfe61010.png",
    "uploadedSha256": "dfe61010bb85d87c194421058442595d2ea3d965cbd68cc98c82fc4c27ed5612",
    "uploadedAt": "2026-12-21T23:26:38.993Z"
  },
  "lesson-review-body--review-body-example-5--desktop--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865/lesson-review-body--review-body-example-5--desktop-da435f19.png",
    "uploadedSha256": "da435f19bb1340340b712ffed267a67a377180b8e1a17041f0c770df7466cddb",
    "uploadedAt": "2026-12-21T23:27:24.974Z"
  },
  "lesson-review-body--review-body-example-5--mobile--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865/lesson-review-body--review-body-example-5--mobile-8b07f692.png",
    "uploadedSha256": "8b07f692627f1926227eb4d4973717fa3bd5d9b82c06299775db9c1694b718ed",
    "uploadedAt": "2026-12-21T23:27:36.272Z"
  },
  "lesson-review-body--review-body-quiz-8--desktop--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865/lesson-review-body--review-body-quiz-8--desktop-9d24d80b.png",
    "uploadedSha256": "9d24d80b6df946b9ae3a2d404f5d5b6e2d3d3f989460618b58b32e97bb6ba80d",
    "uploadedAt": "2026-12-21T23:27:31.681Z"
  },
  "lesson-review-body--review-body-quiz-8--mobile--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865/lesson-review-body--review-body-quiz-8--mobile-b62e41fd.png",
    "uploadedSha256": "b62e41fd78f05f44c4f585213285352887697760036d318e4e28b73759bc606f",
    "uploadedAt": "2026-12-21T23:27:42.026Z"
  },
  "lesson-review-body--review-body-normal-7--desktop--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865/lesson-review-body--review-body-normal-7--desktop-9c800648.png",
    "uploadedSha256": "9c8006487fda4db2dfdb9730c50ec98f830d97bb105b39ba2ec3b0fce86e9a29",
    "uploadedAt": "2026-12-21T23:27:27.869Z"
  },
  "lesson-review-body--review-body-normal-7--mobile--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865/lesson-review-body--review-body-normal-7--mobile-f7cbf4f8.png",
    "uploadedSha256": "f7cbf4f89fd972c6df3d3b70480cf76eca24495b164155376bff5d3a8426bd56",
    "uploadedAt": "2026-12-21T23:27:39.407Z"
  },
  "lesson-review-body--review-body-yesno-1--desktop--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865/lesson-review-body--review-body-yesno-1--desktop-06d6c0c2.png",
    "uploadedSha256": "06d6c0c260bfd0e148952df3e331be6c4782743c5cb813cd79a74950977e743c",
    "uploadedAt": "2026-12-21T23:27:22.242Z"
  },
  "lesson-review-body--review-body-yesno-1--mobile--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865/lesson-review-body--review-body-yesno-1--mobile-bb49132a.png",
    "uploadedSha256": "bb49132a49a4c1553ecd230c4701d778d00be46634bb45cc5a5ffe0285713dda",
    "uploadedAt": "2026-12-21T23:27:33.568Z"
  },
  "lesson-grammar-mutated--grammar-mutated-front--desktop--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865/lesson-grammar-mutated--grammar-mutated-front--desktop-5e1e8bb9.png",
    "uploadedSha256": "5e1e8bb90d07d30dd3afe07b9813541b096edd4c3347feb6384efbc9a30e5278",
    "uploadedAt": "2026-12-21T23:27:12.700Z"
  },
  "lesson-grammar-mutated--grammar-mutated-answer--desktop--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865/lesson-grammar-mutated--grammar-mutated-answer--desktop-f3a0caa7.png",
    "uploadedSha256": "f3a0caa767aac80df94b17c78d052358a3baa4ca2ddf5dde9d8bf335347fa4b6",
    "uploadedAt": "2026-12-21T23:27:16.122Z"
  },
  "lesson-grammar-mutated--grammar-mutated-front--mobile--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865/lesson-grammar-mutated--grammar-mutated-front--mobile-51b51777.png",
    "uploadedSha256": "51b51777cd317aad1df41cad9f2a9fd5ad3664a9acd9e6158ba5e606341140da",
    "uploadedAt": "2026-12-21T23:27:17.148Z"
  },
  "lesson-grammar-mutated--grammar-mutated-answer--mobile--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865/lesson-grammar-mutated--grammar-mutated-answer--mobile-67441c13.png",
    "uploadedSha256": "67441c138a533904817fa0f600165c602d080f50e15c1112abe6c5298e7b51ea",
    "uploadedAt": "2026-12-21T23:27:19.512Z"
  },
  "lesson-empty--lesson-empty--desktop--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865/lesson-empty--lesson-empty--desktop-4b4320d2.png",
    "uploadedSha256": "4b4320d2f632d36bd9244a507c3fccc375227ab167744d5dd439cd06c5884fcc",
    "uploadedAt": "2026-12-21T23:27:06.115Z"
  },
  "lesson-empty--lesson-empty--mobile--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865/lesson-empty--lesson-empty--mobile-ac29f5d5.png",
    "uploadedSha256": "ac29f5d5a93c565c00562566025241f01bcd44e621400c68543a99ff0bd840b3",
    "uploadedAt": "2026-12-21T23:27:09.893Z"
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
