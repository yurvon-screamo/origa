# Урок

## Что видит пользователь

- Единый урок: знакомство, тренировка, тело (экран /lesson) — acquaintance-presentation, lesson-complete, acquaintance-training-answer-*; размеры: desktop, mobile.
- Форма обратной связи в уроке (экран /lesson) — lesson-header-report-disabled, feedback-modal-subject, feedback-modal-reasons, feedback-modal-focus, feedback-modal-filled; размеры: desktop, mobile.
- Урок: слово знакомства — кнопка озвучки в карточке (экран /lesson) — word-presentation; размеры: desktop, mobile.
- Урок: чтение слова знакомства — вопросная сторона и пример совпадают (敵) (экран /lesson) — word-presentation; размеры: desktop, mobile.
- Урок: слово знакомства — кнопка озвучки в карточке (экран /lesson) — word-training-audio-front; размеры: desktop, mobile.
- Урок: слово знакомства — кнопка озвучки в карточке (экран /lesson) — word-training-front, word-training-answer; размеры: desktop, mobile.
- Урок: знакомство — длинный список переводов потоком (экран /lesson) — word-presentation-long; размеры: desktop, mobile.
- Урок: слайд знакомства (кандзи) (экран /lesson) — kanji-presentation; размеры: desktop, mobile.
- Урок: ответ знакомства (грамматика) (экран /lesson) — grammar-answer; размеры: desktop, mobile.
- Урок: ответ знакомства (грамматика) (экран /lesson) — grammar-presentation, grammar-details; размеры: desktop, mobile.
- Рука знакомства: слайд счётного суффикса и ответ (экран /lesson) — counter-presentation, counter-training-answer; размеры: desktop, mobile.
- Урок: знакомство и ответ (экран /lesson) — acquaintance-example; размеры: desktop, mobile.
- Урок: карта-пример (экран /lesson) — example-question, example-answer; размеры: desktop, mobile.
- Урок: пример с кнопкой озвучки (экран /lesson) — example-audio-question; размеры: desktop, mobile.
- Урок: фраза на слух (экран /lesson) — phrase-listen-question, phrase-listen-answer; размеры: desktop, mobile.
- Урок: аудио-вспоминание (экран /lesson) — audio-recall-question, audio-recall-answer; размеры: desktop, mobile.
- Урок: квиз чтений кандзи (экран /lesson) — quiz-question, quiz-answer; размеры: desktop, mobile.
- Урок: квиз с несколькими ответами (экран /lesson) — multi-quiz-question, multi-quiz-result; размеры: desktop, mobile.
- Урок: квиз чтений кандзи (экран /lesson) — writing-card; размеры: desktop, mobile.
- Урок: результат да/нет-квиза и разворот карточки (экран /lesson) — yesno-result, yesno-result-expanded, quiz-result, quiz-result-expanded; размеры: desktop, mobile.
- Пачка связок счётного суффикса в уроке (экран /lesson) — pack-front, pack-answer, pack-answer-table; размеры: desktop, mobile.
- Единый урок: знакомство, тренировка, тело (экран /lesson) — lesson-complete; размеры: desktop, mobile.
- Тело повторения урока (due-профиль) (экран /lesson) — review-body-quiz-8; размеры: desktop, mobile.
- Тело повторения урока (due-профиль) (экран /lesson) — review-body-normal-7; размеры: desktop, mobile.
- Тело повторения урока (due-профиль) (экран /lesson) — review-body-yesno-1; размеры: desktop, mobile.
- Пачка связок счётного суффикса в уроке (экран /lesson) — pack-front; размеры: desktop, mobile.
- Урок: обратная сторона карточки (Reversed) (экран /lesson) — card-reversed-front, card-reversed-answer; размеры: desktop, mobile.
- Урок: мутированное слово по правилу (GrammarMutated) (экран /lesson) — grammar-mutated-front, grammar-mutated-answer; размеры: desktop, mobile.
- Урок: квиз по грамматике (GrammarQuiz) (экран /lesson) — grammar-quiz-question, grammar-quiz-answer; размеры: desktop, mobile.
- Урок: результат квиза по слову (экран /lesson) — word-quiz-miss, word-quiz-correct, word-quiz-dont-know; размеры: desktop, mobile.
- Пустое состояние урока (экран /lesson) — lesson-empty; размеры: desktop, mobile.

<!-- references:generated -->
## План и факт

«План» — эталон из дизайна (каталог `design/`), «факт» — снимок текущей реализации. Строка — состояние, его экран и размер; связь состояния с эталоном ведёт таблица `documentation/design-references.toml`. Блок между маркерами `references:generated` собирает команда `gen-references`, руками его не менять.

