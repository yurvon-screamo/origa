# Слова

## Что видит пользователь

- Экран «Слова» (экран /words) — words, words-full; размеры: desktop, mobile.
- Слово с примерами (экран /words/:word) — detail-full, detail-viewport; размеры: desktop, mobile.
- Экран «Слова»: сетка карточек (экран /words) — grid-full, grid-viewport; размеры: desktop, mobile.
- Мастер добавления слов: ввод и превью (экран /words) — words-add-input, words-add-preview, words-add-anki, words-add-image, words-add-audio; размеры: desktop, mobile.
- Поповер токена: кнопка «+ В колоду» (экран /words/:word) — token-popup-add-hidden, token-popup-add-visible, token-popup-add-after; размеры: desktop.
- Пустое состояние списка слов (экран /words) — words-empty; размеры: desktop, mobile.

Состояния, которые здесь не снимаются:

- сценарий words снимает только words/words-full, сценарий sets — sets-filters; экраны words-filters/words-inbox нигде не испускаются — исключено до появления сценария (uwuwu#1691) (variation-words-filters-inbox)
- нативная ветка недостижима в браузерной сборке (excluded-tauri-native-file)
- нативный OCR через device-ai недоступен в браузерной сборке (excluded-tauri-ocr-device-ai)

## Что может сделать пользователь

- Пустое состояние списка слов — открыть экран /words и осмотреть его состояния в окне выше.
- Слово с примерами — открыть экран /words/:word и осмотреть его состояния в окне выше.
- Экран «Слова» — открыть экран /words и осмотреть его состояния в окне выше.
- Мастер добавления слов: ввод и превью — открыть экран /words и осмотреть его состояния в окне выше.
- Экран «Слова»: сетка карточек — открыть экран /words и осмотреть его состояния в окне выше.

## Индекс состояний

| Состояние | Маршрут | Статус |
| --- | --- | --- |
| page-words | /words | covered |
| page-word-detail | /words/:word | covered |
| variation-words-grid | /words | covered |
| variation-words-add-wizard | /words | covered |
| variation-token-popup-add | /words/:word | covered |
| variation-words-filters-inbox | /words | excluded |
| surface-lists-empty | /words | covered |
| excluded-tauri-native-file | — | excluded |
| excluded-tauri-ocr-device-ai | /words | excluded |

Кадры лежат в папке `screenshots/` рядом с этим файлом; полный список состояний и сценариев — в `end2end/documentation/inventory.toml`.
