# Глоссарий доменной модели Origa

Канонический словарь терминов предметной области. Кодовые имена (в квадратных скобках) — единственно допустимые идентификаторы в коде, тестах и документации. При появлении нового доменного понятия — добавьте запись сюда ДО написания кода.

---

## SRS — Интервальное повторение

Оценка [Rating] — ответ пользователя при повторении карточки. Четыре значения:

- Again [Rating::Again] — не вспомнил, сброс интервала.
- Hard [Rating::Hard] — вспомнил с трудом, интервал уменьшается.
- Good [Rating::Good] — нормальное вспоминание, интервал растёт штатно.
- Easy [Rating::Easy] — легко, интервал растёт ускоренно.

НЕ называть «grade», «score», «answer» — только `Rating`.

Стабильность [Stability] — прочность удержания карточки в памяти. Измеряется в днях: чем выше, тем длиннее интервал до следующего повторения. Value object: `Stability::new(f64)`, не может быть отрицательной. В коде: `domain::memory::Stability`.

Сложность [Difficulty] — насколько тяжело карточка даётся пользователю. Чем выше, тем короче интервал при той же оценке. Value object: `Difficulty::new(f64)`, отклоняет только отрицательные значения. FSRS-алгоритм внутри клемпит в [1.0, 10.0], но value-object этого не делает. В коде: `domain::memory::Difficulty`.

Состояние памяти [MemoryState] — снимок SRS-параметров карточки на момент последнего повторения: stability, difficulty, next_review_date, card_state. В коде: `domain::memory::MemoryState`.

Состояние карточки [CardState] — этап жизненного цикла карточки в FSRS:

- New [CardState::New] — карточка ни разу не показывалась.
- Learning [CardState::Learning] — начальное заучивание, короткие интервалы.
- Review [CardState::Review] — карточка в регулярном повторении. Значение по умолчанию (`#[default]`).
- Relearning [CardState::Relearning] — забыта (Again на Review), вернулась в заучивание.

Статус карточки [CardStatus] — состояние карты для списков и счётчиков, одно значение на карту:

- Новая [CardStatus::New] — память карты новая.
- Трудная [CardStatus::Hard] — карта не новая, высокая сложность (`is_high_difficulty`).
- Изучена [CardStatus::Learned] — карта прошла порог известной (`is_known_card`).
- В процессе [CardStatus::InProgress] — оценённая карта без высокой сложности, ещё не известная.

Порядок проверки часть контракта. В коде: `StudyCard::status()`. Подпись и цвет тега выбирает UI.

История памяти [MemoryHistory] — последовательность всех повторений карточки: текущий MemoryState + список ReviewLog. Используется для merge между устройствами и расчёта SRS. В коде: `domain::memory::MemoryHistory`.

Лог повторения [ReviewLog] — запись одного повторения: rating + interval + timestamp + ULID. В коде: `domain::memory::ReviewLog`.

Режим оценки [RateMode] — контекст, в котором выставляется оценка. Определяет FSRS-параметры (retention, max_interval, enable_fuzz):

- StandardLesson [RateMode::StandardLesson] — обычный урок.
- ShortTerm [RateMode::ShortTerm] — краткосрочное заучивание (сериализуется как `"FixationLesson"` для backward-compat).
- PhraseReview [RateMode::PhraseReview] — повторение карточки-фразы.
- OnboardingScoring [RateMode::OnboardingScoring] — оценивание при онбординге.
- GrammarReview [RateMode::GrammarReview] — повторение грамматической карточки.
- KanjiReview [RateMode::KanjiReview] — повторение кандзи-карточки.

В коде: `domain::srs::RateMode`.

Следующее повторение [NextReview] — результат расчёта FSRS: интервал + новое MemoryState. Возвращается функцией `rate_memory(mode, rating, memory_history)`. В коде: `domain::srs::NextReview`.

Порог известности [KNOWN_CARD_STABILITY_THRESHOLD] — константа `21.0` (дней). Карточка считается изученной, если её stability выше этого порога. В коде: `domain::memory::KNOWN_CARD_STABILITY_THRESHOLD`.

