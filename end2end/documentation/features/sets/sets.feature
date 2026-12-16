# language: ru

Функция: Сеты

  @page-sets
  Сценарий: Сеты: фильтры и предпросмотр импорта
    Допустим пользователь открыл экран /sets
    Тогда пользователь видит: sets-list (размеры: desktop, mobile).

  @variation-sets-jft-badge
  Сценарий: Карточка готовности JFT-Basic
    Допустим пользователь открыл экран /sets
    Тогда пользователь видит: sets-jft-badge (размеры: desktop, mobile).

  @variation-sets-import
  Сценарий: Сеты: фильтры и предпросмотр импорта
    Допустим пользователь открыл экран /sets
    Тогда пользователь видит: sets-filters, sets-import-found (размеры: desktop, mobile).

  @variation-sets-import-empty
  Сценарий: variation:sets-import-empty
    Допустим пользователь открыл экран /sets
    Тогда кадр не снимается: сценарий sets снимает sets-import-found, но не пустое состояние импорта; экрана sets-import-empty нет ни в одном сценарии — исключено до появления сценария (uwuwu#1691)