| Состояние | Экран | Размер | Факт | План |
| --- | --- | --- | --- | --- |
| `page-lesson` Единый урок: знакомство, тренировка, тело | acquaintance-presentation | desktop | ![факт](screenshots/lesson-unification--acquaintance-presentation--desktop--ru-RU.png) | ![план](../../../../design/screens/lesson-card/LessonCard.png) |
| `page-lesson` Единый урок: знакомство, тренировка, тело | acquaintance-presentation | mobile | ![факт](screenshots/lesson-unification--acquaintance-presentation--mobile--ru-RU.png) | ![план](../../../../design/screens/lesson-card/LessonCardMobile.png) |
| `page-lesson` Единый урок: знакомство, тренировка, тело | lesson-complete | desktop | ![факт](screenshots/lesson-unification--lesson-complete--desktop--ru-RU.png) | ![план](../../../../design/screens/lesson-complete/LessonComplete.png) |
| `page-lesson` Единый урок: знакомство, тренировка, тело | lesson-complete | mobile | ![факт](screenshots/lesson-unification--lesson-complete--mobile--ru-RU.png) | ![план](../../../../design/screens/lesson-complete/LessonCompleteMobile.png) |
| `page-lesson` Единый урок: знакомство, тренировка, тело | acquaintance-training-answer-* | desktop | ![факт](screenshots/lesson-unification--acquaintance-training-answer-1--desktop--ru-RU.png) | ![план](../../../../design/screens/lesson-card/LessonCard.png) |
| `page-lesson` Единый урок: знакомство, тренировка, тело | acquaintance-training-answer-* | mobile | ![факт](screenshots/lesson-unification--acquaintance-training-answer-1--mobile--ru-RU.png) | ![план](../../../../design/screens/lesson-card/LessonCardMobile.png) |
| `variation-feedback-form` Форма обратной связи в уроке | lesson-header-report-disabled | desktop | ![факт](../capture/screenshots/feedback-form--lesson-header-report-disabled--desktop--ru-RU.png) | ![план](../../../../design/screens/feedback-modal/FeedbackModal.png) |
| `variation-feedback-form` Форма обратной связи в уроке | lesson-header-report-disabled | mobile | ![факт](../capture/screenshots/feedback-form--lesson-header-report-disabled--mobile--ru-RU.png) | ![план](../../../../design/screens/feedback-modal/FeedbackModalMobile.png) |
| `variation-feedback-form` Форма обратной связи в уроке | lesson-header-report-disabled | mobile-short | ![факт](../capture/screenshots/feedback-form--lesson-header-report-disabled--mobile-short--ru-RU.png) | ![план](../../../../design/screens/feedback-modal/FeedbackModalMobile.png) |
| `variation-feedback-form` Форма обратной связи в уроке | feedback-modal-subject | desktop | ![факт](../capture/screenshots/feedback-form--feedback-modal-subject--desktop--ru-RU.png) | ![план](../../../../design/screens/feedback-modal/FeedbackModal.png) |
| `variation-feedback-form` Форма обратной связи в уроке | feedback-modal-subject | mobile | ![факт](../capture/screenshots/feedback-form--feedback-modal-subject--mobile--ru-RU.png) | ![план](../../../../design/screens/feedback-modal/FeedbackModalMobile.png) |
| `variation-feedback-form` Форма обратной связи в уроке | feedback-modal-subject | mobile-short | ![факт](../capture/screenshots/feedback-form--feedback-modal-subject--mobile-short--ru-RU.png) | ![план](../../../../design/screens/feedback-modal/FeedbackModalMobile.png) |
| `variation-feedback-form` Форма обратной связи в уроке | feedback-modal-reasons | desktop | ![факт](../capture/screenshots/feedback-form--feedback-modal-reasons--desktop--ru-RU.png) | ![план](../../../../design/screens/feedback-modal/FeedbackModal.png) |
| `variation-feedback-form` Форма обратной связи в уроке | feedback-modal-reasons | mobile | ![факт](../capture/screenshots/feedback-form--feedback-modal-reasons--mobile--ru-RU.png) | ![план](../../../../design/screens/feedback-modal/FeedbackModalMobile.png) |
| `variation-feedback-form` Форма обратной связи в уроке | feedback-modal-reasons | mobile-short | ![факт](../capture/screenshots/feedback-form--feedback-modal-reasons--mobile-short--ru-RU.png) | ![план](../../../../design/screens/feedback-modal/FeedbackModalMobile.png) |
| `variation-feedback-form` Форма обратной связи в уроке | feedback-modal-focus | desktop | ![факт](../capture/screenshots/feedback-form--feedback-modal-focus--desktop--ru-RU.png) | ![план](../../../../design/screens/feedback-modal/FeedbackModal.png) |
| `variation-feedback-form` Форма обратной связи в уроке | feedback-modal-focus | mobile | ![факт](../capture/screenshots/feedback-form--feedback-modal-focus--mobile--ru-RU.png) | ![план](../../../../design/screens/feedback-modal/FeedbackModalMobile.png) |
| `variation-feedback-form` Форма обратной связи в уроке | feedback-modal-focus | mobile-short | ![факт](../capture/screenshots/feedback-form--feedback-modal-focus--mobile-short--ru-RU.png) | ![план](../../../../design/screens/feedback-modal/FeedbackModalMobile.png) |
| `variation-feedback-form` Форма обратной связи в уроке | feedback-modal-filled | desktop | ![факт](../capture/screenshots/feedback-form--feedback-modal-filled--desktop--ru-RU.png) | ![план](../../../../design/screens/feedback-modal/FeedbackModal.png) |
| `variation-feedback-form` Форма обратной связи в уроке | feedback-modal-filled | mobile | ![факт](../capture/screenshots/feedback-form--feedback-modal-filled--mobile--ru-RU.png) | ![план](../../../../design/screens/feedback-modal/FeedbackModalMobile.png) |
| `variation-feedback-form` Форма обратной связи в уроке | feedback-modal-filled | mobile-short | ![факт](../capture/screenshots/feedback-form--feedback-modal-filled--mobile-short--ru-RU.png) | ![план](../../../../design/screens/feedback-modal/FeedbackModalMobile.png) |
| `variation-acquaintance-word-presentation` Урок: слово знакомства — кнопка озвучки в карточке | word-presentation | desktop | ![факт](screenshots/lesson-acquaintance-word--word-presentation--desktop--ru-RU.png) | ![план](../../../../design/screens/lesson-card/LessonCard.png) |
| `variation-acquaintance-word-presentation` Урок: слово знакомства — кнопка озвучки в карточке | word-presentation | mobile | ![факт](screenshots/lesson-acquaintance-word--word-presentation--mobile--ru-RU.png) | ![план](../../../../design/screens/lesson-card/LessonCardMobile.png) |
| `variation-acquaintance-word-reading-agreement` Урок: чтение слова знакомства — вопросная сторона и пример совпадают (敵) | word-presentation | desktop | ![факт](screenshots/lesson-acquaintance-word-reading--word-presentation--desktop--ru-RU.png) | ![план](../../../../design/screens/lesson-card/LessonCard.png) |
| `variation-acquaintance-word-reading-agreement` Урок: чтение слова знакомства — вопросная сторона и пример совпадают (敵) | word-presentation | mobile | ![факт](screenshots/lesson-acquaintance-word-reading--word-presentation--mobile--ru-RU.png) | ![план](../../../../design/screens/lesson-card/LessonCardMobile.png) |
| `variation-acquaintance-word-audio-front` Урок: слово знакомства — кнопка озвучки в карточке | word-training-audio-front | desktop | ![факт](screenshots/lesson-acquaintance-word--word-training-audio-front--desktop--ru-RU.png) | ![план](../../../../design/screens/lesson-card/LessonCard.png) |
| `variation-acquaintance-word-audio-front` Урок: слово знакомства — кнопка озвучки в карточке | word-training-audio-front | mobile | ![факт](screenshots/lesson-acquaintance-word--word-training-audio-front--mobile--ru-RU.png) | ![план](../../../../design/screens/lesson-card/LessonCardMobile.png) |
| `variation-acquaintance-word-fronts` Урок: слово знакомства — кнопка озвучки в карточке | word-training-front | desktop | ![факт](screenshots/lesson-acquaintance-word--word-training-front--desktop--ru-RU.png) | ![план](../../../../design/screens/lesson-card/LessonCard.png) |
| `variation-acquaintance-word-fronts` Урок: слово знакомства — кнопка озвучки в карточке | word-training-front | mobile | ![факт](screenshots/lesson-acquaintance-word--word-training-front--mobile--ru-RU.png) | ![план](../../../../design/screens/lesson-card/LessonCardMobile.png) |
| `variation-acquaintance-word-fronts` Урок: слово знакомства — кнопка озвучки в карточке | word-training-answer | desktop | ![факт](screenshots/lesson-acquaintance-word--word-training-answer--desktop--ru-RU.png) | ![план](../../../../design/screens/lesson-card/LessonCard.png) |
| `variation-acquaintance-word-fronts` Урок: слово знакомства — кнопка озвучки в карточке | word-training-answer | mobile | ![факт](screenshots/lesson-acquaintance-word--word-training-answer--mobile--ru-RU.png) | ![план](../../../../design/screens/lesson-card/LessonCardMobile.png) |
| `variation-acquaintance-long-translations` Урок: знакомство — длинный список переводов потоком | word-presentation-long | desktop | ![факт](screenshots/lesson-acquaintance-long-translations--word-presentation-long--desktop--ru-RU.png) | ![план](../../../../design/screens/lesson-card/LessonCard.png) |
| `variation-acquaintance-long-translations` Урок: знакомство — длинный список переводов потоком | word-presentation-long | mobile | ![факт](screenshots/lesson-acquaintance-long-translations--word-presentation-long--mobile--ru-RU.png) | ![план](../../../../design/screens/lesson-card/LessonCardMobile.png) |
| `variation-acquaintance-kanji-presentation` Урок: слайд знакомства (кандзи) | kanji-presentation | desktop | ![факт](screenshots/lesson-acquaintance-kanji--kanji-presentation--desktop--ru-RU.png) | ![план](../../../../design/screens/lesson-card/LessonCard.png) |
| `variation-acquaintance-kanji-presentation` Урок: слайд знакомства (кандзи) | kanji-presentation | mobile | ![факт](screenshots/lesson-acquaintance-kanji--kanji-presentation--mobile--ru-RU.png) | ![план](../../../../design/screens/lesson-card/LessonCardMobile.png) |
| `variation-acquaintance-grammar-answer` Урок: ответ знакомства (грамматика) | grammar-answer | desktop | ![факт](screenshots/lesson-acquaintance-grammar--grammar-answer--desktop--ru-RU.png) | ![план](../../../../design/screens/lesson-card/LessonCard.png) |
| `variation-acquaintance-grammar-answer` Урок: ответ знакомства (грамматика) | grammar-answer | mobile | ![факт](screenshots/lesson-acquaintance-grammar--grammar-answer--mobile--ru-RU.png) | ![план](../../../../design/screens/lesson-card/LessonCardMobile.png) |
| `variation-acquaintance-grammar-presentation` Урок: ответ знакомства (грамматика) | grammar-presentation | desktop | ![факт](screenshots/lesson-acquaintance-grammar--grammar-presentation--desktop--ru-RU.png) | ![план](../../../../design/screens/lesson-card/LessonCard.png) |
| `variation-acquaintance-grammar-presentation` Урок: ответ знакомства (грамматика) | grammar-presentation | mobile | ![факт](screenshots/lesson-acquaintance-grammar--grammar-presentation--mobile--ru-RU.png) | ![план](../../../../design/screens/lesson-card/LessonCardMobile.png) |
| `variation-acquaintance-grammar-presentation` Урок: ответ знакомства (грамматика) | grammar-details | desktop | ![факт](screenshots/lesson-acquaintance-grammar--grammar-details--desktop--ru-RU.png) | ![план](../../../../design/screens/lesson-card/LessonCard.png) |
| `variation-acquaintance-grammar-presentation` Урок: ответ знакомства (грамматика) | grammar-details | mobile | ![факт](screenshots/lesson-acquaintance-grammar--grammar-details--mobile--ru-RU.png) | ![план](../../../../design/screens/lesson-card/LessonCardMobile.png) |
| `variation-acquaintance-counter-slide` Рука знакомства: слайд счётного суффикса и ответ | counter-presentation | desktop | ![факт](screenshots/acquaintance-counter-slide--counter-presentation--desktop--ru-RU.png) | ![план](../../../../design/screens/lesson-card/LessonCard.png) |
| `variation-acquaintance-counter-slide` Рука знакомства: слайд счётного суффикса и ответ | counter-presentation | mobile | ![факт](screenshots/acquaintance-counter-slide--counter-presentation--mobile--ru-RU.png) | ![план](../../../../design/screens/lesson-card/LessonCardMobile.png) |
| `variation-acquaintance-counter-slide` Рука знакомства: слайд счётного суффикса и ответ | counter-training-answer | desktop | ![факт](screenshots/acquaintance-counter-slide--counter-training-answer--desktop--ru-RU.png) | ![план](../../../../design/screens/lesson-card/LessonCard.png) |
| `variation-acquaintance-counter-slide` Рука знакомства: слайд счётного суффикса и ответ | counter-training-answer | mobile | ![факт](screenshots/acquaintance-counter-slide--counter-training-answer--mobile--ru-RU.png) | ![план](../../../../design/screens/lesson-card/LessonCardMobile.png) |
| `variation-lesson-example` Урок: знакомство и ответ | acquaintance-example | desktop | ![факт](screenshots/lesson-example--acquaintance-example--desktop--ru-RU.png) | ![план](../../../../design/screens/lesson-card/LessonCard.png) |
| `variation-lesson-example` Урок: знакомство и ответ | acquaintance-example | mobile | ![факт](screenshots/lesson-example--acquaintance-example--mobile--ru-RU.png) | ![план](../../../../design/screens/lesson-card/LessonCardMobile.png) |
| `variation-lesson-example-recall` Урок: карта-пример | example-question | desktop | ![факт](screenshots/lesson-example-recall--example-question--desktop--ru-RU.png) | ![план](../../../../design/screens/lesson-quiz/LessonQuiz.png) |
| `variation-lesson-example-recall` Урок: карта-пример | example-question | mobile | ![факт](screenshots/lesson-example-recall--example-question--mobile--ru-RU.png) | ![план](../../../../design/screens/lesson-quiz/LessonQuizMobile.png) |
| `variation-lesson-example-recall` Урок: карта-пример | example-answer | desktop | ![факт](screenshots/lesson-example-recall--example-answer--desktop--ru-RU.png) | ![план](../../../../design/screens/lesson-quiz/LessonQuiz.png) |
| `variation-lesson-example-recall` Урок: карта-пример | example-answer | mobile | ![факт](screenshots/lesson-example-recall--example-answer--mobile--ru-RU.png) | ![план](../../../../design/screens/lesson-quiz/LessonQuizMobile.png) |
| `variation-lesson-example-audio` Урок: пример с кнопкой озвучки | example-audio-question | desktop | ![факт](screenshots/lesson-example-audio--example-audio-question--desktop--ru-RU.png) | ![план](../../../../design/screens/lesson-card/LessonCard.png) |
| `variation-lesson-example-audio` Урок: пример с кнопкой озвучки | example-audio-question | mobile | ![факт](screenshots/lesson-example-audio--example-audio-question--mobile--ru-RU.png) | ![план](../../../../design/screens/lesson-card/LessonCardMobile.png) |
| `variation-lesson-phrase-listen` Урок: фраза на слух | phrase-listen-question | desktop | ![факт](screenshots/lesson-phrase-listen--phrase-listen-question--desktop--ru-RU.png) | ![план](../../../../design/screens/lesson-quiz/LessonQuiz.png) |
| `variation-lesson-phrase-listen` Урок: фраза на слух | phrase-listen-question | mobile | ![факт](screenshots/lesson-phrase-listen--phrase-listen-question--mobile--ru-RU.png) | ![план](../../../../design/screens/lesson-quiz/LessonQuizMobile.png) |
| `variation-lesson-phrase-listen` Урок: фраза на слух | phrase-listen-answer | desktop | ![факт](screenshots/lesson-phrase-listen--phrase-listen-answer--desktop--ru-RU.png) | ![план](../../../../design/screens/lesson-quiz/LessonQuiz.png) |
| `variation-lesson-phrase-listen` Урок: фраза на слух | phrase-listen-answer | mobile | ![факт](screenshots/lesson-phrase-listen--phrase-listen-answer--mobile--ru-RU.png) | ![план](../../../../design/screens/lesson-quiz/LessonQuizMobile.png) |
| `variation-lesson-audio-recall` Урок: аудио-вспоминание | audio-recall-question | desktop | ![факт](screenshots/lesson-audio-recall--audio-recall-question--desktop--ru-RU.png) | ![план](../../../../design/screens/lesson-quiz/LessonQuiz.png) |
| `variation-lesson-audio-recall` Урок: аудио-вспоминание | audio-recall-question | mobile | ![факт](screenshots/lesson-audio-recall--audio-recall-question--mobile--ru-RU.png) | ![план](../../../../design/screens/lesson-quiz/LessonQuizMobile.png) |
| `variation-lesson-audio-recall` Урок: аудио-вспоминание | audio-recall-answer | desktop | ![факт](screenshots/lesson-audio-recall--audio-recall-answer--desktop--ru-RU.png) | ![план](../../../../design/screens/lesson-quiz/LessonQuiz.png) |
| `variation-lesson-audio-recall` Урок: аудио-вспоминание | audio-recall-answer | mobile | ![факт](screenshots/lesson-audio-recall--audio-recall-answer--mobile--ru-RU.png) | ![план](../../../../design/screens/lesson-quiz/LessonQuizMobile.png) |
| `variation-lesson-quiz-single` Урок: квиз чтений кандзи | quiz-question | desktop | ![факт](screenshots/lesson-reading-quiz--quiz-question--desktop--ru-RU.png) | ![план](../../../../design/screens/lesson-quiz/LessonQuiz.png) |
| `variation-lesson-quiz-single` Урок: квиз чтений кандзи | quiz-question | mobile | ![факт](screenshots/lesson-reading-quiz--quiz-question--mobile--ru-RU.png) | ![план](../../../../design/screens/lesson-quiz/LessonQuizMobile.png) |
| `variation-lesson-quiz-single` Урок: квиз чтений кандзи | quiz-answer | desktop | ![факт](screenshots/lesson-reading-quiz--quiz-answer--desktop--ru-RU.png) | ![план](../../../../design/screens/lesson-quiz/LessonQuiz.png) |
| `variation-lesson-quiz-single` Урок: квиз чтений кандзи | quiz-answer | mobile | ![факт](screenshots/lesson-reading-quiz--quiz-answer--mobile--ru-RU.png) | ![план](../../../../design/screens/lesson-quiz/LessonQuizMobile.png) |
| `variation-lesson-quiz-multi` Урок: квиз с несколькими ответами | multi-quiz-question | desktop | ![факт](screenshots/lesson-quiz-multi--multi-quiz-question--desktop--ru-RU.png) | ![план](../../../../design/screens/lesson-quiz/LessonQuiz.png) |
| `variation-lesson-quiz-multi` Урок: квиз с несколькими ответами | multi-quiz-question | mobile | ![факт](screenshots/lesson-quiz-multi--multi-quiz-question--mobile--ru-RU.png) | ![план](../../../../design/screens/lesson-quiz/LessonQuizMobile.png) |
| `variation-lesson-quiz-multi` Урок: квиз с несколькими ответами | multi-quiz-result | desktop | ![факт](screenshots/lesson-quiz-multi--multi-quiz-result--desktop--ru-RU.png) | ![план](../../../../design/screens/lesson-quiz/LessonQuiz.png) |
| `variation-lesson-quiz-multi` Урок: квиз с несколькими ответами | multi-quiz-result | mobile | ![факт](screenshots/lesson-quiz-multi--multi-quiz-result--mobile--ru-RU.png) | ![план](../../../../design/screens/lesson-quiz/LessonQuizMobile.png) |
| `variation-lesson-writing-card` Урок: квиз чтений кандзи | writing-card | desktop | ![факт](screenshots/lesson-reading-quiz--writing-card--desktop--ru-RU.png) | ![план](../../../../design/screens/lesson-card/LessonCard.png) |
| `variation-lesson-writing-card` Урок: квиз чтений кандзи | writing-card | mobile | ![факт](screenshots/lesson-reading-quiz--writing-card--mobile--ru-RU.png) | ![план](../../../../design/screens/lesson-card/LessonCardMobile.png) |
| `variation-lesson-yesno-result` Урок: результат да/нет-квиза и разворот карточки | yesno-result | desktop | ![факт](screenshots/lesson-yesno-result--yesno-result--desktop--ru-RU.png) | ![план](../../../../design/screens/lesson-quiz/LessonQuiz.png) |
| `variation-lesson-yesno-result` Урок: результат да/нет-квиза и разворот карточки | yesno-result | mobile | ![факт](screenshots/lesson-yesno-result--yesno-result--mobile--ru-RU.png) | ![план](../../../../design/screens/lesson-quiz/LessonQuizMobile.png) |
| `variation-lesson-yesno-result` Урок: результат да/нет-квиза и разворот карточки | yesno-result-expanded | desktop | ![факт](screenshots/lesson-yesno-result--yesno-result-expanded--desktop--ru-RU.png) | ![план](../../../../design/screens/lesson-quiz/LessonQuiz.png) |
| `variation-lesson-yesno-result` Урок: результат да/нет-квиза и разворот карточки | yesno-result-expanded | mobile | ![факт](screenshots/lesson-yesno-result--yesno-result-expanded--mobile--ru-RU.png) | ![план](../../../../design/screens/lesson-quiz/LessonQuizMobile.png) |
| `variation-lesson-yesno-result` Урок: результат да/нет-квиза и разворот карточки | quiz-result | desktop | ![факт](screenshots/lesson-yesno-result--quiz-result--desktop--ru-RU.png) | ![план](../../../../design/screens/lesson-quiz/LessonQuiz.png) |
| `variation-lesson-yesno-result` Урок: результат да/нет-квиза и разворот карточки | quiz-result | mobile | ![факт](screenshots/lesson-yesno-result--quiz-result--mobile--ru-RU.png) | ![план](../../../../design/screens/lesson-quiz/LessonQuizMobile.png) |
| `variation-lesson-yesno-result` Урок: результат да/нет-квиза и разворот карточки | quiz-result-expanded | desktop | ![факт](screenshots/lesson-yesno-result--quiz-result-expanded--desktop--ru-RU.png) | ![план](../../../../design/screens/lesson-quiz/LessonQuiz.png) |
| `variation-lesson-yesno-result` Урок: результат да/нет-квиза и разворот карточки | quiz-result-expanded | mobile | ![факт](screenshots/lesson-yesno-result--quiz-result-expanded--mobile--ru-RU.png) | ![план](../../../../design/screens/lesson-quiz/LessonQuizMobile.png) |
| `variation-counters-lesson` Четыре счётчика одного урока: долг, бар, итог, «сегодня» | home-before | desktop | ![факт](screenshots/counters-lesson--home-before--desktop--ru-RU.png) | ![план](../../../../design/screens/home/Home.png) |
| `variation-counters-lesson` Четыре счётчика одного урока: долг, бар, итог, «сегодня» | home-before | mobile | ![факт](screenshots/counters-lesson--home-before--mobile--ru-RU.png) | ![план](../../../../design/screens/home/HomeMobile.png) |
| `variation-counters-lesson` Четыре счётчика одного урока: долг, бар, итог, «сегодня» | lesson-complete | desktop | ![факт](screenshots/counters-lesson--lesson-complete--desktop--ru-RU.png) | ![план](../../../../design/screens/lesson-complete/LessonComplete.png) |
| `variation-counters-lesson` Четыре счётчика одного урока: долг, бар, итог, «сегодня» | lesson-complete | mobile | ![факт](screenshots/counters-lesson--lesson-complete--mobile--ru-RU.png) | ![план](../../../../design/screens/lesson-complete/LessonCompleteMobile.png) |
| `variation-counters-lesson` Четыре счётчика одного урока: долг, бар, итог, «сегодня» | home-after | desktop | ![факт](screenshots/counters-lesson--home-after--desktop--ru-RU.png) | ![план](../../../../design/screens/home/Home.png) |
| `variation-counters-lesson` Четыре счётчика одного урока: долг, бар, итог, «сегодня» | home-after | mobile | ![факт](screenshots/counters-lesson--home-after--mobile--ru-RU.png) | ![план](../../../../design/screens/home/HomeMobile.png) |
| `variation-lesson-counter-pack` Пачка связок счётного суффикса в уроке | pack-front | desktop | ![факт](screenshots/lesson-counter-pack--pack-front--desktop--ru-RU.png) | ![план](../../../../design/screens/lesson-quiz/LessonQuiz.png) |
| `variation-lesson-counter-pack` Пачка связок счётного суффикса в уроке | pack-front | mobile | ![факт](screenshots/lesson-counter-pack--pack-front--mobile--ru-RU.png) | ![план](../../../../design/screens/lesson-quiz/LessonQuizMobile.png) |
| `variation-lesson-counter-pack` Пачка связок счётного суффикса в уроке | pack-answer | desktop | ![факт](screenshots/lesson-counter-pack--pack-answer--desktop--ru-RU.png) | ![план](../../../../design/screens/lesson-quiz/LessonQuiz.png) |
| `variation-lesson-counter-pack` Пачка связок счётного суффикса в уроке | pack-answer | mobile | ![факт](screenshots/lesson-counter-pack--pack-answer--mobile--ru-RU.png) | ![план](../../../../design/screens/lesson-quiz/LessonQuizMobile.png) |
| `variation-lesson-counter-pack` Пачка связок счётного суффикса в уроке | pack-answer-table | desktop | ![факт](screenshots/lesson-counter-pack--pack-answer-table--desktop--ru-RU.png) | ![план](../../../../design/screens/lesson-quiz/LessonQuiz.png) |
| `variation-lesson-counter-pack` Пачка связок счётного суффикса в уроке | pack-answer-table | mobile | ![факт](screenshots/lesson-counter-pack--pack-answer-table--mobile--ru-RU.png) | ![план](../../../../design/screens/lesson-quiz/LessonQuizMobile.png) |
| `variation-lesson-complete` Единый урок: знакомство, тренировка, тело | lesson-complete | desktop | ![факт](screenshots/lesson-unification--lesson-complete--desktop--ru-RU.png) | ![план](../../../../design/screens/lesson-complete/LessonComplete.png) |
| `variation-lesson-complete` Единый урок: знакомство, тренировка, тело | lesson-complete | mobile | ![факт](screenshots/lesson-unification--lesson-complete--mobile--ru-RU.png) | ![план](../../../../design/screens/lesson-complete/LessonCompleteMobile.png) |
| `variation-lesson-review-body-example` Тело повторения урока (due-профиль) | review-body-example-* | desktop | ![факт](screenshots/lesson-review-body--review-body-example-3--desktop--ru-RU.png) | ![план](../../../../design/screens/lesson-quiz/LessonQuiz.png) |
| `variation-lesson-review-body-example` Тело повторения урока (due-профиль) | review-body-example-* | mobile | ![факт](screenshots/lesson-review-body--review-body-example-3--mobile--ru-RU.png) | ![план](../../../../design/screens/lesson-quiz/LessonQuizMobile.png) |
| `variation-lesson-review-body-quiz` Тело повторения урока (due-профиль) | review-body-quiz-* | desktop | ![факт](screenshots/lesson-review-body--review-body-quiz-1--desktop--ru-RU.png) | ![план](../../../../design/screens/lesson-quiz/LessonQuiz.png) |
| `variation-lesson-review-body-quiz` Тело повторения урока (due-профиль) | review-body-quiz-* | mobile | ![факт](screenshots/lesson-review-body--review-body-quiz-13--mobile--ru-RU.png) | ![план](../../../../design/screens/lesson-quiz/LessonQuizMobile.png) |
| `variation-lesson-review-body-normal` Тело повторения урока (due-профиль) | review-body-normal-* | desktop | ![факт](screenshots/lesson-review-body--review-body-normal-2--desktop--ru-RU.png) | ![план](../../../../design/screens/lesson-quiz/LessonQuiz.png) |
| `variation-lesson-review-body-normal` Тело повторения урока (due-профиль) | review-body-normal-* | mobile | ![факт](screenshots/lesson-review-body--review-body-normal-1--mobile--ru-RU.png) | ![план](../../../../design/screens/lesson-quiz/LessonQuizMobile.png) |
| `variation-lesson-review-body-yesno` Тело повторения урока (due-профиль) | review-body-yesno-* | desktop | ![факт](screenshots/lesson-review-body--review-body-yesno-1--desktop--ru-RU.png) | ![план](../../../../design/screens/lesson-quiz/LessonQuiz.png) |
| `variation-lesson-review-body-yesno` Тело повторения урока (due-профиль) | review-body-yesno-* | mobile | ![факт](screenshots/lesson-review-body--review-body-yesno-1--mobile--ru-RU.png) | ![план](../../../../design/screens/lesson-quiz/LessonQuizMobile.png) |
| `variation-lesson-review-body-audio-recall` Урок: аудио-вспоминание | audio-recall-question | desktop | ![факт](screenshots/lesson-audio-recall--audio-recall-question--desktop--ru-RU.png) | ![план](../../../../design/screens/lesson-quiz/LessonQuiz.png) |
| `variation-lesson-review-body-audio-recall` Урок: аудио-вспоминание | audio-recall-question | mobile | ![факт](screenshots/lesson-audio-recall--audio-recall-question--mobile--ru-RU.png) | ![план](../../../../design/screens/lesson-quiz/LessonQuizMobile.png) |
| `variation-lesson-review-body-audio-recall` Урок: аудио-вспоминание | audio-recall-answer | desktop | ![факт](screenshots/lesson-audio-recall--audio-recall-answer--desktop--ru-RU.png) | ![план](../../../../design/screens/lesson-quiz/LessonQuiz.png) |
| `variation-lesson-review-body-audio-recall` Урок: аудио-вспоминание | audio-recall-answer | mobile | ![факт](screenshots/lesson-audio-recall--audio-recall-answer--mobile--ru-RU.png) | ![план](../../../../design/screens/lesson-quiz/LessonQuizMobile.png) |
| `variation-lesson-review-body-counter-bindings` Пачка связок счётного суффикса в уроке | pack-front | desktop | ![факт](screenshots/lesson-counter-pack--pack-front--desktop--ru-RU.png) | ![план](../../../../design/screens/lesson-quiz/LessonQuiz.png) |
| `variation-lesson-review-body-counter-bindings` Пачка связок счётного суффикса в уроке | pack-front | mobile | ![факт](screenshots/lesson-counter-pack--pack-front--mobile--ru-RU.png) | ![план](../../../../design/screens/lesson-quiz/LessonQuizMobile.png) |
| `variation-lesson-review-body-writing` Урок: квиз чтений кандзи | writing-card | desktop | ![факт](screenshots/lesson-reading-quiz--writing-card--desktop--ru-RU.png) | ![план](../../../../design/screens/lesson-card/LessonCard.png) |
| `variation-lesson-review-body-writing` Урок: квиз чтений кандзи | writing-card | mobile | ![факт](screenshots/lesson-reading-quiz--writing-card--mobile--ru-RU.png) | ![план](../../../../design/screens/lesson-card/LessonCardMobile.png) |
| `variation-lesson-card-reversed` Урок: обратная сторона карточки (Reversed) | card-reversed-front | desktop | ![факт](screenshots/lesson-card-reversed--card-reversed-front--desktop--ru-RU.png) | ![план](../../../../design/screens/lesson-card/LessonCard.png) |
| `variation-lesson-card-reversed` Урок: обратная сторона карточки (Reversed) | card-reversed-front | mobile | ![факт](screenshots/lesson-card-reversed--card-reversed-front--mobile--ru-RU.png) | ![план](../../../../design/screens/lesson-card/LessonCardMobile.png) |
| `variation-lesson-card-reversed` Урок: обратная сторона карточки (Reversed) | card-reversed-answer | desktop | ![факт](screenshots/lesson-card-reversed--card-reversed-answer--desktop--ru-RU.png) | ![план](../../../../design/screens/lesson-card/LessonCard.png) |
| `variation-lesson-card-reversed` Урок: обратная сторона карточки (Reversed) | card-reversed-answer | mobile | ![факт](screenshots/lesson-card-reversed--card-reversed-answer--mobile--ru-RU.png) | ![план](../../../../design/screens/lesson-card/LessonCardMobile.png) |
| `variation-lesson-card-grammar-mutated` Урок: мутированное слово по правилу (GrammarMutated) | grammar-mutated-front | desktop | ![факт](screenshots/lesson-grammar-mutated--grammar-mutated-front--desktop--ru-RU.png) | ![план](../../../../design/screens/lesson-card/LessonCard.png) |
| `variation-lesson-card-grammar-mutated` Урок: мутированное слово по правилу (GrammarMutated) | grammar-mutated-front | mobile | ![факт](screenshots/lesson-grammar-mutated--grammar-mutated-front--mobile--ru-RU.png) | ![план](../../../../design/screens/lesson-card/LessonCardMobile.png) |
| `variation-lesson-card-grammar-mutated` Урок: мутированное слово по правилу (GrammarMutated) | grammar-mutated-answer | desktop | ![факт](screenshots/lesson-grammar-mutated--grammar-mutated-answer--desktop--ru-RU.png) | ![план](../../../../design/screens/lesson-card/LessonCard.png) |
| `variation-lesson-card-grammar-mutated` Урок: мутированное слово по правилу (GrammarMutated) | grammar-mutated-answer | mobile | ![факт](screenshots/lesson-grammar-mutated--grammar-mutated-answer--mobile--ru-RU.png) | ![план](../../../../design/screens/lesson-card/LessonCardMobile.png) |
| `variation-lesson-grammar-quiz` Урок: квиз по грамматике (GrammarQuiz) | grammar-quiz-question | desktop | ![факт](screenshots/lesson-grammar-quiz--grammar-quiz-question--desktop--ru-RU.png) | ![план](../../../../design/screens/lesson-quiz/LessonQuiz.png) |
| `variation-lesson-grammar-quiz` Урок: квиз по грамматике (GrammarQuiz) | grammar-quiz-question | mobile | ![факт](screenshots/lesson-grammar-quiz--grammar-quiz-question--mobile--ru-RU.png) | ![план](../../../../design/screens/lesson-quiz/LessonQuizMobile.png) |
| `variation-lesson-grammar-quiz` Урок: квиз по грамматике (GrammarQuiz) | grammar-quiz-answer | desktop | ![факт](screenshots/lesson-grammar-quiz--grammar-quiz-answer--desktop--ru-RU.png) | ![план](../../../../design/screens/lesson-quiz/LessonQuiz.png) |
| `variation-lesson-grammar-quiz` Урок: квиз по грамматике (GrammarQuiz) | grammar-quiz-answer | mobile | ![факт](screenshots/lesson-grammar-quiz--grammar-quiz-answer--mobile--ru-RU.png) | ![план](../../../../design/screens/lesson-quiz/LessonQuizMobile.png) |
| `surface-lesson-empty` Пустое состояние урока | lesson-empty | desktop | ![факт](screenshots/lesson-empty--lesson-empty--desktop--ru-RU.png) | ![план](../../../../design/screens/lesson-empty/LessonEmpty.png) |
| `surface-lesson-empty` Пустое состояние урока | lesson-empty | mobile | ![факт](screenshots/lesson-empty--lesson-empty--mobile--ru-RU.png) | ![план](../../../../design/screens/lesson-empty/LessonEmptyMobile.png) |