Порог сложности [HIGH_DIFFICULTY_THRESHOLD] — константа `7.0`. Карточка считается сложной, если difficulty ≥ порога И stability < `HIGH_DIFFICULTY_STABILITY_CAP` (7.0).

Добивание [GhostState] — параллельная FSRS механика закрепления дважды подряд проваленной карточки (successive relearning): лестница распределённых показов до трёх успехов подряд. Value object рядом с `MemoryState`: `Active { rung, due_at, last_transition_at }` либо терминальный маркер `Resolved`/`Expired` (маркеры участвуют в LWW-мерже). FSRS-планировщик добиванием не модифицируется. В коде: `domain::memory::GhostState`.

Ступень [GhostRung] — шаг лестницы добивания: First (12ч) / Second (1д) / Third (3д). Позиция ступени кодирует накопленные успехи: First = 0, Second = 1, Third = 2; успех на Third — третий подряд — закрывает добивание. Отдельного поля «успехи» нет: ступень — единственный источник истины. В коде: `domain::memory::GhostRung`.

Окно [ghost window] — момент `due_at` текущей ступени: шаг добивания засчитывается только при явном показе после открытия окна (`due_at <= now`); показ вне окна двигает только FSRS. В коде: `GhostState::Active.due_at`.

Счётчик подряд-провалов [consecutive_again] — предспавновый счётчик подряд идущих `Again`-рейтингов карточки; два подряд (на не-новой карте) порождают добивание. Сбрасывается любым `Good|Easy`, спавном и входом в терминальное состояние. Мержится по `max()`. В коде: поле `MemoryHistory` `consecutive_again`.

Спавн [ghost spawn] — появление активного добивания: `consecutive_again >= 2 && карта не новая && ghost != Active`. Терминальные состояния замещаются: новая серия провалов легитимно начинает новый цикл.

Списание [GhostState::Expired] — терминальное состояние добивания после 30 дней без единого шага (TTL от `last_transition_at`, ленивая проверка при отборе и рейтинге). Проходит без последствий для FSRS-состояния карточки. В коде: вариант `GhostState::Expired`.

Рука добиваний [GhostHand] — высший приоритет ядра урока после избранного: карты с активным добиванием и открытым окном, наиболее просроченные первыми, без отдельного дневного лимита (общий бюджет `MAX_LESSON_SIZE`). Единственный канал показа карты с активным добиванием (core-отбор и padding её исключают; избранное — исключение-дедуп). В UI невидима. В коде: `lesson_builder::selection::collect_ghost_hand`.

Контекст рейтинга [RatingContext] — происхождение рейтинга: `Explicit` (явный показ карточки пользователю — двигает добивание) либо `Implicit` (неявный: двойной рейтинг грамматики, «уже знаю», сидирование знакомства — добивания не трогает). В коде: `domain::srs::RatingContext`.

Отметка «знаю» [marked_known_at] — таймстемп последнего нажатия «Знаю» на карточке (`MarkCardAsKnownUseCase`). Не путать с «уже знаю» (контекст рейтинга `RatingContext::Implicit`): то — происхождение рейтинга, это — событие явного действия пользователя. Карта с отметкой текущих локальных суток (как дневные лимиты) молчит в канале компаньонов до конца дня; назавтра канал снова открыт. На известной карте повторное «Знаю» обновляет только отметку (память нетронута). В коде: `MemoryHistory::marked_known_at`, предикат `marked_known_today`.

---

## Карточки

### Счётный суффикс (counter)

