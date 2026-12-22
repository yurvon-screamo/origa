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
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865b/lesson-acquaintance-word-reading--word-presentation--desktop-4f6b2c51.png",
        "uploadedSha256": "4f6b2c51057621b39ad629739c1613f6d430f9ab0e1a92006a316259c3bdd26f",
        "uploadedAt": "2026-12-22T01:30:01.065Z"
      },
      {
        "frame": "lesson-acquaintance-word-reading--word-presentation--mobile--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865b/lesson-acquaintance-word-reading--word-presentation--mobile-093c9bf2.png",
        "uploadedSha256": "093c9bf23bf5e04b915cc7f5c4cf12136f237ba41c94ed938a47bde83425c9c7",
        "uploadedAt": "2026-12-22T01:30:02.233Z"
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
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865b/lesson-acquaintance-grammar--grammar-answer--desktop-cc8a4b12.png",
        "uploadedSha256": "cc8a4b127b8ba1c88b7ed9d414b735142d2e79d419c5872620a8b26d7a587893",
        "uploadedAt": "2026-12-22T01:29:56.647Z"
      },
      {
        "frame": "lesson-acquaintance-grammar--grammar-answer--mobile--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865b/lesson-acquaintance-grammar--grammar-answer--mobile-b5bc71f8.png",
        "uploadedSha256": "b5bc71f88200f846e6ad0a3ea84a191adb98c8f59562e637bd52c550ba7b4ed3",
        "uploadedAt": "2026-12-22T01:29:59.360Z"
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
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865b/lesson-acquaintance-grammar--grammar-presentation--desktop-9d9da9b4.png",
        "uploadedSha256": "9d9da9b4dd2908706630e045a30f19b0c05e18ceabc5389ecefd95454a86db9e",
        "uploadedAt": "2026-12-22T01:29:55.412Z"
      },
      {
        "frame": "lesson-acquaintance-grammar--grammar-details--desktop--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865b/lesson-acquaintance-grammar--grammar-details--desktop-3760e0c4.png",
        "uploadedSha256": "3760e0c4f09016e17420eea875f3594c770136038927673df65e947194203a91",
        "uploadedAt": "2026-12-22T01:29:57.523Z"
      },
      {
        "frame": "lesson-acquaintance-grammar--grammar-presentation--mobile--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865b/lesson-acquaintance-grammar--grammar-presentation--mobile-8fe3c1a2.png",
        "uploadedSha256": "8fe3c1a22c084838c91fa23e3448adb0c7b2b9ac079bd485427be4ca275b8ff4",
        "uploadedAt": "2026-12-22T01:29:58.682Z"
      },
      {
        "frame": "lesson-acquaintance-grammar--grammar-details--mobile--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865b/lesson-acquaintance-grammar--grammar-details--mobile-522108f0.png",
        "uploadedSha256": "522108f0de03f6758a2858eb2e254d8cd7cae20f41ac15203c995a2a529085cd",
        "uploadedAt": "2026-12-22T01:30:00.052Z"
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
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865b/acquaintance-counter-slide--counter-presentation--desktop-85541a8c.png",
        "uploadedSha256": "85541a8cf420368dc186ddd8a0329d812297c4777f8ca668b75423fdedcb6141",
        "uploadedAt": "2026-12-22T01:29:51.736Z"
      },
      {
        "frame": "acquaintance-counter-slide--counter-training-answer--desktop--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865b/acquaintance-counter-slide--counter-training-answer--desktop-ee41a2b1.png",
        "uploadedSha256": "ee41a2b1facd2d55113e19fcbbfcb0318b29772d358bba5617151a91d8354d7e",
        "uploadedAt": "2026-12-22T01:29:52.450Z"
      },
      {
        "frame": "acquaintance-counter-slide--counter-presentation--mobile--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865b/acquaintance-counter-slide--counter-presentation--mobile-27723b55.png",
        "uploadedSha256": "27723b553fbfa66ee33e9caa4084d3271cc9223171c18e963da6960a482996ad",
        "uploadedAt": "2026-12-22T01:29:53.380Z"
      },
      {
        "frame": "acquaintance-counter-slide--counter-training-answer--mobile--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865b/acquaintance-counter-slide--counter-training-answer--mobile-c376c39a.png",
        "uploadedSha256": "c376c39a7939058cc5747d91e3853548f5196dab9448a321afd2eb99d781939c",
        "uploadedAt": "2026-12-22T01:29:54.085Z"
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
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865b/lesson-review-body--review-body-example-5--desktop-bbf0f93a.png",
        "uploadedSha256": "bbf0f93adefbfe53e90e3907c4eeda52e143ed53c0de027c7d1646f2110e1714",
        "uploadedAt": "2026-12-22T01:30:08.302Z"
      },
      {
        "frame": "lesson-review-body--review-body-example-5--mobile--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865b/lesson-review-body--review-body-example-5--mobile-cfd918f3.png",
        "uploadedSha256": "cfd918f3ae052f8aa4d7497b7d1cfe58b9fe2e1c8f3535aaf1357f49ccdbde9a",
        "uploadedAt": "2026-12-22T01:30:11.841Z"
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
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865b/lesson-review-body--review-body-quiz-8--desktop-33b10402.png",
        "uploadedSha256": "33b10402364d5f38563ae10c7acc66a8bce18651181281135ef6ebb493dd3036",
        "uploadedAt": "2026-12-22T01:30:10.314Z"
      },
      {
        "frame": "lesson-review-body--review-body-quiz-8--mobile--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865b/lesson-review-body--review-body-quiz-8--mobile-b29291e3.png",
        "uploadedSha256": "b29291e3f3a0e198b781f903284948ab1839f1b2346376644b2b68ffbe30c425",
        "uploadedAt": "2026-12-22T01:30:13.684Z"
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
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865b/lesson-review-body--review-body-normal-7--desktop-52660a90.png",
        "uploadedSha256": "52660a908e20fb46cad29e1780bb9acf0588dd05407e7fd1e7e0ec885fbe1d57",
        "uploadedAt": "2026-12-22T01:30:09.384Z"
      },
      {
        "frame": "lesson-review-body--review-body-normal-7--mobile--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865b/lesson-review-body--review-body-normal-7--mobile-d930b438.png",
        "uploadedSha256": "d930b43826cca173d7515f30a797ddfecb84da16bb456aba6207f101b6e2423e",
        "uploadedAt": "2026-12-22T01:30:12.434Z"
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
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865b/lesson-review-body--review-body-yesno-1--desktop-e164a37f.png",
        "uploadedSha256": "e164a37f0e9da948d4b33cbebcb6e5490ac476e8b18078b56a266aa673a7c013",
        "uploadedAt": "2026-12-22T01:30:07.611Z"
      },
      {
        "frame": "lesson-review-body--review-body-yesno-1--mobile--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865b/lesson-review-body--review-body-yesno-1--mobile-320a59fc.png",
        "uploadedSha256": "320a59fc2f1d315dc80fb4960f3d991f0e36f1b2cc46cc256700cf43f93b53dd",
        "uploadedAt": "2026-12-22T01:30:11.200Z"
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
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865b/lesson-grammar-mutated--grammar-mutated-front--desktop-61518125.png",
        "uploadedSha256": "6151812593522856705bbab9f233a72110755a7b12b779639e44f9ec3751b6f5",
        "uploadedAt": "2026-12-22T01:30:04.801Z"
      },
      {
        "frame": "lesson-grammar-mutated--grammar-mutated-answer--desktop--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865b/lesson-grammar-mutated--grammar-mutated-answer--desktop-60b64690.png",
        "uploadedSha256": "60b64690eddddd205acd85cbbd20cf03d4fcc5836de2df959b67e65d027452ed",
        "uploadedAt": "2026-12-22T01:30:05.329Z"
      },
      {
        "frame": "lesson-grammar-mutated--grammar-mutated-front--mobile--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865b/lesson-grammar-mutated--grammar-mutated-front--mobile-8e60799f.png",
        "uploadedSha256": "8e60799fba40f76753f8019cbf5c7f4fc2005842eb41e1386c81ad527967eb69",
        "uploadedAt": "2026-12-22T01:30:05.852Z"
      },
      {
        "frame": "lesson-grammar-mutated--grammar-mutated-answer--mobile--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865b/lesson-grammar-mutated--grammar-mutated-answer--mobile-f3ae38f9.png",
        "uploadedSha256": "f3ae38f9b56bc66104f58095f5bc900df3af52fe9069a614f9805b569fd656ce",
        "uploadedAt": "2026-12-22T01:30:06.825Z"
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
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865b/lesson-empty--lesson-empty--desktop-5b6f409a.png",
        "uploadedSha256": "5b6f409a7572d75f679adcd6607b99726d930e51218bc771318160c4e7269b8f",
        "uploadedAt": "2026-12-22T01:30:03.210Z"
      },
      {
        "frame": "lesson-empty--lesson-empty--mobile--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865b/lesson-empty--lesson-empty--mobile-51234131.png",
        "uploadedSha256": "51234131242f1653991eaa4cf2640368a46772796a7df46abf66b217eee4301e",
        "uploadedAt": "2026-12-22T01:30:04.027Z"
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
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865b/lesson-acquaintance-word-reading--word-presentation--desktop-4f6b2c51.png",
    "uploadedSha256": "4f6b2c51057621b39ad629739c1613f6d430f9ab0e1a92006a316259c3bdd26f",
    "uploadedAt": "2026-12-22T01:30:01.065Z"
  },
  "lesson-acquaintance-word-reading--word-presentation--mobile--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865b/lesson-acquaintance-word-reading--word-presentation--mobile-093c9bf2.png",
    "uploadedSha256": "093c9bf23bf5e04b915cc7f5c4cf12136f237ba41c94ed938a47bde83425c9c7",
    "uploadedAt": "2026-12-22T01:30:02.233Z"
  },
  "lesson-acquaintance-grammar--grammar-answer--desktop--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865b/lesson-acquaintance-grammar--grammar-answer--desktop-cc8a4b12.png",
    "uploadedSha256": "cc8a4b127b8ba1c88b7ed9d414b735142d2e79d419c5872620a8b26d7a587893",
    "uploadedAt": "2026-12-22T01:29:56.647Z"
  },
  "lesson-acquaintance-grammar--grammar-answer--mobile--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865b/lesson-acquaintance-grammar--grammar-answer--mobile-b5bc71f8.png",
    "uploadedSha256": "b5bc71f88200f846e6ad0a3ea84a191adb98c8f59562e637bd52c550ba7b4ed3",
    "uploadedAt": "2026-12-22T01:29:59.360Z"
  },
  "lesson-acquaintance-grammar--grammar-presentation--desktop--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865b/lesson-acquaintance-grammar--grammar-presentation--desktop-9d9da9b4.png",
    "uploadedSha256": "9d9da9b4dd2908706630e045a30f19b0c05e18ceabc5389ecefd95454a86db9e",
    "uploadedAt": "2026-12-22T01:29:55.412Z"
  },
  "lesson-acquaintance-grammar--grammar-details--desktop--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865b/lesson-acquaintance-grammar--grammar-details--desktop-3760e0c4.png",
    "uploadedSha256": "3760e0c4f09016e17420eea875f3594c770136038927673df65e947194203a91",
    "uploadedAt": "2026-12-22T01:29:57.523Z"
  },
  "lesson-acquaintance-grammar--grammar-presentation--mobile--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865b/lesson-acquaintance-grammar--grammar-presentation--mobile-8fe3c1a2.png",
    "uploadedSha256": "8fe3c1a22c084838c91fa23e3448adb0c7b2b9ac079bd485427be4ca275b8ff4",
    "uploadedAt": "2026-12-22T01:29:58.682Z"
  },
  "lesson-acquaintance-grammar--grammar-details--mobile--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865b/lesson-acquaintance-grammar--grammar-details--mobile-522108f0.png",
    "uploadedSha256": "522108f0de03f6758a2858eb2e254d8cd7cae20f41ac15203c995a2a529085cd",
    "uploadedAt": "2026-12-22T01:30:00.052Z"
  },
  "acquaintance-counter-slide--counter-presentation--desktop--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865b/acquaintance-counter-slide--counter-presentation--desktop-85541a8c.png",
    "uploadedSha256": "85541a8cf420368dc186ddd8a0329d812297c4777f8ca668b75423fdedcb6141",
    "uploadedAt": "2026-12-22T01:29:51.736Z"
  },
  "acquaintance-counter-slide--counter-training-answer--desktop--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865b/acquaintance-counter-slide--counter-training-answer--desktop-ee41a2b1.png",
    "uploadedSha256": "ee41a2b1facd2d55113e19fcbbfcb0318b29772d358bba5617151a91d8354d7e",
    "uploadedAt": "2026-12-22T01:29:52.450Z"
  },
  "acquaintance-counter-slide--counter-presentation--mobile--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865b/acquaintance-counter-slide--counter-presentation--mobile-27723b55.png",
    "uploadedSha256": "27723b553fbfa66ee33e9caa4084d3271cc9223171c18e963da6960a482996ad",
    "uploadedAt": "2026-12-22T01:29:53.380Z"
  },
  "acquaintance-counter-slide--counter-training-answer--mobile--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865b/acquaintance-counter-slide--counter-training-answer--mobile-c376c39a.png",
    "uploadedSha256": "c376c39a7939058cc5747d91e3853548f5196dab9448a321afd2eb99d781939c",
    "uploadedAt": "2026-12-22T01:29:54.085Z"
  },
  "lesson-review-body--review-body-example-5--desktop--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865b/lesson-review-body--review-body-example-5--desktop-bbf0f93a.png",
    "uploadedSha256": "bbf0f93adefbfe53e90e3907c4eeda52e143ed53c0de027c7d1646f2110e1714",
    "uploadedAt": "2026-12-22T01:30:08.302Z"
  },
  "lesson-review-body--review-body-example-5--mobile--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865b/lesson-review-body--review-body-example-5--mobile-cfd918f3.png",
    "uploadedSha256": "cfd918f3ae052f8aa4d7497b7d1cfe58b9fe2e1c8f3535aaf1357f49ccdbde9a",
    "uploadedAt": "2026-12-22T01:30:11.841Z"
  },
  "lesson-review-body--review-body-quiz-8--desktop--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865b/lesson-review-body--review-body-quiz-8--desktop-33b10402.png",
    "uploadedSha256": "33b10402364d5f38563ae10c7acc66a8bce18651181281135ef6ebb493dd3036",
    "uploadedAt": "2026-12-22T01:30:10.314Z"
  },
  "lesson-review-body--review-body-quiz-8--mobile--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865b/lesson-review-body--review-body-quiz-8--mobile-b29291e3.png",
    "uploadedSha256": "b29291e3f3a0e198b781f903284948ab1839f1b2346376644b2b68ffbe30c425",
    "uploadedAt": "2026-12-22T01:30:13.684Z"
  },
  "lesson-review-body--review-body-normal-7--desktop--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865b/lesson-review-body--review-body-normal-7--desktop-52660a90.png",
    "uploadedSha256": "52660a908e20fb46cad29e1780bb9acf0588dd05407e7fd1e7e0ec885fbe1d57",
    "uploadedAt": "2026-12-22T01:30:09.384Z"
  },
  "lesson-review-body--review-body-normal-7--mobile--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865b/lesson-review-body--review-body-normal-7--mobile-d930b438.png",
    "uploadedSha256": "d930b43826cca173d7515f30a797ddfecb84da16bb456aba6207f101b6e2423e",
    "uploadedAt": "2026-12-22T01:30:12.434Z"
  },
  "lesson-review-body--review-body-yesno-1--desktop--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865b/lesson-review-body--review-body-yesno-1--desktop-e164a37f.png",
    "uploadedSha256": "e164a37f0e9da948d4b33cbebcb6e5490ac476e8b18078b56a266aa673a7c013",
    "uploadedAt": "2026-12-22T01:30:07.611Z"
  },
  "lesson-review-body--review-body-yesno-1--mobile--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865b/lesson-review-body--review-body-yesno-1--mobile-320a59fc.png",
    "uploadedSha256": "320a59fc2f1d315dc80fb4960f3d991f0e36f1b2cc46cc256700cf43f93b53dd",
    "uploadedAt": "2026-12-22T01:30:11.200Z"
  },
  "lesson-grammar-mutated--grammar-mutated-front--desktop--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865b/lesson-grammar-mutated--grammar-mutated-front--desktop-61518125.png",
    "uploadedSha256": "6151812593522856705bbab9f233a72110755a7b12b779639e44f9ec3751b6f5",
    "uploadedAt": "2026-12-22T01:30:04.801Z"
  },
  "lesson-grammar-mutated--grammar-mutated-answer--desktop--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865b/lesson-grammar-mutated--grammar-mutated-answer--desktop-60b64690.png",
    "uploadedSha256": "60b64690eddddd205acd85cbbd20cf03d4fcc5836de2df959b67e65d027452ed",
    "uploadedAt": "2026-12-22T01:30:05.329Z"
  },
  "lesson-grammar-mutated--grammar-mutated-front--mobile--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865b/lesson-grammar-mutated--grammar-mutated-front--mobile-8e60799f.png",
    "uploadedSha256": "8e60799fba40f76753f8019cbf5c7f4fc2005842eb41e1386c81ad527967eb69",
    "uploadedAt": "2026-12-22T01:30:05.852Z"
  },
  "lesson-grammar-mutated--grammar-mutated-answer--mobile--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865b/lesson-grammar-mutated--grammar-mutated-answer--mobile-f3ae38f9.png",
    "uploadedSha256": "f3ae38f9b56bc66104f58095f5bc900df3af52fe9069a614f9805b569fd656ce",
    "uploadedAt": "2026-12-22T01:30:06.825Z"
  },
  "lesson-empty--lesson-empty--desktop--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865b/lesson-empty--lesson-empty--desktop-5b6f409a.png",
    "uploadedSha256": "5b6f409a7572d75f679adcd6607b99726d930e51218bc771318160c4e7269b8f",
    "uploadedAt": "2026-12-22T01:30:03.210Z"
  },
  "lesson-empty--lesson-empty--mobile--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865b/lesson-empty--lesson-empty--mobile-51234131.png",
    "uploadedSha256": "51234131242f1653991eaa4cf2640368a46772796a7df46abf66b217eee4301e",
    "uploadedAt": "2026-12-22T01:30:04.027Z"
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
