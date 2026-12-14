# language: ru

Функция: Фразы

  @page-phrases
  Сценарий: Поповер токена с кнопкой жалобы
    Допустим пользователь открыл экран /phrases
    Тогда пользователь видит: token-popup-report (размеры: desktop, mobile).

  @variation-token-popup
  Сценарий: Поповер токена с кнопкой жалобы
    Допустим пользователь открыл экран /phrases
    Тогда пользователь видит: token-popup-report (размеры: desktop, mobile).

  @variation-phrase-dash
  Сценарий: Карточка фразы с прод-тире (#914)
    Допустим пользователь открыл экран /phrases
    Тогда пользователь видит: phrases-list-clean, lesson-phrase-question-clean (размеры: desktop, mobile).
