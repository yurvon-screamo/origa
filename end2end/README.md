# Origa E2E Tests

Playwright E2E для Origa: TypeScript + `@playwright/test` + `playwright-bdd`
(Gherkin на русском). **Все сценарии — в Gherkin** (`bdd/features/*.feature`);
нативные `.spec.ts` декомиссированы, техмеханизмы (route-гейты, аборты CDN)
живут в шагах и `helpers/`.

## Запуск

```bash
npm ci                # зависимости
npm test              # всё (pretest сам гоняет bddgen)
npm run test:headed   # видимый браузер
npm run test:ui       # Playwright UI mode
npm run test:debug    # debug mode
npm run bdd:gen       # регенерация .features-gen из .feature
npm run test:bdd      # bddgen + только BDD-проект
npm run typecheck     # tsc --noEmit (обязателен перед коммитом)
npm run report        # HTML-отчёт (0.0.0.0:9323)
npm run guard:matrix  # проверка CI-матрицы (см. ниже)
```

Playwright сам поднимает всю инфраструктуру — вручную ничего не нужно:

| Сервис        | Порт по умолчанию                  | Кто поднимает          | Конфиг                |
|---------------|------------------------------------|------------------------|-----------------------|
| TrailBase     | 4000 + слот (`E2E_TRAILBASE_PORT`) | `global-setup.ts`      | `trail run --dev`     |
| CDN (статика) | 8080 + слот (`E2E_CDN_PORT`)       | `playwright.config.ts` | `npx serve <корпус>` ($ORIGA_CDN_DIR or ~/origa-cdn)  |
| Приложение    | 1420 + слот (`E2E_APP_PORT`)       | `playwright.config.ts` | `trunk serve` / dist  |

Слот — хеш абсолютного пути чекаута (500 значений, шаг 3). Два ворктри
получают разные порты без ручного оверрайда. Повторный прогон в том же
чекауте получает те же порты. В CI остаются канонические 4000/8080/1420:
джобы вшивают эти адреса в бандл, раннеры изолированы.

Порты переопределяются переменными **оболочки** (не `.env` — порты
резолвятся при загрузке конфига, до dotenv-бутстрапа; единственный
источник — `shots/config.ts`): `E2E_TRAILBASE_PORT`, `E2E_CDN_PORT`,
`E2E_APP_PORT`, бюджет старта app-сервера — `E2E_APP_SERVER_TIMEOUT` (мс).
Занятый порт — громкая ошибка до старта серверов. Playwright не
переиспользует чужой слушатель. Отставшего TrailBase global-setup
останавливает только по pid-файлу своего чекаута; чужой инстанс живёт
даже при коллизии слотов.

Каталог корпуса для **раздачи контента** резолвится в `shots/config.ts`
(зеркало `origa/src/corpus.rs`): `ORIGA_CDN_CACHE_DIR` → `ORIGA_CDN_DIR`
→ дефолт `~/origa-cdn` — машинное состояние вне репозитория, одно на все
чекауты (seed-рецепт — root AGENTS.md, «Local corpus»). Когда
корпуса нет нигде, CDN-сервер не стартует вовсе — контент приложение
берёт с прод-CDN. Стартовый таймаут app-сервера учитывает холодный
wasm-билд (дефолт час, `E2E_APP_SERVER_TIMEOUT` переопределяет).
Реестр шрифтов билда (`origa_ui/build.rs`) читает канонный корпус
напрямую (`cdn_dir`: `ORIGA_CDN_DIR` → `~/origa-cdn`, **без**
`ORIGA_CDN_CACHE_DIR` — тот рулит только раздачей), и preflight
проверяет ровно этот резолв (`shots/probe.ts`) — зелёный preflight при
расхождении двух переменных невозможен; отдельный симлинк не нужен.

`.env` (обязателен; шаблон — `.env.example`):

```
ORIGA_ADMIN_EMAIL=admin@localhost
ORIGA_ADMIN_PASSWORD=secret
```

Это весь `.env`-контракт: адреса сервисов харнес строит сам из портов,
а compile-time `TRAILBASE_URL` / `ORIGA_CDN_BASE_URL` бандлу подставляет
webServer — строка `TRAILBASE_URL` в `.env` ничего не читает. Ручные
seed/patch-скрипты (`scripts/*.mjs`) — исключение: они берут
`TRAILBASE_URL` (сначала оболочка, фоллбэк — собственный парсинг
`../.env`), чтобы говорить с запущенным инстансом.

Локально прогон идёт против dev-сборки (`trunk serve`). Сценарий
`failure_paths` («Недоступный CDN…») осмыслен только против release-сборки
(словари в dev бандлятся локально) — запускай его с `CI=true npx playwright
test --project=bdd`, чтобы webServer отдал `origa_ui/dist`, как в CI.

### Umami-аналитика (ADR-054)

Dev-сборка (`trunk serve`) включает трекер Umami по умолчанию, а его
`data-domains` пропускает `localhost` (так работает desktop-прод на Linux).
Локальные e2e-прогоны шлют настоящие pageviews в прод-аналитику — запускай их
с мьютом:

```bash
UMAMI_DISABLED=1 npx playwright test
```

(webServer наследует окружение процесса.) Guard-сценарий «Трекер аналитики
Umami отключён в CI-сборке» вне CI пропускается: он проверяет именно CI-дист,
скомпилированный с `UMAMI_DISABLED=1` (см. `helpers/analytics.ts`); при
запуске с `CI=true` без мьюта он упадёт намеренно.

