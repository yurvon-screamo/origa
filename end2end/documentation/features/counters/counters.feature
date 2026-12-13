# language: ru

Функция: Счётные суффиксы

  @page-counters-detail
  Сценарий: Детальная карточка счётного суффикса
    Допустим пользователь открыл экран /counters/:id
    Тогда пользователь видит: detail-full, detail-viewport (размеры: desktop, mobile).

  @page-counters
  Сценарий: Список счётных суффиксов и дровер добавления
    Допустим пользователь открыл экран /counters
    Тогда пользователь видит: counters-list (размеры: desktop, mobile).

  @variation-counters-add-drawer
  Сценарий: Список счётных суффиксов и дровер добавления
    Допустим пользователь открыл экран /counters
    Тогда пользователь видит: counters-add-drawer (размеры: desktop, mobile).
