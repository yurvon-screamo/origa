# Примеры

## Что видит пользователь

- Экран примеров (экран /examples) — examples-list; размеры: desktop, mobile.

<!-- references:generated -->
## План и факт

«План» — эталон из дизайна (каталог `design/`), «факт» — снимок текущей реализации. Строка — состояние, его экран и размер; связь состояния с эталоном ведёт таблица `documentation/design-references.toml`. Блок между маркерами `references:generated` собирает команда `gen-references`, руками его не менять.

| Состояние | Экран | Размер | Факт | План |
| --- | --- | --- | --- | --- |
| `page-examples` Экран примеров | examples-list | desktop | ![факт](screenshots/examples--examples-list--desktop--ru-RU.png) | ![план](../../../../design/screens/examples/Examples.png) |
| `page-examples` Экран примеров | examples-list | mobile | ![факт](screenshots/examples--examples-list--mobile--ru-RU.png) | ![план](../../../../design/screens/examples/ExamplesMobile.png) |

<!-- /references:generated -->

## Что может сделать пользователь

- Экран примеров — открыть экран /examples.

## Индекс состояний

| Состояние | Маршрут | Статус |
| --- | --- | --- |
| page-examples | /examples | covered |

Кадры лежат в папке `screenshots/` рядом с этим файлом; полный список состояний и сценариев — в `end2end/documentation/inventory.toml`.