Исключение — сценарий «Шаги онбординга доставляются в Umami как события»
(ишью #774, файл `telemetry.feature`): ему нужен реальный трекер, поэтому
он запускается БЕЗ мьюта. В CI его исполняет отдельный контур
(`e2e-build-analytics` собирает dist с включённой аналитикой, запиненной
на dev-сайт; лег матрицы `onboarding-telemetry` подмешивает этот dist
поверх общего muted и JSON-ассёртом требует `passed` при `skipped=0`, так
что probe-skip на mute-сборке в CI краснеет, а не проходит молча). Локально
сценарий сам перезапускает страницу под перехватом биконов (фикстура
уводит свежего пользователя на онбординг до первого шага, и первый
`intro_start` иначе уходит до установки перехватчика). На mute-сборке
он скипается probe-ом с внятной диагностикой, а не падает:

```bash
npx playwright test --project=bdd --grep "Шаги онбординга доставляются"
```

### Замер шторма precache (uwuwu#3486)

`scripts/measure-precache-storm.ts` — диагностика руками, не тест: чистый профиль, вход, урок из 5 карточек; считает запросы SVG и opus к CDN, пик параллельности, время до первой карточки и до первого звука, протокол CDN. Стек поднимается руками (TrailBase-фикстура, `npx serve ../origa_ui/dist -s -p 1420`, dist собран против нужного CDN). Переменные окружения и режим повтора описаны в шапке скрипта.

```bash
npx tsx scripts/measure-precache-storm.ts --label after
```

## Структура

```text
end2end/
├── bdd/features/        # .feature (русский Gherkin) — источник сценариев
├── bdd/steps/           # определения шагов (реюзают Page Objects)
├── bdd/fixtures.ts      # testUser/page-фикстуры + обменники шагов
├── pages/               # Page Objects (селекторы только по data-testid)
├── helpers/             # auth, lesson, navigation, cleanup, paths, http
├── fixtures/            # admin-токены, test data (sample.apkg, .wav)
├── scripts/             # check-ci-matrix.mjs — guard CI-матрицы
├── config.ts            # читает .env
├── global-setup.ts      # запуск TrailBase, admin-пароль, клинап сирот
└── global-teardown.ts   # остановка TrailBase
```

## CI-матрица и guard

CI гоняет BDD пятью группами (`ci.yml`, job `e2e`), каждая — по якорному
паттерну имени сгенерированного спек-файла (`features/<name>.feature.spec.js`
в полном титуле теста). Инвариант «каждый сценарий бегает ровно один раз»
проверяет `scripts/check-ci-matrix.mjs` (CI-джоба `e2e-matrix-guard`,
локально — `npm run guard:matrix`). Добавил `.feature` — добавь фичу в
паттерн группы, иначе guard уронит сборку.

Гарантии guard: отсутствие мёртвых/продублированных по грепу сценариев.
Семантические дубли внутри группы — зона ревью.

## Пользователи

| Пользователь | Email | Пароль | Назначение |
|---|---|---|---|
| Admin | `admin@localhost` | `secret` | API-операции, управление юзерами |
| Ручной | `uwuwu@uwuwu.net` | `uwuwu` | ручной UI-тестинг (создан заранее) |
| E2E | `e2e-<ts>-<rand>@origa.local` | `e2e-test-password-123` | создаётся/удаётся на каждый тест |

См. `end2end/AGENTS.md` (конвенции) и корневой `AGENTS.md` (общие правила).

## Скриншот-тесты и инвентарь

Инструмент — `end2end/shots/` (ADR-067); документационный контур —
`end2end/documentation/` (inventory.toml + папки фич, uwuwu#1844). Каждый
сценарий по умолчанию снимает пару desktop 1280×800 + mobile 390×844
(ADR-073); строки инвентаря с тегом `mobile-short` снимаются на короткой
высоте 390×400 только явным `--viewports mobile-short` (контракт короткого
экрана общей модалки, uwuwu#2435) — это требование контура для такой
строки, а не дефолт прогона.

```bash
npm run shots -- list                                        # каталог экранов
npm run shots -- coverage                                    # инвентарь: covered / gap / excluded
npm run shots -- coverage --run <outDir>                     # сверка кадров с манифестом прогона
npm run shots -- capture --scenario home --label issue-808  # разовый локальный прогон
```

С правкой интерфейса съёмка идёт с proof: добавьте
`--base origin/master --proof docs/store-screenshots/proofs/issue-<задача>.json`.
`capture --base` сам пишет изменившиеся кадры в `end2end/documentation/features/<фича>/screenshots/`;
команда `shots -- store` для гейт-PR не нужна — она копирует весь прогон и
переписывает неизменённые кадры новыми печатями. Proof-файл коммитится с PR;
`store_screenshots.py prepare --proof` после записи манифеста удаляет старые
proof-файлы, все вердикты которых перекрыты более новыми (uwuwu#3324), поэтому
папка `proofs/` не растёт с каждой задачей. Контракт — в
`docs/store-screenshots/README.md`.

Новый экран = строка состояния в `end2end/documentation/inventory.toml`
(плюс `npm run shots -- gen-inventory`) + сценарий + запись в
`shots/examiner/model.json` в одном коммите. Гейты `coverage.test.ts` и
`documentation-contract.test.ts` работают в `e2e-matrix-guard`; кадры без
доказывающего манифеста остаются `gap`.
