# language: ru

Функция: Кандзи

  @page-kanji-detail
  Сценарий: Практика письма кандзи
    Допустим пользователь открыл экран /kanji/:id
    Тогда пользователь видит: kanji-writing-practice (размеры: desktop, mobile).

  @page-kanji
  Сценарий: Список кандзи и дровер добавления
    Допустим пользователь открыл экран /kanji
    Тогда пользователь видит: kanji-list (размеры: desktop, mobile).

  @variation-kanji-add-modal
  Сценарий: Список кандзи и дровер добавления
    Допустим пользователь открыл экран /kanji
    Тогда пользователь видит: kanji-add-drawer (размеры: desktop, mobile).

  @variation-kanji-detail-tabs
  Сценарий: Список кандзи и дровер добавления
    Допустим пользователь открыл экран /kanji/:id
    Тогда пользователь видит: kanji-detail-tabs, kanji-detail-overview (размеры: mobile).

  @excluded-kanji-animation
  Сценарий: excluded:kanji-animation
    Допустим пользователь открыл экран /kanji/:id
    Тогда кадр не снимается: исключено словом владельца 26.11
