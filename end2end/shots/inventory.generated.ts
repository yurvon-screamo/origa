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
  "access-connections": {
    "id": "access-connections",
    "title": "Подключения приложения: список чатботов",
    "route": "/connections",
    "locale": "ru-RU",
    "preset": "fresh"
  },
  "access-connections-empty": {
    "id": "access-connections-empty",
    "title": "Подключения приложения: пустой список",
    "route": "/connections",
    "locale": "ru-RU",
    "preset": "fresh"
  },
  "access-connections-error": {
    "id": "access-connections-error",
    "title": "Подключения приложения: ошибка загрузки",
    "route": "/connections",
    "locale": "ru-RU",
    "preset": "fresh"
  },
  "access-consent": {
    "id": "access-consent",
    "title": "Consent приложения: запрос чатбота на доступ",
    "route": "/consent?client_id=shots-bot&client_name=Shot%20Bot&scope=read%20review%20write&return_to=%2Fauthorize%3Fresponse_type%3Dcode",
    "locale": "ru-RU",
    "preset": "fresh"
  },
  "access-consent-error": {
    "id": "access-consent-error",
    "title": "Consent приложения: битый запрос",
    "route": "/consent",
    "locale": "ru-RU",
    "preset": "fresh"
  },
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
    "title": "Счётчики одного урока: горизонт, бар, итог, «сегодня»",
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
        "kind": "quiz",
        "withinCards": 1,
        "atCard": 1
      },
      "note": "seed 8 deals kanji 題 on card 1 — since uwuwu#3447 a kanji review opens with the meaning quiz, so the kind is quiz; the frames document that card and its report modal (re-pinned uwuwu#3447)"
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
  "home-jlpt-details": {
    "id": "home-jlpt-details",
    "title": "JLPT-карточка: раскрытая матрица категорий",
    "route": "/home",
    "locale": "ru-RU",
    "preset": "onboarded"
  },
  "home-new-cards": {
    "id": "home-new-cards",
    "title": "Горизонт новых карт",
    "route": "/home",
    "locale": "ru-RU",
    "preset": "onboarded"
  },
  "home-studied-examples": {
    "id": "home-studied-examples",
    "title": "Изучали сегодня: карточки примеров",
    "route": "/home",
    "locale": "ru-RU",
    "preset": "studied-today-examples"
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
  "kanji-detail": {
    "id": "kanji-detail",
    "title": "Страница кандзи",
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
  "lesson-kanji-triad": {
    "id": "lesson-kanji-triad",
    "title": "Урок: триада кандзи (значение, чтение, конструктор)",
    "route": "/lesson",
    "locale": "ru-RU",
    "preset": "due-corpus",
    "lessonSeed": {
      "seed": 1,
      "expect": {
        "kind": "quiz",
        "withinCards": 10
      },
      "note": "the due-corpus hand is kanji-only; the first kanji review opens the triad with the meaning quiz (uwuwu#3447). Re-pinned from seed 5 after master #1301 (uwuwu#3486) shifted the deal: seed 5 now opens with a kanji cut into fewer than two tiles, so the review ends after the reading and no constructor follows within 10 cards (uwuwu#3481)"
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
  "lesson-word-quiz": {
    "id": "lesson-word-quiz",
    "title": "Урок: результат квиза по слову",
    "route": "/lesson",
    "locale": "ru-RU",
    "preset": "due-hard-words",
    "lessonSeed": {
      "seed": 11,
      "expect": {
        "kind": "quiz",
        "withinCards": 55
      },
      "note": "the lesson-review-body hand (seed 11): a word quiz on card 8; the walk answers the word quizzes until the miss, the correct answer and dont-know are framed"
    }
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
  "login-oauth-error": {
    "id": "login-oauth-error",
    "title": "Экран входа с сообщением об отказе входа",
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
  "recovery-banner": {
    "id": "recovery-banner",
    "title": "Плашка незагрузившихся словарей",
    "route": "/words",
    "locale": "ru-RU",
    "preset": "with-word"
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
    "id": "page:access-consent",
    "kind": "page",
    "route": "/consent",
    "source": "AccessConsent",
    "scenario": "access-consent",
    "screens": [
      "access-consent"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered"
  },
  {
    "id": "variation:access-consent-error",
    "kind": "variation",
    "route": "/consent",
    "source": "access-consent-error",
    "scenario": "access-consent-error",
    "screens": [
      "access-consent-error"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered"
  },
  {
    "id": "page:access-connections",
    "kind": "page",
    "route": "/connections",
    "source": "AccessConnections",
    "scenario": "access-connections",
    "screens": [
      "access-connections"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered"
  },
  {
    "id": "variation:access-connections-empty",
    "kind": "variation",
    "route": "/connections",
    "source": "access-connections-empty",
    "scenario": "access-connections-empty",
    "screens": [
      "access-connections-empty"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered"
  },
  {
    "id": "variation:access-connections-error",
    "kind": "variation",
    "route": "/connections",
    "source": "access-connections-error",
    "scenario": "access-connections-error",
    "screens": [
      "access-connections-error"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered"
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
    "id": "variation:login-oauth-error",
    "kind": "variation",
    "route": "/login",
    "source": "oauth-error",
    "scenario": "login-oauth-error",
    "screens": [
      "login-oauth-error"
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
    "scenario": "kanji-detail",
    "screens": [
      "kanji-detail"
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
      "acquaintance-training-answer-1",
      "acquaintance-training-answer-2"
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
    "id": "variation:home-new-cards",
    "kind": "variation",
    "route": "/home",
    "source": "today-overview",
    "scenario": "home-new-cards",
    "screens": [
      "new-cards-deep-debt",
      "new-cards-next-lesson"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered"
  },
  {
    "id": "variation:home-studied-examples",
    "kind": "variation",
    "route": "/home",
    "source": "recent-study",
    "scenario": "home-studied-examples",
    "screens": [
      "studied-examples"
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
    "id": "variation:kanji-detail-overview",
    "kind": "variation",
    "route": "/kanji/:id",
    "source": "KanjiDetail",
    "scenario": "kanji",
    "screens": [
      "kanji-detail-overview"
    ],
    "viewports": [
      "mobile"
    ],
    "viewportsReason": "мобильный обзор страницы кандзи (справочник порядка черт, uwuwu#3447); на desktop блок скрыт CSS",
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
      "card-after"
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
    "id": "variation:recovery-banner",
    "kind": "variation",
    "route": "/words",
    "source": "RecoveryBanner",
    "scenario": "recovery-banner",
    "screens": [
      "recovery-banner-waiting"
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
    "id": "variation:lesson-kanji-meaning",
    "kind": "variation",
    "route": "/lesson",
    "source": "KanjiMeaning",
    "scenario": "lesson-kanji-triad",
    "screens": [
      "kanji-meaning-question",
      "kanji-meaning-answer"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered"
  },
  {
    "id": "variation:lesson-kanji-reading",
    "kind": "variation",
    "route": "/lesson",
    "source": "KanjiWordReading",
    "scenario": "lesson-kanji-triad",
    "screens": [
      "kanji-reading-question",
      "kanji-reading-answer"
    ],
    "viewports": [
      "desktop",
      "mobile"
    ],
    "status": "covered"
  },
  {
    "id": "variation:lesson-kanji-constructor",
    "kind": "variation",
    "route": "/lesson",
    "source": "KanjiWriting",
    "scenario": "lesson-kanji-triad",
    "screens": [
      "kanji-constructor-question",
      "kanji-constructor-answer"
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
    "id": "variation:lesson-word-quiz",
    "kind": "variation",
    "route": "/lesson",
    "source": "QuizCorrectPicks",
    "scenario": "lesson-word-quiz",
    "screens": [
      "word-quiz-miss",
      "word-quiz-correct",
      "word-quiz-dont-know"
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
    "id": "page:access-consent",
    "kind": "page",
    "route": "/consent",
    "source": "AccessConsent",
    "scenario": "access-consent",
    "screens": [
      "access-consent"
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
    "id": "variation:access-consent-error",
    "kind": "variation",
    "route": "/consent",
    "source": "access-consent-error",
    "scenario": "access-consent-error",
    "screens": [
      "access-consent-error"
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
    "id": "page:access-connections",
    "kind": "page",
    "route": "/connections",
    "source": "AccessConnections",
    "scenario": "access-connections",
    "screens": [
      "access-connections"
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
    "id": "variation:access-connections-empty",
    "kind": "variation",
    "route": "/connections",
    "source": "access-connections-empty",
    "scenario": "access-connections-empty",
    "screens": [
      "access-connections-empty"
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
    "id": "variation:access-connections-error",
    "kind": "variation",
    "route": "/connections",
    "source": "access-connections-error",
    "scenario": "access-connections-error",
    "screens": [
      "access-connections-error"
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
    "id": "variation:login-oauth-error",
    "kind": "variation",
    "route": "/login",
    "source": "oauth-error",
    "scenario": "login-oauth-error",
    "screens": [
      "login-oauth-error"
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
    "scenario": "kanji-detail",
    "screens": [
      "kanji-detail"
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
      "acquaintance-training-answer-1",
      "acquaintance-training-answer-2"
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
    "id": "variation:home-new-cards",
    "kind": "variation",
    "route": "/home",
    "source": "today-overview",
    "scenario": "home-new-cards",
    "screens": [
      "new-cards-deep-debt",
      "new-cards-next-lesson"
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
    "id": "variation:home-studied-examples",
    "kind": "variation",
    "route": "/home",
    "source": "recent-study",
    "scenario": "home-studied-examples",
    "screens": [
      "studied-examples"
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
    "id": "variation:kanji-detail-overview",
    "kind": "variation",
    "route": "/kanji/:id",
    "source": "KanjiDetail",
    "scenario": "kanji",
    "screens": [
      "kanji-detail-overview"
    ],
    "viewports": [
      "mobile"
    ],
    "viewportsReason": "мобильный обзор страницы кандзи (справочник порядка черт, uwuwu#3447); на desktop блок скрыт CSS",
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
      "card-after"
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
    "id": "variation:recovery-banner",
    "kind": "variation",
    "route": "/words",
    "source": "RecoveryBanner",
    "scenario": "recovery-banner",
    "screens": [
      "recovery-banner-waiting"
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
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865c/lesson-acquaintance-word-reading--word-presentation--desktop-6a83c152.png",
        "uploadedSha256": "6a83c152403623640dca223840e98c3b25d802b73966cef128a44d99329ef1d4",
        "uploadedAt": "2026-12-22T04:08:40.526Z"
      },
      {
        "frame": "lesson-acquaintance-word-reading--word-presentation--mobile--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865c/lesson-acquaintance-word-reading--word-presentation--mobile-8d0157d4.png",
        "uploadedSha256": "8d0157d454d69405efee6a93fb1f4bf902fc052fbc26d49ab846893d1f495191",
        "uploadedAt": "2026-12-22T04:08:42.851Z"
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
        "frame": "lesson-acquaintance-grammar--grammar-answer--mobile--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865c/lesson-acquaintance-grammar--grammar-answer--mobile-fbabe729.png",
        "uploadedSha256": "fbabe7297c3f4c7d4b514b765214504a448e87a197993e536758cbfc57cb6762",
        "uploadedAt": "2026-12-22T04:08:37.788Z"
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
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865c/lesson-acquaintance-grammar--grammar-presentation--desktop-420bf10f.png",
        "uploadedSha256": "420bf10f2b9f75a1d3d5b170c49dc8ff39aac8cb8a42fab058b4a3a2c081aa79",
        "uploadedAt": "2026-12-22T04:08:31.127Z"
      },
      {
        "frame": "lesson-acquaintance-grammar--grammar-details--desktop--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865c/lesson-acquaintance-grammar--grammar-details--desktop-1729c544.png",
        "uploadedSha256": "1729c544cf91080d2c8647df5d87e75edd73668f859939d4d4d230cead7ff6d9",
        "uploadedAt": "2026-12-22T04:08:34.837Z"
      },
      {
        "frame": "lesson-acquaintance-grammar--grammar-presentation--mobile--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865c/lesson-acquaintance-grammar--grammar-presentation--mobile-1976de73.png",
        "uploadedSha256": "1976de73bf0c0166e1f8914483ae569d479eedcc4d8933387b356f6365ad4f6f",
        "uploadedAt": "2026-12-22T04:08:36.507Z"
      },
      {
        "frame": "lesson-acquaintance-grammar--grammar-details--mobile--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865c/lesson-acquaintance-grammar--grammar-details--mobile-bf4088fa.png",
        "uploadedSha256": "bf4088fa1f8c5f8c8eb79217e8bbe8842734757d33d579b0a2080484f3bbc489",
        "uploadedAt": "2026-12-22T04:08:39.043Z"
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
    "published": []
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
    "id": "variation:lesson-kanji-meaning",
    "kind": "variation",
    "route": "/lesson",
    "source": "KanjiMeaning",
    "scenario": "lesson-kanji-triad",
    "screens": [
      "kanji-meaning-question",
      "kanji-meaning-answer"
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
    "id": "variation:lesson-kanji-reading",
    "kind": "variation",
    "route": "/lesson",
    "source": "KanjiWordReading",
    "scenario": "lesson-kanji-triad",
    "screens": [
      "kanji-reading-question",
      "kanji-reading-answer"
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
    "id": "variation:lesson-kanji-constructor",
    "kind": "variation",
    "route": "/lesson",
    "source": "KanjiWriting",
    "scenario": "lesson-kanji-triad",
    "screens": [
      "kanji-constructor-question",
      "kanji-constructor-answer"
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
    "id": "variation:lesson-word-quiz",
    "kind": "variation",
    "route": "/lesson",
    "source": "QuizCorrectPicks",
    "scenario": "lesson-word-quiz",
    "screens": [
      "word-quiz-miss",
      "word-quiz-correct",
      "word-quiz-dont-know"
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
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865c/lesson-review-body--review-body-example-5--desktop-05cbe114.png",
        "uploadedSha256": "05cbe114a7248fa9c081f39048eef44c865a18e13b92f38c4997eb48b8108445",
        "uploadedAt": "2026-12-22T04:08:53.866Z"
      },
      {
        "frame": "lesson-review-body--review-body-example-5--mobile--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865c/lesson-review-body--review-body-example-5--mobile-b56b86aa.png",
        "uploadedSha256": "b56b86aaec2095ab488d6fb3b76fbbd315170078d48bbb12b7bf819f061061cc",
        "uploadedAt": "2026-12-22T04:08:59.608Z"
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
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865c/lesson-review-body--review-body-quiz-8--desktop-e43333f3.png",
        "uploadedSha256": "e43333f3a6c8fe48619cdd467b63564258719935ce2fde045b207c637c4f8298",
        "uploadedAt": "2026-12-22T04:08:57.230Z"
      },
      {
        "frame": "lesson-review-body--review-body-quiz-8--mobile--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865c/lesson-review-body--review-body-quiz-8--mobile-c1189ae1.png",
        "uploadedSha256": "c1189ae1cbfb61c8a50330cb0839de47059ea152495046841b85af73c1c9e763",
        "uploadedAt": "2026-12-22T04:09:01.858Z"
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
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865c/lesson-review-body--review-body-normal-7--desktop-9cba2a16.png",
        "uploadedSha256": "9cba2a16aa005b7e8b27e1593e80c36155d7f2dae14ccf6f01c4a4f1bcd0bdf6",
        "uploadedAt": "2026-12-22T04:08:55.522Z"
      },
      {
        "frame": "lesson-review-body--review-body-normal-7--mobile--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865c/lesson-review-body--review-body-normal-7--mobile-05d8fac7.png",
        "uploadedSha256": "05d8fac793be0f0d43b6f0fe139654a12f2ad6c8d163ac4601f8c5c61cb14ea4",
        "uploadedAt": "2026-12-22T04:09:00.799Z"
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
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865c/lesson-review-body--review-body-yesno-1--desktop-db84efb4.png",
        "uploadedSha256": "db84efb41c06516e2f843cfe49d6e4efb065b858abe528c34fb18a917befa323",
        "uploadedAt": "2026-12-22T04:08:52.409Z"
      },
      {
        "frame": "lesson-review-body--review-body-yesno-1--mobile--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865c/lesson-review-body--review-body-yesno-1--mobile-e4a17faf.png",
        "uploadedSha256": "e4a17faf771d9cb7d095d8ccf82883b87f971f3a93992ee18f4e7c8454f007a2",
        "uploadedAt": "2026-12-22T04:08:58.590Z"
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
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865c/lesson-grammar-mutated--grammar-mutated-front--desktop-8494fd3b.png",
        "uploadedSha256": "8494fd3b047c0db35763a8c02c80ffb6591c4cc9eaa09a9dfca4adfded90e4c4",
        "uploadedAt": "2026-12-22T04:08:48.387Z"
      },
      {
        "frame": "lesson-grammar-mutated--grammar-mutated-answer--desktop--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865c/lesson-grammar-mutated--grammar-mutated-answer--desktop-77197106.png",
        "uploadedSha256": "7719710621488835481bf480307ef595df5107f4a864e719d02947c9194ead36",
        "uploadedAt": "2026-12-22T04:08:49.528Z"
      },
      {
        "frame": "lesson-grammar-mutated--grammar-mutated-front--mobile--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865c/lesson-grammar-mutated--grammar-mutated-front--mobile-351c8881.png",
        "uploadedSha256": "351c888102cfc1aacb5c3fec8f27d440d13745355f57ed8ee2b0285b22523e52",
        "uploadedAt": "2026-12-22T04:08:50.401Z"
      },
      {
        "frame": "lesson-grammar-mutated--grammar-mutated-answer--mobile--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865c/lesson-grammar-mutated--grammar-mutated-answer--mobile-db6c55ef.png",
        "uploadedSha256": "db6c55efd0935969e40ed499bf16f2ec3677d34b4e3bd4857152404d7ed0b5f6",
        "uploadedAt": "2026-12-22T04:08:51.271Z"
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
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865c/lesson-empty--lesson-empty--desktop-f519dfd5.png",
        "uploadedSha256": "f519dfd5a27e5016395d6394d71cb01938f483f40ad1262d2aefb07c64ad3a0c",
        "uploadedAt": "2026-12-22T04:08:45.568Z"
      },
      {
        "frame": "lesson-empty--lesson-empty--mobile--ru-RU",
        "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865c/lesson-empty--lesson-empty--mobile-209e4680.png",
        "uploadedSha256": "209e4680d6e6d28db600129cf8c6119f85f5054ec08f6b43699d8460972711e9",
        "uploadedAt": "2026-12-22T04:08:47.316Z"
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
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865c/lesson-acquaintance-word-reading--word-presentation--desktop-6a83c152.png",
    "uploadedSha256": "6a83c152403623640dca223840e98c3b25d802b73966cef128a44d99329ef1d4",
    "uploadedAt": "2026-12-22T04:08:40.526Z"
  },
  "lesson-acquaintance-word-reading--word-presentation--mobile--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865c/lesson-acquaintance-word-reading--word-presentation--mobile-8d0157d4.png",
    "uploadedSha256": "8d0157d454d69405efee6a93fb1f4bf902fc052fbc26d49ab846893d1f495191",
    "uploadedAt": "2026-12-22T04:08:42.851Z"
  },
  "lesson-acquaintance-grammar--grammar-answer--mobile--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865c/lesson-acquaintance-grammar--grammar-answer--mobile-fbabe729.png",
    "uploadedSha256": "fbabe7297c3f4c7d4b514b765214504a448e87a197993e536758cbfc57cb6762",
    "uploadedAt": "2026-12-22T04:08:37.788Z"
  },
  "lesson-acquaintance-grammar--grammar-presentation--desktop--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865c/lesson-acquaintance-grammar--grammar-presentation--desktop-420bf10f.png",
    "uploadedSha256": "420bf10f2b9f75a1d3d5b170c49dc8ff39aac8cb8a42fab058b4a3a2c081aa79",
    "uploadedAt": "2026-12-22T04:08:31.127Z"
  },
  "lesson-acquaintance-grammar--grammar-details--desktop--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865c/lesson-acquaintance-grammar--grammar-details--desktop-1729c544.png",
    "uploadedSha256": "1729c544cf91080d2c8647df5d87e75edd73668f859939d4d4d230cead7ff6d9",
    "uploadedAt": "2026-12-22T04:08:34.837Z"
  },
  "lesson-acquaintance-grammar--grammar-presentation--mobile--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865c/lesson-acquaintance-grammar--grammar-presentation--mobile-1976de73.png",
    "uploadedSha256": "1976de73bf0c0166e1f8914483ae569d479eedcc4d8933387b356f6365ad4f6f",
    "uploadedAt": "2026-12-22T04:08:36.507Z"
  },
  "lesson-acquaintance-grammar--grammar-details--mobile--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865c/lesson-acquaintance-grammar--grammar-details--mobile-bf4088fa.png",
    "uploadedSha256": "bf4088fa1f8c5f8c8eb79217e8bbe8842734757d33d579b0a2080484f3bbc489",
    "uploadedAt": "2026-12-22T04:08:39.043Z"
  },
  "lesson-review-body--review-body-example-5--desktop--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865c/lesson-review-body--review-body-example-5--desktop-05cbe114.png",
    "uploadedSha256": "05cbe114a7248fa9c081f39048eef44c865a18e13b92f38c4997eb48b8108445",
    "uploadedAt": "2026-12-22T04:08:53.866Z"
  },
  "lesson-review-body--review-body-example-5--mobile--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865c/lesson-review-body--review-body-example-5--mobile-b56b86aa.png",
    "uploadedSha256": "b56b86aaec2095ab488d6fb3b76fbbd315170078d48bbb12b7bf819f061061cc",
    "uploadedAt": "2026-12-22T04:08:59.608Z"
  },
  "lesson-review-body--review-body-quiz-8--desktop--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865c/lesson-review-body--review-body-quiz-8--desktop-e43333f3.png",
    "uploadedSha256": "e43333f3a6c8fe48619cdd467b63564258719935ce2fde045b207c637c4f8298",
    "uploadedAt": "2026-12-22T04:08:57.230Z"
  },
  "lesson-review-body--review-body-quiz-8--mobile--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865c/lesson-review-body--review-body-quiz-8--mobile-c1189ae1.png",
    "uploadedSha256": "c1189ae1cbfb61c8a50330cb0839de47059ea152495046841b85af73c1c9e763",
    "uploadedAt": "2026-12-22T04:09:01.858Z"
  },
  "lesson-review-body--review-body-normal-7--desktop--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865c/lesson-review-body--review-body-normal-7--desktop-9cba2a16.png",
    "uploadedSha256": "9cba2a16aa005b7e8b27e1593e80c36155d7f2dae14ccf6f01c4a4f1bcd0bdf6",
    "uploadedAt": "2026-12-22T04:08:55.522Z"
  },
  "lesson-review-body--review-body-normal-7--mobile--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865c/lesson-review-body--review-body-normal-7--mobile-05d8fac7.png",
    "uploadedSha256": "05d8fac793be0f0d43b6f0fe139654a12f2ad6c8d163ac4601f8c5c61cb14ea4",
    "uploadedAt": "2026-12-22T04:09:00.799Z"
  },
  "lesson-review-body--review-body-yesno-1--desktop--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865c/lesson-review-body--review-body-yesno-1--desktop-db84efb4.png",
    "uploadedSha256": "db84efb41c06516e2f843cfe49d6e4efb065b858abe528c34fb18a917befa323",
    "uploadedAt": "2026-12-22T04:08:52.409Z"
  },
  "lesson-review-body--review-body-yesno-1--mobile--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865c/lesson-review-body--review-body-yesno-1--mobile-e4a17faf.png",
    "uploadedSha256": "e4a17faf771d9cb7d095d8ccf82883b87f971f3a93992ee18f4e7c8454f007a2",
    "uploadedAt": "2026-12-22T04:08:58.590Z"
  },
  "lesson-grammar-mutated--grammar-mutated-front--desktop--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865c/lesson-grammar-mutated--grammar-mutated-front--desktop-8494fd3b.png",
    "uploadedSha256": "8494fd3b047c0db35763a8c02c80ffb6591c4cc9eaa09a9dfca4adfded90e4c4",
    "uploadedAt": "2026-12-22T04:08:48.387Z"
  },
  "lesson-grammar-mutated--grammar-mutated-answer--desktop--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865c/lesson-grammar-mutated--grammar-mutated-answer--desktop-77197106.png",
    "uploadedSha256": "7719710621488835481bf480307ef595df5107f4a864e719d02947c9194ead36",
    "uploadedAt": "2026-12-22T04:08:49.528Z"
  },
  "lesson-grammar-mutated--grammar-mutated-front--mobile--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865c/lesson-grammar-mutated--grammar-mutated-front--mobile-351c8881.png",
    "uploadedSha256": "351c888102cfc1aacb5c3fec8f27d440d13745355f57ed8ee2b0285b22523e52",
    "uploadedAt": "2026-12-22T04:08:50.401Z"
  },
  "lesson-grammar-mutated--grammar-mutated-answer--mobile--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865c/lesson-grammar-mutated--grammar-mutated-answer--mobile-db6c55ef.png",
    "uploadedSha256": "db6c55efd0935969e40ed499bf16f2ec3677d34b4e3bd4857152404d7ed0b5f6",
    "uploadedAt": "2026-12-22T04:08:51.271Z"
  },
  "lesson-empty--lesson-empty--desktop--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865c/lesson-empty--lesson-empty--desktop-f519dfd5.png",
    "uploadedSha256": "f519dfd5a27e5016395d6394d71cb01938f483f40ad1262d2aefb07c64ad3a0c",
    "uploadedAt": "2026-12-22T04:08:45.568Z"
  },
  "lesson-empty--lesson-empty--mobile--ru-RU": {
    "url": "https://s3.origa.uwuwu.net/pr-screenshots/restore-published-2865c/lesson-empty--lesson-empty--mobile-209e4680.png",
    "uploadedSha256": "209e4680d6e6d28db600129cf8c6119f85f5054ec08f6b43699d8460972711e9",
    "uploadedAt": "2026-12-22T04:08:47.316Z"
  }
};

/** Scenario id -> documentation feature folder. */
export const scenarioFeatures: Record<string, string> = {
  "access-connections": "auth",
  "access-connections-empty": "auth",
  "access-connections-error": "auth",
  "access-consent": "auth",
  "access-consent-error": "auth",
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
  "home-jlpt-details": "home",
  "home-new-cards": "home",
  "home-studied-examples": "home",
  "jft-card": "capture",
  "kanji": "kanji",
  "kanji-detail": "kanji",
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
  "lesson-kanji-triad": "lesson",
  "lesson-phrase-listen": "lesson",
  "lesson-review-body": "lesson",
  "lesson-unification": "lesson",
  "lesson-word-quiz": "lesson",
  "lesson-yesno-result": "lesson",
  "lists-empty": "words",
  "login": "auth",
  "login-oauth-error": "auth",
  "onboarding-import-progress": "onboarding",
  "onboarding-steps": "onboarding",
  "phrase-dash-run": "phrases",
  "profile": "profile",
  "recovery-banner": "words",
  "sets": "sets",
  "token-popup": "capture",
  "token-popup-add": "capture",
  "word-examples": "words",
  "words": "words",
  "words-add": "words",
  "words-grid": "words"
};