<!-- /references:generated -->

## Что может сделать пользователь

- Рука знакомства: слайд счётного суффикса и ответ — открыть экран /lesson.
- Урок: ответ знакомства (грамматика) — зайти в раздел /lesson.
- Урок: слайд знакомства (кандзи) — перейти к экрану /lesson.
- Урок: знакомство — длинный список переводов потоком — открыть экран /lesson.
- Урок: слово знакомства — кнопка озвучки в карточке — зайти в раздел /lesson.
- Урок: чтение слова знакомства — вопросная сторона и пример совпадают (敵) — перейти к экрану /lesson.
- Урок: аудио-вспоминание — открыть экран /lesson.
- Урок: обратная сторона карточки (Reversed) — зайти в раздел /lesson.
- Пачка связок счётного суффикса в уроке — перейти к экрану /lesson.
- Пустое состояние урока — открыть экран /lesson.
- Урок: знакомство и ответ — зайти в раздел /lesson.
- Урок: пример с кнопкой озвучки — перейти к экрану /lesson.
- Урок: карта-пример — открыть экран /lesson.
- Урок: мутированное слово по правилу (GrammarMutated) — зайти в раздел /lesson.
- Урок: квиз по грамматике (GrammarQuiz) — перейти к экрану /lesson.
- Урок: результат квиза по слову — открыть экран /lesson.
- Урок: фраза на слух — открыть экран /lesson.
- Урок: квиз с несколькими ответами — зайти в раздел /lesson.
- Урок: квиз чтений кандзи — перейти к экрану /lesson.
- Тело повторения урока (due-профиль) — открыть экран /lesson.
- Единый урок: знакомство, тренировка, тело — зайти в раздел /lesson.
- Урок: результат да/нет-квиза и разворот карточки — перейти к экрану /lesson.

