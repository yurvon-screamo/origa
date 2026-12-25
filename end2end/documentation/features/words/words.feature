# language: ru

Функция: Слова

  @page-words
  Сценарий: Экран «Слова»
    Допустим пользователь открыл экран /words
    Тогда пользователь видит: words, words-full (размеры: desktop, mobile).

  @page-word-detail
  Сценарий: Слово с примерами
    Допустим пользователь открыл экран /words/:word
    Тогда пользователь видит: detail-full, detail-viewport (размеры: desktop, mobile).

  @variation-words-grid
  Сценарий: Экран «Слова»: сетка карточек
    Допустим пользователь открыл экран /words
    Тогда пользователь видит: grid-full, grid-viewport (размеры: desktop, mobile).

  @variation-words-add-wizard
  Сценарий: Мастер добавления слов: ввод и превью
    Допустим пользователь открыл экран /words
    Тогда пользователь видит: words-add-input, words-add-preview, words-add-anki, words-add-image, words-add-audio (размеры: desktop, mobile).

  @variation-recovery-banner
  Сценарий: Плашка незагрузившихся словарей
    Допустим пользователь открыл экран /words
    Тогда пользователь видит: recovery-banner-waiting (размеры: desktop, mobile).

  @variation-token-popup-add
  Сценарий: Поповер токена: кнопка «+ В колоду»
    Допустим пользователь открыл экран /words/:word
    Тогда пользователь видит: token-popup-add-hidden, token-popup-add-visible, token-popup-add-after (размеры: desktop).

  @variation-words-filters-inbox
  Сценарий: variation:words-filters-inbox
    Допустим пользователь открыл экран /words
    Тогда кадр не снимается: сценарий words снимает только words/words-full, сценарий sets — sets-filters; экраны words-filters/words-inbox нигде не испускаются — исключено до появления сценария (uwuwu#1691)

  @surface-lists-empty
  Сценарий: Пустое состояние списка слов
    Допустим пользователь открыл экран /words
    Тогда пользователь видит: words-empty (размеры: desktop, mobile).

  @excluded-tauri-native-file
  Сценарий: excluded:tauri-native-file
    Допустим пользователь открыл приложение
    Тогда кадр не снимается: нативная ветка недостижима в браузерной сборке

  @excluded-tauri-ocr-device-ai
  Сценарий: excluded:tauri-ocr-device-ai
    Допустим пользователь открыл экран /words
    Тогда кадр не снимается: нативный OCR через device-ai недоступен в браузерной сборке
