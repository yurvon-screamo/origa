# Главный экран

## Что видит пользователь

- Главный экран (экран /) — home; размеры: desktop, mobile.
- Главный экран (экран /home) — home; размеры: desktop, mobile.
- Счётчик просроченных карточек (экран /home) — due-counter, due-day-one; размеры: desktop, mobile.
- График точности за месяц (экран /home) — accuracy-chart; размеры: desktop, mobile.
- JLPT-карточка: раскрытая матрица категорий (экран /home) — home-jlpt-details; размеры: desktop, mobile.
- Карточка готовности JFT-Basic (экран /home) — home-jft; размеры: desktop, mobile.

Состояния, которые здесь не снимаются:

- исключено словом владельца 26.11 (excluded-loading-overlay)
- исключено словом владельца 26.11 (excluded-load-error)

<!-- references:generated -->
## План и факт

«План» — эталон из дизайна (каталог `design/`), «факт» — снимок текущей реализации. Строка — состояние, его экран и размер; связь состояния с эталоном ведёт таблица `documentation/design-references.toml`. Блок между маркерами `references:generated` собирает команда `gen-references`, руками его не менять.

| Состояние | Экран | Размер | Факт | План |
| --- | --- | --- | --- | --- |
| `page-home` Главный экран | home | desktop | ![факт](screenshots/home--home--desktop--ru-RU.png) | ![план](../../../../design/screens/home/Home.png) |
| `page-home` Главный экран | home | mobile | ![факт](screenshots/home--home--mobile--ru-RU.png) | ![план](../../../../design/screens/home/HomeMobile.png) |
| `variation-home-due-counter` Счётчик просроченных карточек | due-counter | desktop | ![факт](screenshots/home-due-counter--due-counter--desktop--ru-RU.png) | ![план](../../../../design/screens/home/Home.png) |
| `variation-home-due-counter` Счётчик просроченных карточек | due-counter | mobile | ![факт](screenshots/home-due-counter--due-counter--mobile--ru-RU.png) | ![план](../../../../design/screens/home/HomeMobile.png) |
| `variation-home-due-counter` Счётчик просроченных карточек | due-day-one | desktop | ![факт](screenshots/home-due-counter--due-day-one--desktop--ru-RU.png) | ![план](../../../../design/screens/home/Home.png) |
| `variation-home-due-counter` Счётчик просроченных карточек | due-day-one | mobile | ![факт](screenshots/home-due-counter--due-day-one--mobile--ru-RU.png) | ![план](../../../../design/screens/home/HomeMobile.png) |
| `variation-home-accuracy` График точности за месяц | accuracy-chart | desktop | ![факт](screenshots/home-accuracy-chart--accuracy-chart--desktop--ru-RU.png) | ![план](../../../../design/screens/home/Home.png) |
| `variation-home-accuracy` График точности за месяц | accuracy-chart | mobile | ![факт](screenshots/home-accuracy-chart--accuracy-chart--mobile--ru-RU.png) | ![план](../../../../design/screens/home/HomeMobile.png) |
| `variation-home-jlpt` JLPT-карточка: раскрытая матрица категорий | home-jlpt-details | desktop | ![факт](screenshots/home-jlpt-details--home-jlpt-details--desktop--ru-RU.png) | ![план](../../../../design/screens/home/Home.png) |
| `variation-home-jlpt` JLPT-карточка: раскрытая матрица категорий | home-jlpt-details | mobile | ![факт](screenshots/home-jlpt-details--home-jlpt-details--mobile--ru-RU.png) | ![план](../../../../design/screens/home/HomeMobile.png) |
| `variation-home-jft` Карточка готовности JFT-Basic | home-jft | desktop | ![факт](../capture/screenshots/jft-card--home-jft--desktop--ru-RU.png) | ![план](../../../../design/screens/home/Home.png) |
| `variation-home-jft` Карточка готовности JFT-Basic | home-jft | mobile | ![факт](../capture/screenshots/jft-card--home-jft--mobile--ru-RU.png) | ![план](../../../../design/screens/home/HomeMobile.png) |

<!-- /references:generated -->

## Что может сделать пользователь

- Главный экран — открыть экран /home.
- График точности за месяц — зайти в раздел /home.
- Счётчик просроченных карточек — перейти к экрану /home.
- JLPT-карточка: раскрытая матрица категорий — открыть экран /home.

## Индекс состояний

| Состояние | Маршрут | Статус |
| --- | --- | --- |
| page-root | / | covered |
| page-home | /home | covered |
| variation-home-due-counter | /home | covered |
| variation-home-accuracy | /home | covered |
| variation-home-jlpt | /home | covered |
| variation-home-jft | /home | covered |
| excluded-loading-overlay | — | excluded |
| excluded-load-error | — | excluded |

Кадры лежат в папке `screenshots/` рядом с этим файлом; полный список состояний и сценариев — в `end2end/documentation/inventory.toml`.
