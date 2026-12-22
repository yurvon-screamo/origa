# Фразы

## Что видит пользователь

- Поповер токена с кнопкой жалобы (экран /phrases) — token-popup-report; размеры: desktop, mobile.
- Карточка фразы с прод-тире (#914) (экран /phrases) — phrases-list-clean, lesson-phrase-question-clean; размеры: desktop, mobile.

<!-- references:generated -->
## План и факт

«План» — эталон из дизайна (каталог `design/`), «факт» — снимок текущей реализации. Строка — состояние, его экран и размер; связь состояния с эталоном ведёт таблица `documentation/design-references.toml`. Блок между маркерами `references:generated` собирает команда `gen-references`, руками его не менять.

| Состояние | Экран | Размер | Факт | План |
| --- | --- | --- | --- | --- |
| `page-phrases` Поповер токена с кнопкой жалобы | token-popup-report | desktop | ![факт](../capture/screenshots/token-popup--token-popup-report--desktop--ru-RU.png) | ![план](../../../../design/screens/phrases/Phrases.png) |
| `page-phrases` Поповер токена с кнопкой жалобы | token-popup-report | mobile | ![факт](../capture/screenshots/token-popup--token-popup-report--mobile--ru-RU.png) | ![план](../../../../design/screens/phrases/PhrasesMobile.png) |
| `variation-token-popup` Поповер токена с кнопкой жалобы | token-popup-report | desktop | ![факт](../capture/screenshots/token-popup--token-popup-report--desktop--ru-RU.png) | ![план](../../../../design/screens/token-popup/TokenPopup.png) |
| `variation-token-popup` Поповер токена с кнопкой жалобы | token-popup-report | mobile | ![факт](../capture/screenshots/token-popup--token-popup-report--mobile--ru-RU.png) | ![план](../../../../design/screens/token-popup/TokenPopupMobile.png) |
| `variation-phrase-dash` Карточка фразы с прод-тире (#914) | phrases-list-clean | desktop | ![факт](screenshots/phrase-dash-run--phrases-list-clean--desktop--ru-RU.png) | ![план](../../../../design/screens/phrases/Phrases.png) |
| `variation-phrase-dash` Карточка фразы с прод-тире (#914) | phrases-list-clean | mobile | ![факт](screenshots/phrase-dash-run--phrases-list-clean--mobile--ru-RU.png) | ![план](../../../../design/screens/phrases/PhrasesMobile.png) |
| `variation-phrase-dash` Карточка фразы с прод-тире (#914) | lesson-phrase-question-clean | desktop | ![факт](screenshots/phrase-dash-run--lesson-phrase-question-clean--desktop--ru-RU.png) | ![план](../../../../design/screens/lesson-card/LessonCard.png) |
| `variation-phrase-dash` Карточка фразы с прод-тире (#914) | lesson-phrase-question-clean | mobile | ![факт](screenshots/phrase-dash-run--lesson-phrase-question-clean--mobile--ru-RU.png) | ![план](../../../../design/screens/lesson-card/LessonCardMobile.png) |

<!-- /references:generated -->

## Что может сделать пользователь

- Карточка фразы с прод-тире (#914) — открыть экран /phrases.

## Индекс состояний

| Состояние | Маршрут | Статус |
| --- | --- | --- |
| page-phrases | /phrases | covered |
| variation-token-popup | /phrases | covered |
| variation-phrase-dash | /phrases | covered |

Кадры лежат в папке `screenshots/` рядом с этим файлом; полный список состояний и сценариев — в `end2end/documentation/inventory.toml`.
