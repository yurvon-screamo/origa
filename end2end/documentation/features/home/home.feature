# language: ru

Функция: Главный экран

  @page-root
  Сценарий: Главный экран
    Допустим пользователь открыл экран /
    Тогда пользователь видит: home (размеры: desktop, mobile).

  @page-home
  Сценарий: Главный экран
    Допустим пользователь открыл экран /home
    Тогда пользователь видит: home (размеры: desktop, mobile).

  @variation-home-accuracy
  Сценарий: График точности за месяц
    Допустим пользователь открыл экран /home
    Тогда пользователь видит: accuracy-chart (размеры: desktop, mobile).

  @variation-home-new-cards
  Сценарий: Горизонт новых карт
    Допустим пользователь открыл экран /home
    Тогда пользователь видит: new-cards-deep-debt, new-cards-next-lesson (размеры: desktop, mobile).

  @variation-home-level
  Сценарий: Карточка уровня: полоса, трети и категории
    Допустим пользователь открыл экран /home
    Тогда пользователь видит: home-level (размеры: desktop, mobile).

  @variation-home-studied-examples
  Сценарий: Изучали сегодня: карточки примеров
    Допустим пользователь открыл экран /home
    Тогда пользователь видит: studied-examples (размеры: desktop, mobile).

  @excluded-loading-overlay
  Сценарий: excluded:loading-overlay
    Допустим пользователь открыл приложение
    Тогда кадр не снимается: исключено словом владельца 26.11

  @excluded-load-error
  Сценарий: excluded:load-error
    Допустим пользователь открыл приложение
    Тогда кадр не снимается: исключено словом владельца 26.11
