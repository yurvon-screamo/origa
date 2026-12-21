# Счётные суффиксы

## Что видит пользователь

- Детальная карточка счётного суффикса (экран /counters/:id) — detail-full, detail-viewport; размеры: desktop, mobile.
- Список счётных суффиксов и дровер добавления (экран /counters) — counters-list; размеры: desktop, mobile.
- Список счётных суффиксов и дровер добавления (экран /counters) — counters-add-drawer; размеры: desktop, mobile.

<!-- references:generated -->
## План и факт

«План» — эталон из дизайна (каталог `design/`), «факт» — снимок текущей реализации. Строка — состояние, его экран и размер; связь состояния с эталоном ведёт таблица `documentation/design-references.toml`. Блок между маркерами `references:generated` собирает команда `gen-references`, руками его не менять.

| Состояние | Экран | Размер | Факт | План |
| --- | --- | --- | --- | --- |
| `page-counters-detail` Детальная карточка счётного суффикса | detail-full | desktop | ![факт](screenshots/counters-detail--detail-full--desktop--ru-RU.png) | ![план](../../../../design/screens/counter-detail/CounterDetail.png) |
| `page-counters-detail` Детальная карточка счётного суффикса | detail-full | mobile | ![факт](screenshots/counters-detail--detail-full--mobile--ru-RU.png) | ![план](../../../../design/screens/counter-detail/CounterDetailMobile.png) |
| `page-counters-detail` Детальная карточка счётного суффикса | detail-viewport | desktop | ![факт](screenshots/counters-detail--detail-viewport--desktop--ru-RU.png) | ![план](../../../../design/screens/counter-detail/CounterDetail.png) |
| `page-counters-detail` Детальная карточка счётного суффикса | detail-viewport | mobile | ![факт](screenshots/counters-detail--detail-viewport--mobile--ru-RU.png) | ![план](../../../../design/screens/counter-detail/CounterDetailMobile.png) |
| `page-counters` Список счётных суффиксов и дровер добавления | counters-list | desktop | ![факт](screenshots/counters--counters-list--desktop--ru-RU.png) | ![план](../../../../design/screens/counters/Counters.png) |
| `page-counters` Список счётных суффиксов и дровер добавления | counters-list | mobile | ![факт](screenshots/counters--counters-list--mobile--ru-RU.png) | ![план](../../../../design/screens/counters/CountersMobile.png) |
| `variation-counters-add-drawer` Список счётных суффиксов и дровер добавления | counters-add-drawer | desktop | ![факт](screenshots/counters--counters-add-drawer--desktop--ru-RU.png) | ![план](../../../../design/screens/counters-add-drawer/CountersAddDrawer.png) |
| `variation-counters-add-drawer` Список счётных суффиксов и дровер добавления | counters-add-drawer | mobile | ![факт](screenshots/counters--counters-add-drawer--mobile--ru-RU.png) | ![план](../../../../design/screens/counters-add-drawer/CountersAddDrawerMobile.png) |

<!-- /references:generated -->

## Что может сделать пользователь

- Список счётных суффиксов и дровер добавления — открыть экран /counters.
- Детальная карточка счётного суффикса — зайти в раздел /counters/:id.

## Индекс состояний

| Состояние | Маршрут | Статус |
| --- | --- | --- |
| page-counters-detail | /counters/:id | covered |
| page-counters | /counters | covered |
| variation-counters-add-drawer | /counters | covered |

Кадры лежат в папке `screenshots/` рядом с этим файлом; полный список состояний и сценариев — в `end2end/documentation/inventory.toml`.
