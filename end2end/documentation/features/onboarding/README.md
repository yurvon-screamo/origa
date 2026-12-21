# Онбординг

## Что видит пользователь

- Онбординг: прогресс импорта корпуса (экран /onboarding) — progress, scoring; размеры: desktop, mobile.
- Карточка счётчика в разметке (экран /onboarding) — card-*; размеры: desktop, mobile.
- Онбординг: прогресс импорта корпуса (экран /onboarding) — progress; размеры: desktop, mobile.
- Шаги онбординга: intro → load → JLPT → apps → summary (экран /onboarding) — step-intro, step-load, step-jlpt, step-apps, step-progress, step-summary; размеры: desktop, mobile.

<!-- references:generated -->
## План и факт

«План» — эталон из дизайна (каталог `design/`), «факт» — снимок текущей реализации. Строка — состояние, его экран и размер; связь состояния с эталоном ведёт таблица `documentation/design-references.toml`. Блок между маркерами `references:generated` собирает команда `gen-references`, руками его не менять.

| Состояние | Экран | Размер | Факт | План |
| --- | --- | --- | --- | --- |
| `page-onboarding` Онбординг: прогресс импорта корпуса | progress | desktop | ![факт](screenshots/onboarding-import-progress--progress--desktop--ru-RU.png) | ![план](../../../../design/screens/onboarding/Onboarding.png) |
| `page-onboarding` Онбординг: прогресс импорта корпуса | progress | mobile | ![факт](screenshots/onboarding-import-progress--progress--mobile--ru-RU.png) | ![план](../../../../design/screens/onboarding/OnboardingMobile.png) |
| `page-onboarding` Онбординг: прогресс импорта корпуса | scoring | desktop | ![факт](screenshots/onboarding-import-progress--scoring--desktop--ru-RU.png) | ![план](../../../../design/screens/onboarding/Onboarding.png) |
| `page-onboarding` Онбординг: прогресс импорта корпуса | scoring | mobile | ![факт](screenshots/onboarding-import-progress--scoring--mobile--ru-RU.png) | ![план](../../../../design/screens/onboarding/OnboardingMobile.png) |
| `variation-onboarding-counter-scoring` Карточка счётчика в разметке | card-* | desktop | ![факт](screenshots/counter-scoring--card-after--desktop--ru-RU.png) | ![план](../../../../design/screens/onboarding/Onboarding.png) |
| `variation-onboarding-counter-scoring` Карточка счётчика в разметке | card-* | mobile | ![факт](screenshots/counter-scoring--card-after--mobile--ru-RU.png) | ![план](../../../../design/screens/onboarding/OnboardingMobile.png) |
| `variation-onboarding-import-progress` Онбординг: прогресс импорта корпуса | progress | desktop | ![факт](screenshots/onboarding-import-progress--progress--desktop--ru-RU.png) | ![план](../../../../design/screens/onboarding/Onboarding.png) |
| `variation-onboarding-import-progress` Онбординг: прогресс импорта корпуса | progress | mobile | ![факт](screenshots/onboarding-import-progress--progress--mobile--ru-RU.png) | ![план](../../../../design/screens/onboarding/OnboardingMobile.png) |
| `variation-onboarding-steps` Шаги онбординга: intro → load → JLPT → apps → summary | step-intro | desktop | ![факт](screenshots/onboarding-steps--step-intro--desktop--ru-RU.png) | ![план](../../../../design/screens/onboarding/Onboarding.png) |
| `variation-onboarding-steps` Шаги онбординга: intro → load → JLPT → apps → summary | step-intro | mobile | ![факт](screenshots/onboarding-steps--step-intro--mobile--ru-RU.png) | ![план](../../../../design/screens/onboarding/OnboardingMobile.png) |
| `variation-onboarding-steps` Шаги онбординга: intro → load → JLPT → apps → summary | step-load | desktop | ![факт](screenshots/onboarding-steps--step-load--desktop--ru-RU.png) | ![план](../../../../design/screens/onboarding/Onboarding.png) |
| `variation-onboarding-steps` Шаги онбординга: intro → load → JLPT → apps → summary | step-load | mobile | ![факт](screenshots/onboarding-steps--step-load--mobile--ru-RU.png) | ![план](../../../../design/screens/onboarding/OnboardingMobile.png) |
| `variation-onboarding-steps` Шаги онбординга: intro → load → JLPT → apps → summary | step-jlpt | desktop | ![факт](screenshots/onboarding-steps--step-jlpt--desktop--ru-RU.png) | ![план](../../../../design/screens/onboarding/Onboarding.png) |
| `variation-onboarding-steps` Шаги онбординга: intro → load → JLPT → apps → summary | step-jlpt | mobile | ![факт](screenshots/onboarding-steps--step-jlpt--mobile--ru-RU.png) | ![план](../../../../design/screens/onboarding/OnboardingMobile.png) |
| `variation-onboarding-steps` Шаги онбординга: intro → load → JLPT → apps → summary | step-apps | desktop | ![факт](screenshots/onboarding-steps--step-apps--desktop--ru-RU.png) | ![план](../../../../design/screens/onboarding/Onboarding.png) |
| `variation-onboarding-steps` Шаги онбординга: intro → load → JLPT → apps → summary | step-apps | mobile | ![факт](screenshots/onboarding-steps--step-apps--mobile--ru-RU.png) | ![план](../../../../design/screens/onboarding/OnboardingMobile.png) |
| `variation-onboarding-steps` Шаги онбординга: intro → load → JLPT → apps → summary | step-progress | desktop | ![факт](screenshots/onboarding-steps--step-progress--desktop--ru-RU.png) | ![план](../../../../design/screens/onboarding/Onboarding.png) |
| `variation-onboarding-steps` Шаги онбординга: intro → load → JLPT → apps → summary | step-progress | mobile | ![факт](screenshots/onboarding-steps--step-progress--mobile--ru-RU.png) | ![план](../../../../design/screens/onboarding/OnboardingMobile.png) |
| `variation-onboarding-steps` Шаги онбординга: intro → load → JLPT → apps → summary | step-summary | desktop | ![факт](screenshots/onboarding-steps--step-summary--desktop--ru-RU.png) | ![план](../../../../design/screens/onboarding/Onboarding.png) |
| `variation-onboarding-steps` Шаги онбординга: intro → load → JLPT → apps → summary | step-summary | mobile | ![факт](screenshots/onboarding-steps--step-summary--mobile--ru-RU.png) | ![план](../../../../design/screens/onboarding/OnboardingMobile.png) |

<!-- /references:generated -->

## Что может сделать пользователь

- Карточка счётчика в разметке — открыть экран /onboarding.
- Онбординг: прогресс импорта корпуса — зайти в раздел /onboarding.
- Шаги онбординга: intro → load → JLPT → apps → summary — перейти к экрану /onboarding.

## Индекс состояний

| Состояние | Маршрут | Статус |
| --- | --- | --- |
| page-onboarding | /onboarding | covered |
| variation-onboarding-counter-scoring | /onboarding | covered |
| variation-onboarding-import-progress | /onboarding | covered |
| variation-onboarding-steps | /onboarding | covered |

Кадры лежат в папке `screenshots/` рядом с этим файлом; полный список состояний и сценариев — в `end2end/documentation/inventory.toml`.
