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

<!-- references:generated -->
## План и факт

«План» — эталон из дизайна (каталог `design/`), «факт» — снимок текущей реализации. Строка — состояние, его экран и размер; связь состояния с эталоном ведёт таблица `documentation/design-references.toml`. Блок между маркерами `references:generated` собирает команда `gen-references`, руками его не менять.

| Состояние | Экран | Размер | Факт | План |
| --- | --- | --- | --- | --- |
| `page-words` Экран «Слова» | words | desktop | ![факт](screenshots/words--words--desktop--ru-RU.png) | ![план](../../../../design/screens/words/Words.png) |
| `page-words` Экран «Слова» | words | mobile | ![факт](screenshots/words--words--mobile--ru-RU.png) | ![план](../../../../design/screens/words/WordsMobile.png) |
| `page-words` Экран «Слова» | words-full | desktop | ![факт](screenshots/words--words-full--desktop--ru-RU.png) | ![план](../../../../design/screens/words/Words.png) |
| `page-words` Экран «Слова» | words-full | mobile | ![факт](screenshots/words--words-full--mobile--ru-RU.png) | ![план](../../../../design/screens/words/WordsMobile.png) |
| `page-word-detail` Слово с примерами | detail-full | desktop | ![факт](screenshots/word-examples--detail-full--desktop--ru-RU.png) | ![план](../../../../design/screens/word-detail/WordDetail.png) |
| `page-word-detail` Слово с примерами | detail-full | mobile | ![факт](screenshots/word-examples--detail-full--mobile--ru-RU.png) | ![план](../../../../design/screens/word-detail/WordDetailMobile.png) |
| `page-word-detail` Слово с примерами | detail-viewport | desktop | ![факт](screenshots/word-examples--detail-viewport--desktop--ru-RU.png) | ![план](../../../../design/screens/word-detail/WordDetail.png) |
| `page-word-detail` Слово с примерами | detail-viewport | mobile | ![факт](screenshots/word-examples--detail-viewport--mobile--ru-RU.png) | ![план](../../../../design/screens/word-detail/WordDetailMobile.png) |
| `variation-words-grid` Экран «Слова»: сетка карточек | grid-full | desktop | ![факт](screenshots/words-grid--grid-full--desktop--ru-RU.png) | ![план](../../../../design/screens/words/Words.png) |
| `variation-words-grid` Экран «Слова»: сетка карточек | grid-full | mobile | ![факт](screenshots/words-grid--grid-full--mobile--ru-RU.png) | ![план](../../../../design/screens/words/WordsMobile.png) |
| `variation-words-grid` Экран «Слова»: сетка карточек | grid-viewport | desktop | ![факт](screenshots/words-grid--grid-viewport--desktop--ru-RU.png) | ![план](../../../../design/screens/words/Words.png) |
| `variation-words-grid` Экран «Слова»: сетка карточек | grid-viewport | mobile | ![факт](screenshots/words-grid--grid-viewport--mobile--ru-RU.png) | ![план](../../../../design/screens/words/WordsMobile.png) |
| `variation-words-add-wizard` Мастер добавления слов: ввод и превью | words-add-input | desktop | ![факт](screenshots/words-add--words-add-input--desktop--ru-RU.png) | ![план](../../../../design/screens/words-add-drawer/WordsAddDrawer.png) |
| `variation-words-add-wizard` Мастер добавления слов: ввод и превью | words-add-input | mobile | ![факт](screenshots/words-add--words-add-input--mobile--ru-RU.png) | ![план](../../../../design/screens/words-add-drawer/WordsAddDrawerMobile.png) |
| `variation-words-add-wizard` Мастер добавления слов: ввод и превью | words-add-preview | desktop | ![факт](screenshots/words-add--words-add-preview--desktop--ru-RU.png) | ![план](../../../../design/screens/words-add-preview/WordsAddPreview.png) |
| `variation-words-add-wizard` Мастер добавления слов: ввод и превью | words-add-preview | mobile | ![факт](screenshots/words-add--words-add-preview--mobile--ru-RU.png) | ![план](../../../../design/screens/words-add-preview/WordsAddPreviewMobile.png) |
| `variation-words-add-wizard` Мастер добавления слов: ввод и превью | words-add-anki | desktop | ![факт](screenshots/words-add--words-add-anki--desktop--ru-RU.png) | ![план](../../../../design/screens/words-add-anki/WordsAddAnki.png) |
| `variation-words-add-wizard` Мастер добавления слов: ввод и превью | words-add-anki | mobile | ![факт](screenshots/words-add--words-add-anki--mobile--ru-RU.png) | ![план](../../../../design/screens/words-add-anki/WordsAddAnkiMobile.png) |
| `variation-words-add-wizard` Мастер добавления слов: ввод и превью | words-add-image | desktop | ![факт](screenshots/words-add--words-add-image--desktop--ru-RU.png) | ![план](../../../../design/screens/words-add-image/WordsAddImage.png) |
| `variation-words-add-wizard` Мастер добавления слов: ввод и превью | words-add-image | mobile | ![факт](screenshots/words-add--words-add-image--mobile--ru-RU.png) | ![план](../../../../design/screens/words-add-image/WordsAddImageMobile.png) |
| `variation-words-add-wizard` Мастер добавления слов: ввод и превью | words-add-audio | desktop | ![факт](screenshots/words-add--words-add-audio--desktop--ru-RU.png) | ![план](../../../../design/screens/words-add-audio/WordsAddAudio.png) |
| `variation-words-add-wizard` Мастер добавления слов: ввод и превью | words-add-audio | mobile | ![факт](screenshots/words-add--words-add-audio--mobile--ru-RU.png) | ![план](../../../../design/screens/words-add-audio/WordsAddAudioMobile.png) |
| `variation-token-popup-add` Поповер токена: кнопка «+ В колоду» | token-popup-add-hidden | desktop | ![факт](../capture/screenshots/token-popup-add--token-popup-add-hidden--desktop--ru-RU.png) | ![план](../../../../design/screens/token-popup/TokenPopup.png) |
| `variation-token-popup-add` Поповер токена: кнопка «+ В колоду» | token-popup-add-visible | desktop | ![факт](../capture/screenshots/token-popup-add--token-popup-add-visible--desktop--ru-RU.png) | ![план](../../../../design/screens/token-popup/TokenPopup.png) |
| `variation-token-popup-add` Поповер токена: кнопка «+ В колоду» | token-popup-add-after | desktop | ![факт](../capture/screenshots/token-popup-add--token-popup-add-after--desktop--ru-RU.png) | ![план](../../../../design/screens/token-popup/TokenPopup.png) |

Без плана в дизайне:

- `surface-lists-empty` — в дизайне пустое состояние списка не нарисовано: экран Words показывает заполненный список

<!-- /references:generated -->

## Что может сделать пользователь

- Пустое состояние списка слов — открыть экран /words.
- Слово с примерами — зайти в раздел /words/:word.
- Экран «Слова» — перейти к экрану /words.
- Мастер добавления слов: ввод и превью — открыть экран /words.
- Экран «Слова»: сетка карточек — зайти в раздел /words.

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
