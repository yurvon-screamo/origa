# language: ru

Функция: Грамматика

  @page-grammar-detail
  Сценарий: Деталь грамматики: вкладки, практика, удаление
    Допустим пользователь открыл экран /grammar/:id
    Тогда пользователь видит: grammar-detail-overview (размеры: desktop, mobile).

  @page-grammar
  Сценарий: Страница грамматики
    Допустим пользователь открыл экран /grammar
    Тогда пользователь видит: grid-full, grid-viewport (размеры: desktop, mobile).

  @variation-grammar-practice
  Сценарий: Деталь грамматики: вкладки, практика, удаление
    Допустим пользователь открыл экран /grammar/:id
    Тогда пользователь видит: grammar-detail-overview, grammar-practice-question, grammar-delete-modal (размеры: desktop, mobile).

  @variation-grammar-practice-answer-complete
  Сценарий: Деталь грамматики: вкладки, практика, удаление
    Допустим пользователь открыл экран /grammar/:id
    Тогда пользователь видит: grammar-practice-answer, grammar-practice-answer-correct, grammar-practice-complete (размеры: desktop, mobile).

  @excluded-grammar-practice-mode
  Сценарий: excluded:grammar-practice-mode
    Допустим пользователь открыл экран /lesson
    Тогда кадр не снимается: режим под выключенным флагом; обязателен при включении
