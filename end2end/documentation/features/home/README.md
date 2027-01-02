# Главный экран

## Что видит пользователь

- Главный экран (экран /) — home; размеры: desktop, mobile.
- Главный экран (экран /home) — home; размеры: desktop, mobile.
- Горизонт новых карт (экран /home) — new-cards-deep-debt, new-cards-next-lesson; размеры: desktop, mobile.
- График точности за месяц (экран /home) — accuracy-chart; размеры: desktop, mobile.
- Карточка уровня: полоса, трети и категории (экран /home) — home-level; размеры: desktop, mobile.
- Изучали сегодня: карточки примеров (экран /home) — studied-examples; размеры: desktop, mobile.

Состояния, которые здесь не снимаются:

- исключено словом владельца 26.11 (excluded-loading-overlay)
- исключено словом владельца 26.11 (excluded-load-error)

## Что может сделать пользователь

- Главный экран — открыть экран /home.
- График точности за месяц — зайти в раздел /home.
- Карточка уровня: полоса, трети и категории — открыть экран /home.
- Горизонт новых карт — перейти к экрану /home.
- Изучали сегодня: карточки примеров — открыть экран /home.

## Индекс состояний

| Состояние | Маршрут | Статус |
| --- | --- | --- |
| page-root | / | covered |
| page-home | /home | covered |
| variation-home-accuracy | /home | covered |
| variation-home-level | /home | covered |
| variation-home-new-cards | /home | covered |
| variation-home-studied-examples | /home | covered |
| excluded-loading-overlay | — | excluded |
| excluded-load-error | — | excluded |

Кадры лежат в папке `screenshots/` рядом с этим файлом; полный список состояний и сценариев — в `end2end/documentation/inventory.toml`.