## Индекс состояний

| Состояние | Маршрут | Статус |
| --- | --- | --- |
| page-lesson | /lesson | covered |
| variation-feedback-form | /lesson | covered |
| variation-acquaintance-word-presentation | /lesson | covered |
| variation-acquaintance-word-reading-agreement | /lesson | covered |
| variation-acquaintance-word-audio-front | /lesson | covered |
| variation-acquaintance-word-fronts | /lesson | covered |
| variation-acquaintance-long-translations | /lesson | covered |
| variation-acquaintance-kanji-presentation | /lesson | covered |
| variation-acquaintance-grammar-answer | /lesson | covered |
| variation-acquaintance-grammar-presentation | /lesson | covered |
| variation-acquaintance-counter-slide | /lesson | covered |
| variation-lesson-example | /lesson | covered |
| variation-lesson-example-recall | /lesson | covered |
| variation-lesson-example-audio | /lesson | covered |
| variation-lesson-phrase-listen | /lesson | covered |
| variation-lesson-audio-recall | /lesson | covered |
| variation-lesson-quiz-single | /lesson | covered |
| variation-lesson-quiz-multi | /lesson | covered |
| variation-lesson-writing-card | /lesson | covered |
| variation-lesson-yesno-result | /lesson | covered |
| variation-lesson-counter-pack | /lesson | covered |
| variation-counters-lesson | /lesson | covered |
| variation-lesson-complete | /lesson | covered |
| variation-lesson-review-body-example | /lesson | covered |
| variation-lesson-review-body-quiz | /lesson | covered |
| variation-lesson-review-body-normal | /lesson | covered |
| variation-lesson-review-body-yesno | /lesson | covered |
| variation-lesson-review-body-audio-recall | /lesson | covered |
| variation-lesson-review-body-counter-bindings | /lesson | covered |
| variation-lesson-review-body-writing | /lesson | covered |
| variation-lesson-card-reversed | /lesson | covered |
| variation-lesson-card-grammar-mutated | /lesson | covered |
| variation-lesson-grammar-quiz | /lesson | covered |
| variation-lesson-word-quiz | /lesson | covered |
| surface-lesson-empty | /lesson | covered |

Кадры лежат в папке `screenshots/` рядом с этим файлом; полный список состояний и сценариев — в `end2end/documentation/inventory.toml`.
