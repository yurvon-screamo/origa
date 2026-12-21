# Кандзи

## Что видит пользователь

- Практика письма кандзи (экран /kanji/:id) — kanji-writing-practice; размеры: desktop, mobile.
- Список кандзи и дровер добавления (экран /kanji) — kanji-list; размеры: desktop, mobile.
- Список кандзи и дровер добавления (экран /kanji) — kanji-add-drawer; размеры: desktop, mobile.
- Список кандзи и дровер добавления (экран /kanji/:id) — kanji-detail-tabs, kanji-detail-overview; размеры: mobile.

Состояния, которые здесь не снимаются:

- исключено словом владельца 26.11 (excluded-kanji-animation)

<!-- references:generated -->
## План и факт

«План» — эталон из дизайна (каталог `design/`), «факт» — снимок текущей реализации. Строка — состояние, его экран и размер; связь состояния с эталоном ведёт таблица `documentation/design-references.toml`. Блок между маркерами `references:generated` собирает команда `gen-references`, руками его не менять.

| Состояние | Экран | Размер | Факт | План |
| --- | --- | --- | --- | --- |
| `page-kanji-detail` Практика письма кандзи | kanji-writing-practice | desktop | ![факт](screenshots/kanji-writing-practice--kanji-writing-practice--desktop--ru-RU.png) | ![план](../../../../design/screens/kanji-detail-writing/KanjiDetailWriting.png) |
| `page-kanji-detail` Практика письма кандзи | kanji-writing-practice | mobile | ![факт](screenshots/kanji-writing-practice--kanji-writing-practice--mobile--ru-RU.png) | ![план](../../../../design/screens/kanji-detail-writing/KanjiDetailWritingMobile.png) |
| `page-kanji` Список кандзи и дровер добавления | kanji-list | desktop | ![факт](screenshots/kanji--kanji-list--desktop--ru-RU.png) | ![план](../../../../design/screens/kanji/Kanji.png) |
| `page-kanji` Список кандзи и дровер добавления | kanji-list | mobile | ![факт](screenshots/kanji--kanji-list--mobile--ru-RU.png) | ![план](../../../../design/screens/kanji/KanjiMobile.png) |
| `variation-kanji-add-modal` Список кандзи и дровер добавления | kanji-add-drawer | desktop | ![факт](screenshots/kanji--kanji-add-drawer--desktop--ru-RU.png) | ![план](../../../../design/screens/kanji-add-drawer/KanjiAddDrawer.png) |
| `variation-kanji-add-modal` Список кандзи и дровер добавления | kanji-add-drawer | mobile | ![факт](screenshots/kanji--kanji-add-drawer--mobile--ru-RU.png) | ![план](../../../../design/screens/kanji-add-drawer/KanjiAddDrawerMobile.png) |
| `variation-kanji-detail-tabs` Список кандзи и дровер добавления | kanji-detail-tabs | mobile | ![факт](screenshots/kanji--kanji-detail-tabs--mobile--ru-RU.png) | ![план](../../../../design/screens/kanji-detail/KanjiDetailMobile.png) |
| `variation-kanji-detail-tabs` Список кандзи и дровер добавления | kanji-detail-overview | mobile | ![факт](screenshots/kanji--kanji-detail-overview--mobile--ru-RU.png) | ![план](../../../../design/screens/kanji-detail/KanjiDetailMobile.png) |

<!-- /references:generated -->

## Что может сделать пользователь

- Список кандзи и дровер добавления — открыть экран /kanji.
- Практика письма кандзи — зайти в раздел /kanji/:id.

## Индекс состояний

| Состояние | Маршрут | Статус |
| --- | --- | --- |
| page-kanji-detail | /kanji/:id | covered |
| page-kanji | /kanji | covered |
| variation-kanji-add-modal | /kanji | covered |
| variation-kanji-detail-tabs | /kanji/:id | covered |
| excluded-kanji-animation | /kanji/:id | excluded |

Кадры лежат в папке `screenshots/` рядом с этим файлом; полный список состояний и сценариев — в `end2end/documentation/inventory.toml`.
