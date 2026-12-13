# Грамматика

## Что видит пользователь

- Деталь грамматики: вкладки, практика, удаление (экран /grammar/:id) — grammar-detail-overview; размеры: desktop, mobile.
- Страница грамматики (экран /grammar) — grid-full, grid-viewport; размеры: desktop, mobile.
- Деталь грамматики: вкладки, практика, удаление (экран /grammar/:id) — grammar-detail-overview, grammar-practice-question, grammar-delete-modal; размеры: desktop, mobile.
- Деталь грамматики: вкладки, практика, удаление (экран /grammar/:id) — grammar-practice-answer, grammar-practice-answer-correct, grammar-practice-complete; размеры: desktop, mobile.

Состояния, которые здесь не снимаются:

- режим под выключенным флагом; обязателен при включении (excluded-grammar-practice-mode)

## Что может сделать пользователь

- Деталь грамматики: вкладки, практика, удаление — открыть экран /grammar/:id и осмотреть его состояния в окне выше.
- Страница грамматики — открыть экран /grammar и осмотреть его состояния в окне выше.

## Индекс состояний

| Состояние | Маршрут | Статус |
| --- | --- | --- |
| page-grammar-detail | /grammar/:id | covered |
| page-grammar | /grammar | covered |
| variation-grammar-practice | /grammar/:id | covered |
| variation-grammar-practice-answer-complete | /grammar/:id | covered |
| excluded-grammar-practice-mode | /lesson | excluded |

Кадры лежат в папке `screenshots/` рядом с этим файлом; полный список состояний и сценариев — в `end2end/documentation/inventory.toml`.
