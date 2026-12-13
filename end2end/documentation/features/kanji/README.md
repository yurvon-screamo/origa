# Кандзи

## Что видит пользователь

- Практика письма кандзи (экран /kanji/:id) — kanji-writing-practice; размеры: desktop, mobile.
- Список кандзи и дровер добавления (экран /kanji) — kanji-list; размеры: desktop, mobile.
- Список кандзи и дровер добавления (экран /kanji) — kanji-add-drawer; размеры: desktop, mobile.
- Список кандзи и дровер добавления (экран /kanji/:id) — kanji-detail-tabs, kanji-detail-overview; размеры: mobile.

Состояния, которые здесь не снимаются:

- исключено словом владельца 26.11 (excluded-kanji-animation)

## Что может сделать пользователь

- Список кандзи и дровер добавления — открыть экран /kanji и осмотреть его состояния в окне выше.
- Практика письма кандзи — открыть экран /kanji/:id и осмотреть его состояния в окне выше.

## Индекс состояний

| Состояние | Маршрут | Статус |
| --- | --- | --- |
| page-kanji-detail | /kanji/:id | covered |
| page-kanji | /kanji | covered |
| variation-kanji-add-modal | /kanji | covered |
| variation-kanji-detail-tabs | /kanji/:id | covered |
| excluded-kanji-animation | /kanji/:id | excluded |

Кадры лежат в папке `screenshots/` рядом с этим файлом; полный список состояний и сценариев — в `end2end/documentation/inventory.toml`.