Тип карточки: один счётный суффикс (本) со всеми его связками — одна карта
(issue #415). Семантика («что считают») — память самой карты в
`StandardLesson`; связки — свои `MemoryHistory` в `CounterReview`.
В прогрессе JLPT суффикс считается изученным, только когда все его связки
прошли порог известности, независимо от памяти семантики карты (uwuwu#2128).

### Связка (binding)

Ячейка «число × чтение» счётного суффикса (3×本 → さんぼん): собственная
FSRS-память, рейтинг мимо `rate_card`. Числа 1–10, 0 = вопросительное 何;
лексикализованные исключения >10 (日 14/20/24, 歳 20).

### Композитный слот (counter bindings session)

Один слот урока: пачка мини-вопросов связок подряд; завершение —
агрегатный рейтинг семантике (Good / любая ошибка → Again) штатным
рейтинговым путём.


Карточка [Card] — единица изучения. Enum с четырьмя вариантами:

- Vocabulary [Card::Vocabulary] — слово.
- Kanji [Card::Kanji] — иероглиф.
- Grammar [Card::Grammar] — грамматическое правило.
- Phrase [Card::Phrase] — фраза.

В коде: `domain::knowledge::Card`.

Карточка изучения [StudyCard] — обёртка над Card, добавляющая SRS-контекст: ULID, MemoryHistory, is_favorite, favorite_easy_streak, favorite_changed_at. Это то, что хранится в KnowledgeSet и сериализуется на диск. В коде: `domain::knowledge::StudyCard`.

Слово-карточка [VocabularyCard] — карточка для изучения слова. Содержит Question (само слово). В коде: `domain::knowledge::VocabularyCard`.

Кандзи-карточка [KanjiCard] — карточка для изучения иероглифа. В коде: `domain::knowledge::KanjiCard`.

Карточка грамматики [GrammarRuleCard] — ссылка на грамматическое правило по rule_id (ULID). Само правило хранится в CDN grammar-JSON. В коде: `domain::knowledge::GrammarRuleCard`.

Фраза-карточка [PhraseCard] — ссылка на фразу по phrase_id (ULID). Сама фраза хранится в phrase index. В коде: `domain::knowledge::PhraseCard`.

Тип карточки [CardType] — классификация карточки для статистики и построения урока. Выводится из Card enum. В коде: `domain::knowledge::CardType`.

Вопрос [Question] — лицевая сторона карточки (текст, который видит пользователь). Value object: не может быть пустым после trim. В коде: `domain::value_objects::Question`.

Ответ [CardAnswer] — оборотная сторона карточки. Варианты: Text (простой текст), Vocabulary (список переводов + описание). В коде: `domain::value_objects::CardAnswer`.

Избранное [is_favorite] — флаг StudyCard. Карточка в избранном появляется в уроке чаще. Снимается автоматически после 5 оценок Easy подряд (`favorite_easy_streak`).

---

## Урок

Урок [LessonData] — набор карточек для одного занятия. Содержит: cards (Vec<(Ulid, LessonCard)>), core_count, daily_new_limit. Строится функцией `KnowledgeSet::cards_to_lesson()`. В коде: `domain::knowledge::LessonData`.

Карточка урока [LessonCard] — отображение Card в контексте урока: card_id, сам Card, quiz (опционально). В коде: `domain::knowledge::LessonCard`.

Представление карточки [LessonCardView] — view-слой для UI: Normal (простая карточка), YesNo (да/нет Quiz), Quiz (множественный выбор), Reversed (перевод→слово), AudioRecall (аудио-recall). Генерируется `LessonViewGenerator`. В коде: `domain::knowledge::LessonCardView`.

Аудио-recall [LessonCardView::AudioRecall] — strict-recall представление слова: текст вопроса отсутствует, юзер слышит слово (CDN pitch-аудио / TTS) и самооценивается «знаю/не знаю»; сторона ответа — слово + перевод. Доступен только review-словам; при поздней стадии (in_progress/known) входит в strict-recall микс, на стадии «сложное» — в равный микс пяти форматов. При недоступности аудио UI деградирует карточку до Normal. В коде: `domain::knowledge::LessonCardView::AudioRecall`.

Поздняя стадия [late stage] — review-карточка в статусе in_progress или known: recognition-форматы (Quiz, YesNo) для слов запрещены, микс состоит только из strict-recall форматов. В коде: `MemoryHistory::is_in_progress() || MemoryHistory::is_known_card()`.

Генератор представлений [LessonViewGenerator] — преобразует LessonCard в LessonCardView, добавляя quiz/distractors на основе словарей. В коде: `domain::knowledge::LessonViewGenerator`.

Викторина [QuizCard] — карточка с вопросом и вариантами ответа. В коде: `domain::knowledge::QuizCard`.

Да/Нет карточка [YesNoCard] — утверждение, на которое пользователь отвечает да/нет. Генерируется из Vocabulary карточек с использованием distractors. В коде: `domain::knowledge::YesNoCard`.

Триада кандзи [expand_kanji_triads, Rating::from_triad_outcomes] — группа из 1–3 подряд идущих слотов урока по одному знаку; понятие урока, а не японского языка и не свойство пользователя. Состав: значение (`LessonCardView::KanjiMeaning`) → чтение слова (`KanjiWordReading`) → конструктор (`KanjiWriting`); шаг, который нельзя сгенерировать (нет выровненного слова, нет записи структуры знака), просто отсутствует, и группа состоит из двух шагов или одного. Отдельного типа `KanjiTriad` в коде нет: слоты урока расширяются функцией `domain::knowledge::lesson_builder::triad::expand_kanji_triads`, шаги идут подряд в конце конвейера сборки урока. Рейтинг группа получает один раз — на последнем шаге, по совокупности исходов всех шагов; промежуточные шаги идут без рейтинга. Правило свёртки `Rating::from_triad_outcomes` (`domain::srs`): `Good` только при непустом списке полностью верных исходов; любая ошибка (включая «не знаю» на любом шаге) и пустой список дают `Again`. «Не знаю» на одиночной карточке вне триады — прямое `Rating::Again` (uwuwu#3102). В коде UI: `pages::lesson::lesson_state::TriadKind` (`Step`, `Last`, `Single`). Введена uwuwu#3447, свёртка вынесена в домен uwuwu#3501.

---

## Набор знаний

Набор знаний [KnowledgeSet] — коллекция всех карточек пользователя: study_cards (HashMap<Ulid, StudyCard>), deleted_cards (tombstones), deleted_companion_words (kept for sync), stats (StatsTracker). Сериализуется как часть User. В коде: `domain::knowledge::KnowledgeSet`.

Tombstone [deleted_cards] — множество ULID удалённых карточек. Используется при merge между устройствами: карточка, удалённая на одном устройстве, не восстанавливается с другого.

Blocklist companion-слов [deleted_companion_words] — множество слов (поверхностных форм), удалённых пользователем. Раньше запрещало автоматическое повторное создание companion-карточек для кандзи; с uwuwu#3447 companion-карточки не создаются вовсе, поле сохранено для синхронизации и word identity.

Карточки-компаньоны [companion vocab cards] — снятая фича (uwuwu#3447, ADR-002 superseded): раньше словарные карточки автоматически создавались для кандзи из его популярных слов. Фильтр removal-списка аудита словаря (`removed_popular_words`) остался и фильтрует примеры чтения.

---

## Статистика

История по дням [DailyHistoryItem] — снимок статистики за один день: lessons_completed, total/known/new/in_progress/high_difficulty words, positive/negative/total ratings, new/phrase cards studied, avg stability/difficulty. В коде: `domain::knowledge::DailyHistoryItem`.

Обновление статистики [DailyStatsUpdate] — входной параметр для методов `update()`/`update_stats()` класса DailyHistoryItem. Передаётся из StatsTracker при каждом изменении. В коде: `domain::knowledge::daily_history::DailyStatsUpdate` (standalone struct, не поле DailyHistoryItem).

Оценка даты завершения [estimate_completion_date] — функция, прогнозирующая дату изучения всех карточек на основе истории новых карточек за день. В коде: `domain::knowledge::estimate_completion_date`.

Сводка за сегодня [TodayOverview] — агрегированная статистика за текущий день для UI. В коде: `domain::stats::TodayOverview`.

Просроченная карта [due card] — карточка, у которой наступил срок повторения: не новая и `next_review_date <= now`. Статус карты (новая / изученная / в процессе / трудная) на это не влияет — помеченные «Уже знаю» тоже просрочены, если срок наступил. В коде: `domain::memory::MemoryHistory::is_due`.

Горизонт новых карт [NewCardsHorizon] — строка в шапке виджета «Сводка за сегодня»: когда пользователь снова получит новые карты. Три видимых состояния: в следующем уроке, примерно через N уроков, дневной лимит исчерпан; четвёртое (новых карт нет) не показывается — его закрывает подпись «Всё изучено». Считается тем же правилом долга ревью, что открывает руку знакомства (uwuwu#2995). В коде: `domain::knowledge::new_cards_horizon::new_cards_horizon`.

Карта урока [slot_card_count] — единица счётчика в шапке урока и цифры «Пройдено» на экране завершения: разные карты, получившие оценку в рамках урока. Пачка счётного суффикса — одна карта, премьера примера — ноль, карта руки знакомства входит. В коде: `origa_ui::pages::lesson::lesson_progress::slot_card_count`.

Отличать от двух других понятий того же поля времени: **долг ревью** (`is_due_debt` в `domain::knowledge::new_cards_horizon`) — величина, которой отбор руки знакомства решает, открывать ли руку, а горизонт новых карт — сколько уроков до неё; включает просроченные «известные» карты; исключает карты с активным добиванием и закрытым окном, фразы и счётные суффиксы; **цена просрочки** [OverdueInsight] — потеря точности из-за поздних ответов, а не количество карт.

Доля оценок [RatingRatio] — отношение положительных/отрицательных оценок. В коде: `domain::stats::RatingRatio`.

Трекер статистики [StatsTracker] — внутреннее поле KnowledgeSet, отвечающее за daily_history и счётчики new_cards_studied_today/phrase_cards_studied_today. В коде: `domain::knowledge::StatsTracker`.

---

## Инсайты

Журнал инсайтов [InsightsLog] — константные агрегаты точности ответов в KnowledgeSet: точность по шести 4-часовым окнам локальных суток и по четырём группам просрочки (вовремя / 1–3 д / 4–7 д / ≥8 д). Пишется при каждом ревью не-фразовой и не-примерной карты; размер фиксирован, не растёт со временем (урок ADR-034). Мержится поэлементным `max()` (принятая неточность при дивергенции устройств). В коде: `domain::knowledge::InsightsLog`.

Бакет часа [hour bucket] — индекс 4-часового окна локальных суток ревью: локальный час ÷ 4 (0 = 00:00–04:00 … 5 = 20:00–24:00). В коде: `InsightsLog::hour_bucket_of`.

Группа просрочки [delay bucket] — категория опоздания ревью относительно `next_review_date` на момент показа: вовремя (опоздание меньше суток) / 1–3 д / 4–7 д / ≥8 д. В коде: `InsightsLog::delay_bucket_of`.

Вердикт недели [WeekVerdict] — панель-инсайт: точность за 7 локальных дней (включая сегодня) против точности предыдущих 30 дней. Итог: Holding (неделя не хуже месяца) либо Dipping. В коде: `domain::insights::WeekVerdict`.

Темп [PaceInsight] — панель-инсайт: среднее число оценок за календарный день за 14 полных дней (без сегодняшнего) против предыдущих 14. В коде: `domain::insights::PaceInsight`.

Время суток [TimeOfDayInsight] — панель-инсайт: худшее по точности 4-часовое окно при достаточной выборке. В коде: `domain::insights::TimeOfDayInsight`.

Цена просрочки [OverdueInsight] — панель-инсайт: разница точности вовремя и с просрочкой в процентных пунктах. В коде: `domain::insights::OverdueInsight`.

Дорогие слова [HardestWordsInsight] — панель-инсайт: доля проблемных слов (два и более провалов [lapses] за жизнь среди изученных слов) и топ-3 самых провальных. В коде: `domain::insights::HardestWordsInsight`.

---

## Японский язык

Уровень JLPT [JapaneseLevel] — уровень экзамена JLPT: N5 (начальный) → N1 (продвинутый). Используется для приоритизации новых карточек в уроке. В коде: `domain::value_objects::JapaneseLevel`.

Родной язык [NativeLanguage] — язык интерфейса/переводов пользователя: English или Russian. Влияет на выбор переводов в карточках и фразах. В коде: `domain::value_objects::NativeLanguage`.

Фуригана [FuriganaSegment] — сегмент текста с аннотацией чтения (катакана над кандзи). В коде: `domain::furigana::FuriganaSegment`. Функции: `furiganize_text`, `furiganize_text_html`.

Часть речи [PartOfSpeech] — грамматическая классификация токена (существительное, глагол, и т.д.). Используется при токенизации и генерации quiz. В коде: `domain::tokenizer::PartOfSpeech`.

Токен [TokenInfo] — результат токенизации японского текста: поверхностная форма + часть речи + базовая форма. В коде: `domain::tokenizer::TokenInfo`.

Перевод токена [TokenTranslation] — перевод токена на родной язык пользователя. В коде: `domain::tokenizer::TokenTranslation`.

Словарные данные [DictionaryData] — предзагруженный lindera-словарь + rkyv-сериализованные переводы. Глобальный singleton, инициализируется через `init_dictionary` или `init_dictionary_from_rkyv`.

---

## Пользователь

Пользователь [User] — агрегат верхнего уровня: email + native_language + knowledge_set + (опционально) jlpt_progress. Сериализуется и хранится на сервере (TrailBase). В коде: `domain::user::User`.

Знание слова [WordKnowledge] — оценка пользователем своего знания конкретного слова при онбординге. В коде: `domain::user::WordKnowledge`.

Нагрузка [DailyLoad] — предпочтение пользователя по количеству новых карточек в день: Minimal (7) → Maximum (42). Значения кратны размеру руки знакомства (7): темп задаёт число полных рук в день, хвостовых «обрубков» лимита не бывает. В коде: `domain::value_objects::DailyLoad`.

Дневной бюджет [DailyBudget] — производные от Нагрузки лимиты одного урока: сколько новых карточек допускается в день (`new_cards_per_day`, кратно 7) и сколько новых якорных фраз допускается в один урок (`new_phrases_per_lesson` = 2 × new_cards_per_day). Остаток дневного лимита гейтит только открытие руки знакомства, не её размер. Бюджет фраз привязан к уроку, а не к суткам: каждый урок получает полный лимит. В коде: `domain::value_objects::DailyBudget`.

Рука [AcquaintanceHand] — партия новых карт (до 7), проводимая через показ и тренировку до критерия; атомарна и эфемерна (состояние не персистится). Всегда набирается полностью, пока в пуле есть карты. В коде: `domain::acquaintance::AcquaintanceHand`, `use_cases::SelectAcquaintanceHandUseCase`.

---

## JLPT

Контент JLPT [JlptContent] — слова, кандзи и грамматика, сгруппированные по уровням JLPT (N5–N1). Загружается из CDN. Используется для приоритизации карточек в уроке и прогресса. В коде: `domain::jlpt_content::JlptContent`.

Прогресс JLPT [JlptProgress] — сколько слов/кандзи/грамматики каждого уровня JLPT изучено пользователем. В коде: `domain::jlpt_progress::JlptProgress`.

---

## Известные наборы

Известный набор [WellKnownSet] — предсобранный набор слов/кандзи для учебника или медиа (Minna no Nihongo, Spy Family, и т.д.). Хранится в CDN. В коде: `domain::well_known_set::WellKnownSet`.

Метаданные набора [WellKnownSetMeta] — id, set_type, level, title (RU/EN), description, word_count. В коде: `domain::well_known_set::WellKnownSetMeta`.

Тип набора [SetType] — классификатор набора (MinnaNoNihongo, SpyFamily, Custom, ...). Type alias на `String`, не enum — значения не типизированы и открыты. В коде: `domain::well_known_set::SetType`.
