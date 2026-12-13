# Счётные суффиксы

## Что видит пользователь

- Детальная карточка счётного суффикса (экран /counters/:id) — detail-full, detail-viewport; размеры: desktop, mobile.
- Список счётных суффиксов и дровер добавления (экран /counters) — counters-list; размеры: desktop, mobile.
- Список счётных суффиксов и дровер добавления (экран /counters) — counters-add-drawer; размеры: desktop, mobile.

## Что может сделать пользователь

- Список счётных суффиксов и дровер добавления — открыть экран /counters и осмотреть его состояния в окне выше.
- Детальная карточка счётного суффикса — открыть экран /counters/:id и осмотреть его состояния в окне выше.

## Индекс состояний

| Состояние | Маршрут | Статус |
| --- | --- | --- |
| page-counters-detail | /counters/:id | covered |
| page-counters | /counters | covered |
| variation-counters-add-drawer | /counters | covered |

Кадры лежат в папке `screenshots/` рядом с этим файлом; полный список состояний и сценариев — в `end2end/documentation/inventory.toml`.
