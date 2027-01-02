# language: ru

Функция: Онбординг

  @page-onboarding
  Сценарий: Онбординг: прогресс импорта корпуса
    Допустим пользователь открыл экран /onboarding
    Тогда пользователь видит: progress, scoring (размеры: desktop, mobile).

  @variation-onboarding-counter-scoring
  Сценарий: Карточка счётчика в разметке
    Допустим пользователь открыл экран /onboarding
    Тогда пользователь видит: card-after (размеры: desktop, mobile).

  @variation-onboarding-import-progress
  Сценарий: Онбординг: прогресс импорта корпуса
    Допустим пользователь открыл экран /onboarding
    Тогда пользователь видит: progress (размеры: desktop, mobile).

  @variation-onboarding-steps
  Сценарий: Шаги онбординга: intro → load → JLPT → apps → summary
    Допустим пользователь открыл экран /onboarding
    Тогда пользователь видит: step-intro, step-load, step-jlpt, step-apps, step-progress, step-summary (размеры: desktop, mobile).
