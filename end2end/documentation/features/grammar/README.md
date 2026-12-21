# Грамматика

## Что видит пользователь

- Деталь грамматики: вкладки, практика, удаление (экран /grammar/:id) — grammar-detail-overview; размеры: desktop, mobile.
- Страница грамматики (экран /grammar) — grid-full, grid-viewport; размеры: desktop, mobile.
- Деталь грамматики: вкладки, практика, удаление (экран /grammar/:id) — grammar-detail-overview, grammar-practice-question, grammar-delete-modal; размеры: desktop, mobile.
- Деталь грамматики: вкладки, практика, удаление (экран /grammar/:id) — grammar-practice-answer, grammar-practice-answer-correct, grammar-practice-complete; размеры: desktop, mobile.

Состояния, которые здесь не снимаются:

- режим под выключенным флагом; обязателен при включении (excluded-grammar-practice-mode)

<!-- references:generated -->
## План и факт

«План» — эталон из дизайна (каталог `design/`), «факт» — снимок текущей реализации. Строка — состояние, его экран и размер; связь состояния с эталоном ведёт таблица `documentation/design-references.toml`. Блок между маркерами `references:generated` собирает команда `gen-references`, руками его не менять.

| Состояние | Экран | Размер | Факт | План |
| --- | --- | --- | --- | --- |
| `page-grammar-detail` Деталь грамматики: вкладки, практика, удаление | grammar-detail-overview | desktop | ![факт](screenshots/grammar-detail--grammar-detail-overview--desktop--ru-RU.png) | ![план](../../../../design/screens/grammar-detail/GrammarDetail.png) |
| `page-grammar-detail` Деталь грамматики: вкладки, практика, удаление | grammar-detail-overview | mobile | ![факт](screenshots/grammar-detail--grammar-detail-overview--mobile--ru-RU.png) | ![план](../../../../design/screens/grammar-detail/GrammarDetailMobile.png) |
| `page-grammar` Страница грамматики | grid-full | desktop | ![факт](screenshots/grammar-page--grid-full--desktop--ru-RU.png) | ![план](../../../../design/screens/grammar/Grammar.png) |
| `page-grammar` Страница грамматики | grid-full | mobile | ![факт](screenshots/grammar-page--grid-full--mobile--ru-RU.png) | ![план](../../../../design/screens/grammar/GrammarMobile.png) |
| `page-grammar` Страница грамматики | grid-viewport | desktop | ![факт](screenshots/grammar-page--grid-viewport--desktop--ru-RU.png) | ![план](../../../../design/screens/grammar/Grammar.png) |
| `page-grammar` Страница грамматики | grid-viewport | mobile | ![факт](screenshots/grammar-page--grid-viewport--mobile--ru-RU.png) | ![план](../../../../design/screens/grammar/GrammarMobile.png) |
| `variation-grammar-practice` Деталь грамматики: вкладки, практика, удаление | grammar-detail-overview | desktop | ![факт](screenshots/grammar-detail--grammar-detail-overview--desktop--ru-RU.png) | ![план](../../../../design/screens/grammar-detail/GrammarDetail.png) |
| `variation-grammar-practice` Деталь грамматики: вкладки, практика, удаление | grammar-detail-overview | mobile | ![факт](screenshots/grammar-detail--grammar-detail-overview--mobile--ru-RU.png) | ![план](../../../../design/screens/grammar-detail/GrammarDetailMobile.png) |
| `variation-grammar-practice` Деталь грамматики: вкладки, практика, удаление | grammar-practice-question | desktop | ![факт](screenshots/grammar-detail--grammar-practice-question--desktop--ru-RU.png) | ![план](../../../../design/screens/grammar-detail/GrammarDetail.png) |
| `variation-grammar-practice` Деталь грамматики: вкладки, практика, удаление | grammar-practice-question | mobile | ![факт](screenshots/grammar-detail--grammar-practice-question--mobile--ru-RU.png) | ![план](../../../../design/screens/grammar-detail/GrammarDetailMobile.png) |
| `variation-grammar-practice` Деталь грамматики: вкладки, практика, удаление | grammar-delete-modal | desktop | ![факт](screenshots/grammar-detail--grammar-delete-modal--desktop--ru-RU.png) | ![план](../../../../design/screens/delete-confirm-modal/DeleteConfirmModal.png) |
| `variation-grammar-practice` Деталь грамматики: вкладки, практика, удаление | grammar-delete-modal | mobile | ![факт](screenshots/grammar-detail--grammar-delete-modal--mobile--ru-RU.png) | ![план](../../../../design/screens/delete-confirm-modal/DeleteConfirmModalMobile.png) |
| `variation-grammar-practice-answer-complete` Деталь грамматики: вкладки, практика, удаление | grammar-practice-answer | desktop | ![факт](screenshots/grammar-detail--grammar-practice-answer--desktop--ru-RU.png) | ![план](../../../../design/screens/grammar-detail/GrammarDetail.png) |
| `variation-grammar-practice-answer-complete` Деталь грамматики: вкладки, практика, удаление | grammar-practice-answer | mobile | ![факт](screenshots/grammar-detail--grammar-practice-answer--mobile--ru-RU.png) | ![план](../../../../design/screens/grammar-detail/GrammarDetailMobile.png) |
| `variation-grammar-practice-answer-complete` Деталь грамматики: вкладки, практика, удаление | grammar-practice-answer-correct | desktop | ![факт](screenshots/grammar-detail--grammar-practice-answer-correct--desktop--ru-RU.png) | ![план](../../../../design/screens/grammar-detail/GrammarDetail.png) |
| `variation-grammar-practice-answer-complete` Деталь грамматики: вкладки, практика, удаление | grammar-practice-answer-correct | mobile | ![факт](screenshots/grammar-detail--grammar-practice-answer-correct--mobile--ru-RU.png) | ![план](../../../../design/screens/grammar-detail/GrammarDetailMobile.png) |
| `variation-grammar-practice-answer-complete` Деталь грамматики: вкладки, практика, удаление | grammar-practice-complete | desktop | ![факт](screenshots/grammar-detail--grammar-practice-complete--desktop--ru-RU.png) | ![план](../../../../design/screens/grammar-detail/GrammarDetail.png) |
| `variation-grammar-practice-answer-complete` Деталь грамматики: вкладки, практика, удаление | grammar-practice-complete | mobile | ![факт](screenshots/grammar-detail--grammar-practice-complete--mobile--ru-RU.png) | ![план](../../../../design/screens/grammar-detail/GrammarDetailMobile.png) |

<!-- /references:generated -->

## Что может сделать пользователь

- Деталь грамматики: вкладки, практика, удаление — открыть экран /grammar/:id.
- Страница грамматики — зайти в раздел /grammar.

## Индекс состояний

| Состояние | Маршрут | Статус |
| --- | --- | --- |
| page-grammar-detail | /grammar/:id | covered |
| page-grammar | /grammar | covered |
| variation-grammar-practice | /grammar/:id | covered |
| variation-grammar-practice-answer-complete | /grammar/:id | covered |
| excluded-grammar-practice-mode | /lesson | excluded |

Кадры лежат в папке `screenshots/` рядом с этим файлом; полный список состояний и сценариев — в `end2end/documentation/inventory.toml`.
