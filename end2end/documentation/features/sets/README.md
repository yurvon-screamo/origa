# Сеты

## Что видит пользователь

- Сеты: фильтры и предпросмотр импорта (экран /sets) — sets-list; размеры: desktop, mobile.
- Карточка готовности JFT-Basic (экран /sets) — sets-jft-badge; размеры: desktop, mobile.
- Сеты: фильтры и предпросмотр импорта (экран /sets) — sets-filters, sets-import-found; размеры: desktop, mobile.

Состояния, которые здесь не снимаются:

- сценарий sets снимает sets-import-found, но не пустое состояние импорта; экрана sets-import-empty нет ни в одном сценарии — исключено до появления сценария (uwuwu#1691) (variation-sets-import-empty)

## Что может сделать пользователь

- Сеты: фильтры и предпросмотр импорта — открыть экран /sets и осмотреть его состояния в окне выше.

## Индекс состояний

| Состояние | Маршрут | Статус |
| --- | --- | --- |
| page-sets | /sets | covered |
| variation-sets-jft-badge | /sets | covered |
| variation-sets-import | /sets | covered |
| variation-sets-import-empty | /sets | excluded |

Кадры лежат в папке `screenshots/` рядом с этим файлом; полный список состояний и сценариев — в `end2end/documentation/inventory.toml`.
