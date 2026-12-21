# Сеты

## Что видит пользователь

- Сеты: фильтры и предпросмотр импорта (экран /sets) — sets-list; размеры: desktop, mobile.
- Карточка готовности JFT-Basic (экран /sets) — sets-jft-badge; размеры: desktop, mobile.
- Сеты: фильтры и предпросмотр импорта (экран /sets) — sets-filters, sets-import-found; размеры: desktop, mobile.

Состояния, которые здесь не снимаются:

- сценарий sets снимает sets-import-found, но не пустое состояние импорта; экрана sets-import-empty нет ни в одном сценарии — исключено до появления сценария (uwuwu#1691) (variation-sets-import-empty)

<!-- references:generated -->
## План и факт

«План» — эталон из дизайна (каталог `design/`), «факт» — снимок текущей реализации. Строка — состояние, его экран и размер; связь состояния с эталоном ведёт таблица `documentation/design-references.toml`. Блок между маркерами `references:generated` собирает команда `gen-references`, руками его не менять.

| Состояние | Экран | Размер | Факт | План |
| --- | --- | --- | --- | --- |
| `page-sets` Сеты: фильтры и предпросмотр импорта | sets-list | desktop | ![факт](screenshots/sets--sets-list--desktop--ru-RU.png) | ![план](../../../../design/screens/sets/Sets.png) |
| `page-sets` Сеты: фильтры и предпросмотр импорта | sets-list | mobile | ![факт](screenshots/sets--sets-list--mobile--ru-RU.png) | ![план](../../../../design/screens/sets/SetsMobile.png) |
| `variation-sets-jft-badge` Карточка готовности JFT-Basic | sets-jft-badge | desktop | ![факт](../capture/screenshots/jft-card--sets-jft-badge--desktop--ru-RU.png) | ![план](../../../../design/screens/sets/Sets.png) |
| `variation-sets-jft-badge` Карточка готовности JFT-Basic | sets-jft-badge | mobile | ![факт](../capture/screenshots/jft-card--sets-jft-badge--mobile--ru-RU.png) | ![план](../../../../design/screens/sets/SetsMobile.png) |
| `variation-sets-import` Сеты: фильтры и предпросмотр импорта | sets-filters | desktop | ![факт](screenshots/sets--sets-filters--desktop--ru-RU.png) | ![план](../../../../design/screens/sets/Sets.png) |
| `variation-sets-import` Сеты: фильтры и предпросмотр импорта | sets-filters | mobile | ![факт](screenshots/sets--sets-filters--mobile--ru-RU.png) | ![план](../../../../design/screens/sets/SetsMobile.png) |
| `variation-sets-import` Сеты: фильтры и предпросмотр импорта | sets-import-found | desktop | ![факт](screenshots/sets--sets-import-found--desktop--ru-RU.png) | ![план](../../../../design/screens/sets-import-drawer/SetsImportDrawer.png) |
| `variation-sets-import` Сеты: фильтры и предпросмотр импорта | sets-import-found | mobile | ![факт](screenshots/sets--sets-import-found--mobile--ru-RU.png) | ![план](../../../../design/screens/sets-import-drawer/SetsImportDrawerMobile.png) |

<!-- /references:generated -->

## Что может сделать пользователь

- Сеты: фильтры и предпросмотр импорта — открыть экран /sets.

## Индекс состояний

| Состояние | Маршрут | Статус |
| --- | --- | --- |
| page-sets | /sets | covered |
| variation-sets-jft-badge | /sets | covered |
| variation-sets-import | /sets | covered |
| variation-sets-import-empty | /sets | excluded |

Кадры лежат в папке `screenshots/` рядом с этим файлом; полный список состояний и сценариев — в `end2end/documentation/inventory.toml`.
