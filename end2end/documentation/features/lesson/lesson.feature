# language: ru

Функция: Урок

  @page-lesson
  Сценарий: Единый урок: знакомство, тренировка, тело
    Допустим пользователь открыл экран /lesson
    Тогда пользователь видит: acquaintance-presentation, lesson-complete, acquaintance-training-answer-* (размеры: desktop, mobile).

  @variation-feedback-form
  Сценарий: Форма обратной связи в уроке
    Допустим пользователь открыл экран /lesson
    Тогда пользователь видит: lesson-header-report-disabled, feedback-modal-subject, feedback-modal-reasons, feedback-modal-focus, feedback-modal-filled (размеры: desktop, mobile).

  @variation-acquaintance-word-presentation
  Сценарий: Урок: слово знакомства — кнопка озвучки в карточке
    Допустим пользователь открыл экран /lesson
    Тогда пользователь видит: word-presentation (размеры: desktop, mobile).

  @variation-acquaintance-word-reading-agreement
  Сценарий: Урок: чтение слова знакомства — вопросная сторона и пример совпадают (敵)
    Допустим пользователь открыл экран /lesson
    Тогда пользователь видит: word-presentation (размеры: desktop, mobile).

  @variation-acquaintance-word-audio-front
  Сценарий: Урок: слово знакомства — кнопка озвучки в карточке
    Допустим пользователь открыл экран /lesson
    Тогда пользователь видит: word-training-audio-front (размеры: desktop, mobile).

  @variation-acquaintance-word-fronts
  Сценарий: Урок: слово знакомства — кнопка озвучки в карточке
    Допустим пользователь открыл экран /lesson
    Тогда пользователь видит: word-training-front, word-training-answer (размеры: desktop, mobile).

  @variation-acquaintance-long-translations
  Сценарий: Урок: знакомство — длинный список переводов потоком
    Допустим пользователь открыл экран /lesson
    Тогда пользователь видит: word-presentation-long (размеры: desktop, mobile).

  @variation-acquaintance-kanji-presentation
  Сценарий: Урок: слайд знакомства (кандзи)
    Допустим пользователь открыл экран /lesson
    Тогда пользователь видит: kanji-presentation (размеры: desktop, mobile).

  @variation-acquaintance-grammar-answer
  Сценарий: Урок: ответ знакомства (грамматика)
    Допустим пользователь открыл экран /lesson
    Тогда пользователь видит: grammar-answer (размеры: desktop, mobile).

  @variation-acquaintance-grammar-presentation
  Сценарий: Урок: ответ знакомства (грамматика)
    Допустим пользователь открыл экран /lesson
    Тогда пользователь видит: grammar-presentation, grammar-details (размеры: desktop, mobile).

  @variation-acquaintance-counter-slide
  Сценарий: Рука знакомства: слайд счётного суффикса и ответ
    Допустим пользователь открыл экран /lesson
    Тогда пользователь видит: counter-presentation, counter-training-answer (размеры: desktop, mobile).

  @variation-lesson-example
  Сценарий: Урок: знакомство и ответ
    Допустим пользователь открыл экран /lesson
    Тогда пользователь видит: acquaintance-example (размеры: desktop, mobile).

  @variation-lesson-example-recall
  Сценарий: Урок: карта-пример
    Допустим пользователь открыл экран /lesson
    Тогда пользователь видит: example-question, example-answer (размеры: desktop, mobile).

  @variation-lesson-example-audio
  Сценарий: Урок: пример с кнопкой озвучки
    Допустим пользователь открыл экран /lesson
    Тогда пользователь видит: example-audio-question (размеры: desktop, mobile).

  @variation-lesson-phrase-listen
  Сценарий: Урок: фраза на слух
    Допустим пользователь открыл экран /lesson
    Тогда пользователь видит: phrase-listen-question, phrase-listen-answer (размеры: desktop, mobile).

  @variation-lesson-audio-recall
  Сценарий: Урок: аудио-вспоминание
    Допустим пользователь открыл экран /lesson
    Тогда пользователь видит: audio-recall-question, audio-recall-answer (размеры: desktop, mobile).

  @variation-lesson-quiz-single
  Сценарий: Урок: квиз чтений кандзи
    Допустим пользователь открыл экран /lesson
    Тогда пользователь видит: quiz-question, quiz-answer (размеры: desktop, mobile).

  @variation-lesson-quiz-multi
  Сценарий: Урок: квиз с несколькими ответами
    Допустим пользователь открыл экран /lesson
    Тогда пользователь видит: multi-quiz-question, multi-quiz-result (размеры: desktop, mobile).

  @variation-lesson-writing-card
  Сценарий: Урок: квиз чтений кандзи
    Допустим пользователь открыл экран /lesson
    Тогда пользователь видит: writing-card (размеры: desktop, mobile).

  @variation-lesson-yesno-result
  Сценарий: Урок: результат да/нет-квиза и разворот карточки
    Допустим пользователь открыл экран /lesson
    Тогда пользователь видит: yesno-result, yesno-result-expanded, quiz-result, quiz-result-expanded (размеры: desktop, mobile).

  @variation-lesson-counter-pack
  Сценарий: Пачка связок счётного суффикса в уроке
    Допустим пользователь открыл экран /lesson
    Тогда пользователь видит: pack-front, pack-answer, pack-answer-table (размеры: desktop, mobile).

  @variation-counters-lesson
  Сценарий: Четыре счётчика одного урока: долг, бар, итог, «сегодня»
    Допустим пользователь открыл экран /home
    Тогда пользователь видит: home-before, lesson-complete, home-after (размеры: desktop, mobile).

  @variation-lesson-complete
  Сценарий: Единый урок: знакомство, тренировка, тело
    Допустим пользователь открыл экран /lesson
    Тогда пользователь видит: lesson-complete (размеры: desktop, mobile).

  @variation-lesson-review-body-example
  Сценарий: Тело повторения урока (due-профиль)
    Допустим пользователь открыл экран /lesson
    Тогда пользователь видит: review-body-example-5 (размеры: desktop, mobile).

  @variation-lesson-review-body-quiz
  Сценарий: Тело повторения урока (due-профиль)
    Допустим пользователь открыл экран /lesson
    Тогда пользователь видит: review-body-quiz-8 (размеры: desktop, mobile).

  @variation-lesson-review-body-normal
  Сценарий: Тело повторения урока (due-профиль)
    Допустим пользователь открыл экран /lesson
    Тогда пользователь видит: review-body-normal-7 (размеры: desktop, mobile).

  @variation-lesson-review-body-yesno
  Сценарий: Тело повторения урока (due-профиль)
    Допустим пользователь открыл экран /lesson
    Тогда пользователь видит: review-body-yesno-1 (размеры: desktop, mobile).

  @variation-lesson-review-body-audio-recall
  Сценарий: Урок: аудио-вспоминание
    Допустим пользователь открыл экран /lesson
    Тогда пользователь видит: audio-recall-question, audio-recall-answer (размеры: desktop, mobile).

  @variation-lesson-review-body-counter-bindings
  Сценарий: Пачка связок счётного суффикса в уроке
    Допустим пользователь открыл экран /lesson
    Тогда пользователь видит: pack-front (размеры: desktop, mobile).

  @variation-lesson-review-body-writing
  Сценарий: Урок: квиз чтений кандзи
    Допустим пользователь открыл экран /lesson
    Тогда пользователь видит: writing-card (размеры: desktop, mobile).

  @variation-lesson-card-reversed
  Сценарий: Урок: обратная сторона карточки (Reversed)
    Допустим пользователь открыл экран /lesson
    Тогда пользователь видит: card-reversed-front, card-reversed-answer (размеры: desktop, mobile).

  @variation-lesson-card-grammar-mutated
  Сценарий: Урок: мутированное слово по правилу (GrammarMutated)
    Допустим пользователь открыл экран /lesson
    Тогда пользователь видит: grammar-mutated-front, grammar-mutated-answer (размеры: desktop, mobile).

  @variation-lesson-word-quiz
  Сценарий: Урок: результат квиза по слову
    Допустим пользователь открыл экран /lesson
    Тогда пользователь видит: word-quiz-miss, word-quiz-correct, word-quiz-dont-know (размеры: desktop, mobile).

  @variation-lesson-grammar-quiz
  Сценарий: Урок: квиз по грамматике (GrammarQuiz)
    Допустим пользователь открыл экран /lesson
    Тогда пользователь видит: grammar-quiz-question, grammar-quiz-answer (размеры: desktop, mobile).

  @surface-lesson-empty
  Сценарий: Пустое состояние урока
    Допустим пользователь открыл экран /lesson
    Тогда пользователь видит: lesson-empty (размеры: desktop, mobile).
