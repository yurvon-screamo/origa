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

## Что может сделать пользователь

- Главный экран — открыть экран /home и осмотреть его состояния в окне выше.
- График точности за месяц — открыть экран /home и осмотреть его состояния в окне выше.
- Счётчик просроченных карточек — открыть экран /home и осмотреть его состояния в окне выше.
- JLPT-карточка: раскрытая матрица категорий — открыть экран /home и осмотреть его состояния в окне выше.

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
