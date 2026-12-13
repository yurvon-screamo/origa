# Онбординг

## Что видит пользователь

- Онбординг: прогресс импорта корпуса (экран /onboarding) — progress, scoring; размеры: desktop, mobile.
- Карточка счётчика в разметке (экран /onboarding) — card-*; размеры: desktop, mobile.
- Онбординг: прогресс импорта корпуса (экран /onboarding) — progress; размеры: desktop, mobile.
- Шаги онбординга: intro → load → JLPT → apps → summary (экран /onboarding) — step-intro, step-load, step-jlpt, step-apps, step-progress, step-summary; размеры: desktop, mobile.

## Что может сделать пользователь

- Карточка счётчика в разметке — открыть экран /onboarding и осмотреть его состояния в окне выше.
- Онбординг: прогресс импорта корпуса — открыть экран /onboarding и осмотреть его состояния в окне выше.
- Шаги онбординга: intro → load → JLPT → apps → summary — открыть экран /onboarding и осмотреть его состояния в окне выше.

## Индекс состояний

| Состояние | Маршрут | Статус |
| --- | --- | --- |
| page-onboarding | /onboarding | covered |
| variation-onboarding-counter-scoring | /onboarding | covered |
| variation-onboarding-import-progress | /onboarding | covered |
| variation-onboarding-steps | /onboarding | covered |

Кадры лежат в папке `screenshots/` рядом с этим файлом; полный список состояний и сценариев — в `end2end/documentation/inventory.toml`.
