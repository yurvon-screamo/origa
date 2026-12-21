# AGENTS.md — Origa

**Origa** — приложение для изучения японского языка (FSRS, OCR, STT, токенизация).
Репозиторий: <https://github.com/yurvon-screamo/origa>

## Стек

| Слой           | Технология                                                                |
|----------------|---------------------------------------------------------------------------|
| Workspace      | Rust 2024 edition, id `net.uwuwu.origa`                                   |
| Бизнес-логика  | `origa/` — Clean Architecture (Use Cases → Domain → Traits)               |
| Frontend       | `origa_ui/` — Leptos 0.8, CSR/WASM, trunk                                 |
| Landing        | `origa_landing/` — Leptos 0.8, SSR/Axum, i18n (EN+RU)                     |
| Desktop        | `tauri/` — Tauri v2 (Windows, Linux, macOS)                               |
| E2E            | `end2end/` — Playwright (TypeScript)                                      |
| CDN / Storage  | Tigris (S3-compatible, user-owned); bucket `origa-cdn`                    |
| Утилиты        | `utils/`, `scripts/` (Python)                                             |

## Структура проекта

```text
origa/          — domain, use_cases, traits, ocr, stt, dictionary
origa_ui/       — Leptos 0.8 frontend (WASM)
origa_landing/  — SSR landing site (Leptos 0.8 + Axum)
tauri/          — Tauri v2 desktop app
end2end/     — Playwright E2E тесты
utils/       — CLI утилиты
scripts/     — Python скрипты обработки данных
marketing/   — воркспейс маркетинг-агента (исполняемое; доки — docs/marketing/)
docs/        — продуктовые доки (decisions/, marketing/, media/, .factcheck/)
design/      — эталоны Stitch (генераты scripts/sync_stitch_design.py)
models/      — ML модели
```

## Локальный корпус CDN ($ORIGA_CDN_DIR / ~/origa-cdn)

CDN-контент (dictionaries, grammar, kanji_animations, ndlocr, phrases, pitch, well_known_set, fonts) — машинное состояние **вне репозитория**: канонический путь `$ORIGA_CDN_DIR`, иначе `~/origa-cdn`. Один seed на машину — его видят все чекауты и ворктри; repo-root `cdn/` больше не читает ничто в коде (`.gitignore`-запись оставлена как страховка от мусора).

- **Резолюция** (единый контракт, `origa/src/corpus.rs` — источник истины): `$ORIGA_CDN_DIR` → `~/origa-cdn` (`HOME`, fallback `USERPROFILE`). Те же правила повторяют `origa_ui/build.rs`, `utils` CLI, `scripts/deploy_cdn.py`, e2e shots — держать синхронно.
- **Seed один раз**: перенести корпус из существующего чекаута (`mv <checkout>/cdn ~/origa-cdn`) или скопировать с прода (`aws s3 sync s3://<bucket> ~/origa-cdn --profile origa-t3`). CI сеет `$GITHUB_WORKSPACE/cdn` артефактом `cdn-download` и резолвит его через workflow env `ORIGA_CDN_DIR`.
- **Пропуск только локально**: без корпуса на машине тесты-потребители рано выходят с маркером `[skip] … local corpus not found at <path>` (один на процесс; виден под `--nocapture` и в выводе упавших тестов — libtest глотает stderr зелёных тестов). В CI корпус гарантирован артефактом: отсутствие или дрейф пина — паника с адресом и хешами (`origa::corpus::corpus_available` / `corpus_pin_matches`), зелёный означает проверено. Пустая строка `CI` приравнена к unset (ADR-024) — так отдельный шаг проверяет локальную ветку. Видимость в дефолтном прогоне даёт `cargo:warning` от `origa/build.rs` (печатается cargo'ом, захвату не подвластен). Битый (присутствующий, но нечитаемый) файл — громкая паника: реальный баг seed'а не маскируется.
- **Сборка UI без шрифтов**: `origa_ui/build.rs` деградирует gracefully (пустой реестр шрифтов, warning про словарь) — так же, как раньше без `cdn/`.

## Среда разработки

Linux: `make tauri-dev` — подставляет loopback `TRAILBASE_URL` и проверяет порт 1420.
Windows — PowerShell-форма ниже. macOS (zsh): `export TRAILBASE_URL=http://127.0.0.1:4000` перед той же командой.
Без `TRAILBASE_URL` сборка печёт прод-бэкенд (ADR-020).

```powershell
$env:ORIGA_CDN_BASE_URL = "https://s3.origa.uwuwu.net"  # ОБЯЗАТЕЛЬНО
$env:TRAILBASE_URL = "http://127.0.0.1:4000"            # ОБЯЗАТЕЛЬНО: иначе прод (ADR-020)
cd tauri && cargo tauri dev
```

### Android dev (эмулятор)

Debug WASM-бандл раздувается до ~300 МБ и крашит Android WebView кучу
(`OutOfMemoryError` в `RustWebViewClient.shouldInterceptRequest`,
tauri-apps/tauri#13554). Для `cargo tauri android dev` обязательно
использовать профиль `wasm-dev` (определён в корневом `Cargo.toml`):
стрип debug-символов + opt-level=1, компилируется быстро, WASM ~8–19 МБ.

```powershell
$env:ORIGA_CDN_BASE_URL = "https://s3.origa.uwuwu.net"
$env:TRUNK_BUILD_CARGO_PROFILE = "wasm-dev"
cd tauri && cargo tauri android dev
```

Без `TRAILBASE_URL` debug-APK печёт прод-бэкенд (ADR-020). Подстановка loopback из `make tauri-dev` для эмулятора не подходит: хост `10.0.2.2` не проходит гард. Остаток — отдельное решение владельца (uwuwu#1663).

**JNI-контекст (ADR-063):** с Tauri 2.11 (tao 0.35) никто не публикует
JavaVM/Application в `ndk-context` — инвариант принадлежит
`tauri/src/android_context.rs` (публикация в `JNI_OnLoad`, Application через
`ActivityThread.currentApplication()`). Не читайте `ndk_context` до
`ensure_initialized()`, не добавляйте второй паблишер (ndk-context паникует
на re-publish). Smoke-тест запуска: `tauri/scripts/android_smoke.sh
<apk>` (используется CI-джобой `android-smoke`, маркеры успеха — в logcat).

### Переменные окружения (compile-time, `build.rs`)

Обязательные: `ORIGA_CDN_BASE_URL`; для сборки `origa_landing` (clippy/test) — также `ORIGA_APP_BASE_URL` (или пара `ORIGA_BASE_URI` + `ORIGA_APP_URI_PREFIX`), без неё `origa_landing/build.rs` паникует.
`TRAILBASE_URL`: обязательна для локальной web-сборки и Windows/macOS desktop-рецепта. В make-контуре (`serve-ui` / `dist` / `tauri-dev`) гард проверяет значение или подставляет loopback. В прямых сборках unset = прод-дефолт (ADR-020).
Опциональные: `ORIGA_CDN_REGION`, `ORIGA_VERSION`, `ORIGA_COMMIT`, `ORIGA_BUILD_DATE`, `ORIGA_LANDING_BASE_URL` (дефолт `https://origa.uwuwu.net`), `SENTRY_DSN`, `SENTRY_ENVIRONMENT`, `UMAMI_WEBSITE_ID` / `UMAMI_DISABLED` (только `origa_ui` build.rs: analytics override и CI-мьют `UMAMI_DISABLED=1`; пустое значение = трекер скомпилирован out — ADR-054).

**Sentry** (ADR-036): единый `SENTRY_DSN` пробрасывается во все build-скрипты; пустой/не задан = Sentry отключен. `SENTRY_ENVIRONMENT` маппится в CI из `version_type` (`stable`→`production`, `prerelease`→`staging`, иначе `development`). `SENTRY_RELEASE` выводится из `ORIGA_VERSION` (отдельная CI-переменная не нужна). Локально для теста Sentry:

```powershell
$env:SENTRY_DSN = "https://<public_key>@o<orgid>.ingest.sentry.io/<projectid>"
$env:SENTRY_ENVIRONMENT = "development"
$env:ORIGA_CDN_BASE_URL = "https://s3.origa.uwuwu.net"
$env:TRAILBASE_URL = "http://127.0.0.1:4000"            # иначе прод (ADR-020)
cd tauri && cargo tauri dev
```

**DNS naming scheme** (CI/CD production):

- `ORIGA_BASE_URI` — base domain (e.g. `origa.uwuwu.net`)
- `ORIGA_CDN_URI_PREFIX` — CDN subdomain prefix (e.g. `cdn` → `s3.origa.uwuwu.net`)
- `ORIGA_APP_URI_PREFIX` — app subdomain prefix (e.g. `app` → `app.origa.uwuwu.net`)
- Landing = base domain (no prefix)

**DNS-зона `uwuwu.net`** (ADR-046, 2026-09-03; NS → Bunny с 2026-09-19): регистратор OnlineNIC
(истекает 2026-11-23 — продлить!), NS = `coco`/`kiki.bunny.net`, geo-split через Scriptable DNS
(скрипт 91629 `infra/bunny-dns/`): RF-клиенты → A-ветка, мир → CNAME напрямую (Railway/CloudFront).
RF-ветка (ADR-061, 2026-09-30): ВМ Aeza-RU СПб `193.233.217.243`, nginx stream SNI-demux →
Railway/Tigris, конфиги `~/rf-proxy-infra` (ВМ) + `~/rf-proxy-infra` (ноут). Старый фронт
Aeza Frankfurt `85.192.63.249` залочен РКН из РФ целиком (жив для мира: pass/uwuwu.ru/xray).
Cloudflare для этой зоны запрещён: ТСПУ из РФ не достаёт до CF NS (инцидент 08–09.2026) —
не делегировать зону на CF без отдельного ADR.

**Local dev:** `$env:ORIGA_CDN_BASE_URL = "https://s3.origa.uwuwu.net"` (production CDN endpoint — read-only, safe to use directly; cache policy is tiered, see CDN / S3 below). Прямые `trunk serve`, `trunk build --release` и `cargo tauri dev` без env молча печут прод-TrailBase (ADR-020/023) — известный остаток; используйте make-цели.
**Browserslist warning:** local trunk builds of `origa_ui` print `caniuse-lite is outdated` — harmless, the data is frozen inside trunk's standalone tailwindcss binary; `npx update-browserslist-db` is a no-op here. Fix and details: `origa_ui/AGENTS.md` → Development.
**Landing dev:** `$env:ORIGA_CDN_BASE_URL = "https://s3.origa.uwuwu.net"; $env:ORIGA_APP_BASE_URL = "https://app.origa.uwuwu.net"` (`ORIGA_LANDING_BASE_URL` необязателен — дефолт `https://origa.uwuwu.net`)

## Команды

```powershell
cargo test --workspace                              # все тесты
cargo test -p origa -- --nocapture                  # с выводом
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --check && cargo fmt
```

Канонические make-цели dev-контура (Linux; `make env-check` / `check` / `test` / `serve-ui` / `serve-landing` / `dist` / `tauri-dev` / `e2e` / `shots` / `css-landing`) — те же команды под fail-closed env-гардами (`scripts/dev-guards.sh`): локальный контур не смотрит в прод-TrailBase, чужие слушатели портов и несобранное окружение свежего ворктри ловятся до старта серверов (`make env-check` — отчёт по окружению с remedy). Linux desktop — `make tauri-dev`; Windows/macOS — явный `TRAILBASE_URL` перед командой, без него сборка печёт прод.

Тесты: `rstest` (параметризованные). Конфиги: `.rustfmt.toml` (max_width=100), `clippy.toml` (complexity=25).

### Сборка лендинга (`origa_landing`)

Для пересборки CSS лендинга нужны node-зависимости: выполните `npm ci` в `origa_landing/` (альтернатива — `bun install`). Без них `cargo build -p origa_landing` не падает: когда требуется пересборка, build-скрипт печатает `cargo:warning` и продолжает с закоммиченным `style/landing.processed.css`, который может быть устаревшим (в свежем клоне закоммиченный CSS обычно свеж и пересборка не нужна вовсе). Если CSS-файла нет вовсе — сборка падает с инструкцией. Production Docker не содержит node и всегда использует закоммиченный CSS: изменили `style/landing.css` — пересоберите и закоммитьте `landing.processed.css` (`just css` в `origa_landing/`), иначе правка не попадёт в прод.

### SSR-тесты лендинга (ADR-066)

Целевые тесты `origa_landing` требуют фичу `ssr` — без неё они не собираются
вообще, поэтому `cargo test --workspace` их не выполняет. Отдельная команда:

```powershell
$env:ORIGA_APP_BASE_URL = "https://app.origa.uwuwu.net"     # build.rs landing паникует без неё
$env:ORIGA_LANDING_BASE_URL = "https://origa.uwuwu.net"      # вшивается в бинарь (env! в тестах)
$env:CARGO_PROFILE_DEV_DEBUG = "0"; $env:CARGO_PROFILE_TEST_DEBUG = "0"
cargo test -p origa_landing --features ssr
```

`CARGO_PROFILE_*_DEBUG=0` обязателен: крейт встраивает ~120 markdown-файлов
(`include_str!` в реестрах блога и доков), debug-информация не влезает в линкер
rust-lld (stable ≥ 1.98) — «relocation out of range» / «section too large».
Без отладочной информации крейт линкуется за секунды вместо десяти минут.

## Ключевые зависимости

`rs-fsrs` (FSRS), `ort` + NDLOCR-Lite (OCR), `ort` + `rustfft` (Whisper STT),
`lindera 6` + SudachiDict (токенизация; сборка: `scripts/build_sudachidict.py`), `serde`/`bincode`/`rkyv` (сериализация),
`rusqlite` (БД), Leptos 0.8 + `leptos_router`/`leptos-use`/`leptos_i18n` (frontend),
`sha2`/`hmac` (TrailBase auth), `tracing`/`tracing-wasm` (логирование).
Плагины: opener, tts, deep-link (`origa://`), single-instance, updater, process.

## CDN / S3

Tigris object storage (S3-compatible, endpoint `https://t3.storage.dev`) — bucket `origa`, раздача через CloudFront (`infra/cloudfront/cf-dist-cdn-net.json`, ADR-058) прямо из Tigris; URL `https://s3.origa.uwuwu.net` вшивается через `build.rs`. Трейт: `origa/src/traits/cdn_provider.rs`, реализация: `origa_ui/src/repository/cdn_provider.rs`. Миграция на user-owned Tigris (ADR-037) была откачена в #372 (DPI-throttle на Cloudflare-роутинге для РФ); orphaned-ресурсы той миграции (user-Tigris bucket `origa-cdn` ~4 GB, R2, Worker) ждут cleanup.

**Доставка из РФ** (ADR-061, 2026-09-30): RF-ветка Bunny geo-split → ВМ Aeza-RU СПб `193.233.217.243` (nginx stream SNI-demux → Railway/Tigris, серты acme.sh DNS-01 Bunny, IaC `~/rf-proxy-infra`). Мир идёт напрямую: CNAME на Railway (origa/app) и CloudFront (s3). Старый Aeza-Frankfurt фронт залочен РКН из РФ целиком (ADR-059 superseded для RF-ветки); для мира pass/uwuwu.ru/xray остаются на нём. План Б при деградации прямого маршрута — цепочка РФ→EU (~30 мин на развёртывание).

Профиль `~/.aws/credentials [origa-t3]` — для `deploy_cdn.py` / `refresh_cache_control.py`; профиль `[origa]` — легаси выведенного Railway-бакета, не использовать. Контракт кредов: env `AWS_ACCESS_KEY_ID` при наличии приоритетнее профиля — CI передаёт scoped-ключи через env. Скрины PR заливаются профилем `[origa-t3]` (endpoint `https://t3.storage.dev`, bucket `origa`) — см. «UI-скриншоты».

Все объекты — статические, но кэшируются по-разному в зависимости от частоты изменений. Политика в `scripts/_cdn_cache.py`, применяется в `deploy_cdn.py`.

- **Truly-static** (`public, max-age=31536000, immutable`): ML-модели (`ndlocr/`, `whisper/`), kanji SVG/frames (`kanji_animations/`, `kanji_frames/`), audio фраз (`phrases/audio/`), системный словарь lindera (`dictionaries/`)
- **Release-updated** (`public, max-age=300, must-revalidate`): контент-JSON — `grammar/`, `dictionary/`, `phrases/phrase_index.json`, `phrases/data/`, `pitch/`, `well_known_set/`
- **Always-fresh** (`no-cache`): `manifest.json`

immutable уместен только для truly-static файлов. `grammar`/`phrases`/`dictionary` обновляются каждый релиз (W-11, P-3, L-4, S-3) — для них immutable означал CDN edge-cache poisoning (PR #182): S3 обновлялся, а edge держал годовой кэш и отдавал устаревшую версию, пока кэш не сбросили вручную.

```powershell
python scripts/deploy_cdn.py            # генерация манифеста + инкрементальный деплой (по политике)
python scripts/deploy_cdn.py --dry-run  # показать что будет залито + Cache-Control каждого файла
```

**Pre-parsed rkyv-блобы** (`dictionaries/JmdictFurigana.rkyv`, `dictionary/vocabulary.rkyv`): клиенты грузят
готовые rkyv-блобы вместо парсинга текста/JSON на каждом старте. `deploy_cdn.py` Step 0.5 автоматически
перегенерирует их (`cargo run -p utils -- build-cdn-rkyv`, skip при свежем header) и fail-loud ассертит
freshness против исходников. Порядок при релизе: **деплой CDN до мержа/релиза приложения** (e2e CI качает
блобы с прода через `end2end/cdn-manifest.txt`; fallback-цепочки толерантны к окну несогласованности в обе
стороны). Ручная правка словарей — как раньше в исходниках локального корпуса (`~/origa-cdn`); блобы перегенерятся при следующем деплое.

Манифест (`manifest.json`) содержит SHA256 хеши версионных файлов и позволяет клиенту обнаруживать обновления. Деплоится с `Cache-Control: no-cache`.

**Корпус-тесты и окно деплоя (grammar)**: `near_miss_coverage`, `grammar_regression_checks` и `grammar_migration::merge_twins` сравнивают скачанный `grammar_v3.json` с пинами кода, поэтому окно «деплой корпуса → мерж фикстур» неизбежно при доктрине выше и закрывается бампом пина, а не тихим пропуском. Пин версии корпуса — `origa/tests/fixtures/cdn_grammar_v3.sha256` (sha256sum-формат, `include_str!`): локально дрейф печатает `[skip] … corpus drift`, в CI — падает с seen/expected хешами (фикстурный PR обязан зайти до зелёного Test на чужих диффах). Обязанности фикстурного PR: бампить пин-файл вместе с контент-пинами; ревьювер проверяет бамп в диффе и отсутствие дрейфа в логе CI после мерджа. После пересборки обоих производных блобов и бампа пина прогнать локально `cargo test -p utils --test grammar_precompute_readings -- --nocapture` и убедиться, что тест доставленного блоба `delivered_grammar_blob_renders_anchor_readings_in_hiragana` отработал без `[skip]`-маркера; до бампа пина прогон доказательством не считается — при дрейфе pin-drift guard (`corpus_pin_drifted`) пропускает ассерты доставленного блоба, остаётся только `[skip]`-маркер. При расхождении якоря аннотатора флипнуть `ANCHORS` и ожидание доставленного блоба в том же PR: ассерты доставленного и пересобранного блоба читают одну константу `ANCHORS` (комментарий над `assert_anchor_readings` в `utils/tests/grammar_precompute_readings.rs`); ревьювер проверяет флип как часть фикстурного диффа рядом с бампом. Инстанс origa#2585 записан в вики-доке «Origa: пин-гейт корпус-тестов грамматики» (секция 15.12.2026 UTC). Пин проверенного ключа слов (`origa/tests/fixtures/word_identity_corpus.sha256`, чанки `dictionary/`, `kanji.json`, JmdictFurigana и SudachiDict) бампится по тому же правилу: при смене словаря фикстурный PR обновляет его вместе с контент-пинами, иначе контракт-тест `word_identity_table_contract` локально уходит в skip, а в CI падает. Пересборка таблицы `origa/src/domain/knowledge/word_identity_aliases.rs` — ручная процедура. Бампните пин на новый снимок прода. Запустите перебор из репо: `WORD_ALIASES_PRINT=1 cargo test -p utils --test word_identity_table_contract -- --nocapture` — тест печатает пары строками `    ("вариант", "канон"),` и кандидатов строками `    "вариант",`, готовыми к вставке в исходник. Набор правил зависит от версии таблицы: на мастере — `#1759`; после мерджа PR origa#1083 — `#1759`, `A`, `B`, `T`, `R` (uwuwu#1865). Условия и числа A/B/T/R — в ADR-095, дополнение 08.12.2026. Стоп-лист гейта по глоссам, двенадцать курируемых исключений и три разворота перечислены в шапке таблицы после мерджа #1083; до мерджа шапка знает только `#1759`. Вселенную задаёт та же версия: после мерджа — весь словарь, до мерджа — `popular_words` плюс три курируемые формы. Сверьте вердикты с глоссами корпуса, запишите оба списка в исходник и повторите печать — блоки обязаны совпасть с исходником. Контракт-тест с `--nocapture` обязан отработать без маркера `[skip]`: зелёный тест с маркером означает, что таблица не проверялась.

### Магазинные ассеты (ADR-068)

Скриншоты App Store, feature graphics Play и маркетинговые креативы живут в CDN под `media/**`, а не в репо. Реестр — `docs/media/store-assets.json` (ключ, хеш, происхождение, флаг `personalData`). Карта зон — `docs/media/README.md`. Бинарник в git не идёт: новый ассет кладётся в `store-assets/` (gitignored) и публикуется скриптом.

```powershell
python scripts/publish_media.py --dry-run            # план: ключи, размеры, флаги
python scripts/publish_media.py                      # заливка + обновление реестра
python scripts/publish_media.py --verify             # сверка реестра с CDN (без AWS-кредов)
```

Переснятый набор: `python scripts/publish_media.py --source store-assets/<dir> --prefix media/<канал> --kind <kind> --channel <канал>`. Ключ content-addressed — те же байты держат тот же URL. Профиль AWS — `[origa-t3]`.

### Microsoft Store (MSIX, ADR-042)

Store-дистрибуция — **MSIX-пакет**: Store сам подписывает и хостит его, CA-сертификат не нужен (linked-EXE путь ADR-041 с CDN-зеркалом `releases/` удалён — Store отклонял неподписанный EXE по 10.2.9, а подписка недоступна). Сборка: `tauri/scripts/build-msix.ps1` (единственный источник: store-build `ORIGA_APP_STORE=1` + стейджинг + MakeAppx/signtool с эфемерной самоподписью). CI: job `build-windows-store` в отдельном reusable `_build-windows-store.yml` — stable-теги + `workflow_dispatch` input `force_store_msix` (smoke → версия `0.0.0.<run>`, НЕ сабмитить). Артефакт `.msix` + `.pfx` + пароль живёт 7 дней в Actions.

```powershell
# локальная smoke-сборка и установка:
cd tauri; ./scripts/build-msix.ps1 -Version 0.7.0
# импортировать target/msix/Origa.msix.pfx в Cert:\CurrentUser\Trusted People (пароль в .password.txt)
Add-AppxPackage -Path target/msix/Origa_0.7.0_x64.msix
```

Updater в store-сборке скомпилирован out (`not(app_store)` гейт, политика 10.2.5); прямые загрузки NSIS обновляются через Tauri updater как раньше. Identity-плейсхолдеры `INJECT-PC-*` в манифесте заполняются после создания «MSIX or PWA app» продукта в Partner Center. Пересабмит = бамп версии. Runbook: ADR-042.

Обновить Cache-Control на существующих объектах (one-time, после смены политики — новые upload'ы уже корректны, но старые объекты хранят прежний заголовок):

```powershell
python scripts/refresh_cache_control.py --dry-run  # read-only: HEAD на каждый объект, показывает что изменится
python scripts/refresh_cache_control.py             # применить (server-side copy-object с REPLACE metadata)
```

Идемпотентен: обновляются только объекты с неверным Cache-Control. При сбое на середине объект пропускается, скрипт продолжает; повторный запуск дозаполнит остальное. Ключи с shell-метасимволами (потенциальная инъекция через `pwsh -Command`) отбрасываются с предупреждением; CJK-имена kanji-файлов (`一.svg` и т.п.) обрабатываются корректно.

## UI-скриншоты

Скриншоты интерфейса снимает один инструмент — `end2end/shots/` (ADR-067). Документационный контур живёт в `end2end/documentation/`: `inventory.toml` — единый источник истины (сценарии + состояния), папка на фичу с README, Gherkin и PNG в `features/<фича>/screenshots/` (uwuwu#1844). Свой скрипт снятия НЕ пиши: новый экран = строка состояния в `inventory.toml` (+ перегенерация `npm run shots -- gen-inventory`); новый сценарий обязан нести ≥1 examined screen в `end2end/shots/examiner/model.json` тем же коммитом, иначе красится CI (детали и локальная проверка — `end2end/AGENTS.md`, § Screen examiner).

```bash
cd end2end
npm run shots -- list                                          # каталог экранов (из inventory.toml)
npm run shots -- capture --scenario home --label issue-808      # снимок (desktop 1280×800 + mobile 390×844)
npm run shots -- capture --scenario home --label issue-808 --upload   # + заливка в CDN и ссылки
npm run shots -- gen-inventory                                 # перегенерировать inventory.generated.ts из inventory.toml
npm run shots -- coverage                                      # построчный инвентарь: покрыто/дыра/исключено
npm run shots -- coverage --run /tmp/opencode/shots/<checkout-slug>/<label>     # сверка кадров, печати proof и вьюпортов с манифестом

npm run shots -- store --out /tmp/opencode/shots/<checkout-slug>/<label>        # разовый локальный прогон; в гейт-PR не вызывать
```

Проверка доказательства читает печать `origa-proof` из байтов PNG (commit/screen) и сверяет commit с HEAD гейта по родству и между кадрами; поле `commit` манифеста информационное. Кадр снимается только после того, как маркер экрана установился; пересъёмка на новом коммите меняет sha256 и CDN-ключ даже при той же картинке. Печать не защищает от перепечатки PNG; `--base-url`/dist печатают HEAD чекаута, а не снятый бандл.

Гейт стор-кадров описан в `docs/store-screenshots/README.md`: съёмка с правкой интерфейса идёт через `capture --base origin/master --proof docs/store-screenshots/proofs/issue-<задача>.json`, обновляются только изменившиеся кадры.

- **Проверка окружения до съёмки** (`shots/preflight.ts`): без шрифтов локального корпуса бандл соберётся без `@font-face` (скрины уйдут в sans-serif); чужой слушатель на портах харнеса (три порта выводятся из абсолютного пути чекаута, 1420 / 4000 / 8080 — канонические значения CI; CDN-порт только при локальном корпусе, corpus-less прогон его не биндит) — это ошибки, прогон не стартует; отставший локальный корпус и отсутствие словаря токенизатора — предупреждения.
- **Куда падают файлы**: съёмка пишет в `/tmp/opencode/shots/<checkout-slug>/<label>/`; базовые кадры для диф-ревью живут в `end2end/documentation/features/<фича>/screenshots/` под стабильными frame-именами (capture и `store` пишут сразу туда). Старое правило «PNG в git не коммитим (#797)» отменено словом владельца 26.11 (у#1671): «делаем скрины и храним их в репе».
- **Инвентарь**: `end2end/documentation/inventory.toml` — сценарии (`[[scenarios]]`, включая пины урока) и состояния (`[[states]]`, включая опубликованные CDN-ссылки `[[states.published]]`); `end2end/shots/inventory.generated.ts` — его генерируемая проекция (правка ТОЛЬКО через `npm run shots -- gen-inventory`). Контрактный тест `shots/documentation-contract.test.ts` держит связку инвентарь↔папки↔README/feature↔PNG↔размеры; отдельного workflow `documentation.yml` он не гейтит merge, но тот же тест идёт в gating `test:unit`.
- **Заливка**: ключ content-addressed — `pr-screenshots/{label}/{scenario}--{screen}--{viewport}-{sha8}.png`, `immutable` допустим именно потому, что ключ содержит хеш (доктрина `scripts/_cdn_cache.py`, прецедент #182). Профиль AWS — `[origa-t3]`.
- **Пайп фабрики** требует скрины в отчёте и в теле PR — бери их отсюда, а не пиши свой сценарий.

## Дизайн-эталоны Stitch (`design/`)

`design/` — эталоны из Stitch-проекта «origa» (`12041964276445551044`, DESIGN_V2): HTML-экраны канваса, их PNG-рендеры в размерах e2e-вьюпортов (десктоп 1280×800, мобильный 390×844), `manifest.json` (etag ноды, размер кадра, `htmlSha256`) и галерея `INDEX.md`. Всё содержимое каталога, кроме `README.md`, — генераты `scripts/sync_stitch_design.py`: руками не править; экраны менять в Stitch и пересинкать, дизайн-систему — в корневом `DESIGN.md` с перезаливкой в Stitch.

```bash
python3 scripts/sync_stitch_design.py --dry-run   # план: что скачается и отрендерится
python3 scripts/sync_stitch_design.py             # синк (STITCH_API_KEY в окружении, Chromium в PATH)
uv run --project scripts pytest scripts/tests/test_sync_stitch_design.py   # hermetic-сьют синка (FakeMcp)
```

- Слой «как планировалось» к слою «как есть» (`end2end/documentation/`): `end2end/documentation/design-references.toml` связывает каждое состояние инвентаря с эталоном (или явной причиной «без плана»), а `cd end2end && npm run gen-references` собирает из таблицы блоки «План и факт» в README фич — факт и план рядом; сравнение глазами, пиксельного гейта нет. Контракт — `end2end/shots/design-references.test.ts` (в `test:unit`).
- `documentation/` и `bdd/` в VFS Stitch — наше зеркало e2e-контура (`end2end/documentation/`, `end2end/bdd/features/`, загружено 2026-12-20); синк их не тянет (`DOWNLOAD_SKIP_PREFIXES`), источник истины — репозиторий.
- `design/**` вне области qlty (генераты: форматтер не может быть последним писателем HTML и `manifest.json` с пинами `htmlSha256`). Код контура — `scripts/sync_stitch_design.py` и его тест — линтается вместе с остальным `scripts/`.
- `design/DESIGN.md` — байтовая копия корневого `DESIGN.md`: продуктовая дизайн-система загружена в Stitch как единственная дизайн-система проекта. Источник истины — корневой файл; изменили его — перезалейте в Stitch (`stitch upload design DESIGN.md --project <id>`) и пересинкайте. Расхождение копии с корневым файлом — дрейф.

## CI/CD

Workflows: `ci.yml`, `docker.yml`, `tauri.yml`, `cleanup-cache.yml`, `seed-cache.yml` (посев common-кэшей на master — dispatch/schedule, PR #934).
CI: lint + test + e2e + docker build (2 images: landing + ui).
CD: 2 Docker images (GHCR) + Railway deploy (2 services).
Targets: Windows x86_64, Linux x86_64, macOS aarch64. Релиз при push `master` + tag `v*.*.*`.
Linux-каналы: `.deb` (Debian/Ubuntu) + `.rpm` (RHEL/Fedora) — оба с ин-апп self-updater (pkexec); Arch — локальная сборка пакета из релизного rpm (makepkg + pacman -U; in-app check пропускается без dpkg/rpm). Flatpak убран (ADR-065, supersedes ADR-064), AppImage убран (ADR-064).

**Path-based job filtering** (`ci.yml`, PR-only): джоба `changes` (dorny/paths-filter, SHA-pinned) превращает изменённые компоненты в per-job флаги `run_*`; джобы скипаются через `if: needs.changes.outputs.run_<job> == 'true'`. Компоненты: `core` (origa/**, Cargo.*, build_defaults.rs, .cargo/**, .dockerignore, .taurignore, lint-конфиги), `wasm` (origa_ui), `landing`, `tauri` (+tauri-plugin-aswebauth), `e2e` (end2end), `utils`, `tts` (tts/** → Lint), `python` (scripts/**, translator/**), `ci` (.github, .opencode, marketing/.opencode/hub, Makefile → полный прогон), `factory` (.opencode/factory/** — не run_*-флаг джобы, а выход `factory_audit` для step-level условия factory bun audit в Lint, uwuwu#2676). `run_lint` покрывает все qlty-цели (доктрина ci.yml, инвариант #5): Lint = cargo fmt/clippy + qlty check (дельта, кросс-языковой линтер+форматтер гейт). Релизные теги и workflow_dispatch форсируют полный прогон. `docs-hygiene` — гейт процессного мусора вне path-фильтра (гвард всего дерева не фильтруется по путям, #791-класс): работает на каждом PR, docs-only PR гоняет ровно его из содержательных джоб. Сам запрет и его классы — в «🚫 НИКОГДА»; механические подписи — в джобе `docs-hygiene` ci.yml.

Инварианты (нарушение = silent skip / дырявый gate; канон — доктрина в шапке ci.yml, номера совпадают):

1. Gate: `skipped` легален ТОЛЬКО при `run_* == false` (path-skip); skip при `run=true` (каскадный отказ upstream) роняет CI Gate — единственный required check, fail-closed под auto-merge. `if: always()` на `check` не удалять.
2. Флаг `run_*` джобы влечёт флаг каждой её фильтруемой зависимости (иначе skipped-dependency молча скипает джобу даже при её флаге `true`). Проверяется механически: `.github/scripts/check_filtered_needs.py`, вызванный из `.github/scripts/check_lightweight_delta.py` (канон — шапка `ci.yml`, инвариант 2).
3. `changes` и `version` не фильтруются: gate ассертит их success-only (упавший detection = красный PR, не зелёный). То же для гвардов, проверяющих всё дерево (docs-hygiene): не фильтруются по путям (#791-класс) — фильтрованный триггер уже проверки по дереву (регистр, разделители). Гвард с фильтром легитимен, только если фильтр не уже входов его проверки (gate-completeness: `run_ci` покрывает `.github/**` — предмет его проверки).
4. `e2e-report` без своего run-флага: следует за result'ом e2e, в gate ассертится через `run_e2e`.

Новая джоба: `run_*` output в `changes`, `if`, строка в `check.needs` + `gate()`-ассерт; её флаг должен влечь флаги всех фильтруемых зависимостей (инвариант 2); неизвестная форма `if` — отказ. Пятый обязательный шаг — классификация нового `run_*` в `.github/scripts/check_lightweight_delta.py` по классу триггера: тяжёлый флаг (джоба исключается на `tests_only` и `docs_only` дельтах) → `HEAVY_FLAGS`, и в его `run_*` выражение добавляются исключения `steps.delta_class.outputs.tests_only != 'true'` и `steps.delta_class.outputs.docs_only != 'true'` плюс push-guard `steps.push_class.outputs.tests_only != 'true'` (push-guard разрешён только тяжёлым флагам — `check_contract` ассертит равенство); флаг инфраструктурной поддержки тестов, скипаемый только на `docs_only` и бегущий на `tests_only` (образцы: `run_cdn_download`, `run_test`, `run_wasm_test`, `run_python_tests`) → `DOCS_EXTRA_FLAGS`; безусловный контур, бежит всегда (`run_lint`, matrix guard) → `KEEP_RUNNING`; намеренное PR-only исключение с обоснованием комментарием рядом → `PR_ONLY_FLAGS` (с 2026-12-17 пуст: Screen Examiner выведен из CI приказом владельца, uwuwu#2647). Без строки в одном из кортежей `check_wiring` флаг и его gate-строку не пинит, а `gate-completeness` проверяет лишь membership в `check.needs` — провал всплывёт только красным Lint в CI (origa#2430). Безусловный гвард, проверяющий всё дерево (docs-hygiene) — без `run_*`/`if`, те же `check.needs` + success-only ассерт (гвард с фильтром — только если фильтр не уже входов проверки, см. инвариант 3). Гвард `gate-completeness` (python: `.github/scripts/check_gate_completeness.py`) ассертит полноту `check.needs` механически — новая джоба вне гейта красит PR самим CI.

## Границы

### ✅ ВСЕГДА

- `cargo clippy --workspace --all-targets -- -D warnings` + `cargo fmt` + `cargo test --workspace` перед коммитом
- `ORIGA_CDN_BASE_URL` установлена перед сборкой

### ⚠️ СПРОСИТЕ СНАЧАЛА

- Изменения в `Cargo.toml` (workspace deps), `.github/workflows/`, `origa/src/domain/`, линтер-конфигах

### 🚫 НИКОГДА

- Коммит без тестов / `unwrap()` в production / `#[async_trait]` / `#[allow(dead_code)]`
- `println!` / `console.log` в production / удаление тестов
- Чужие шрифты (Inter, Roboto и т.п.): только Cormorant Garamond (заголовки), Noto Sans (основной текст), IBM Plex Mono (код и техданные) по ролям из DESIGN.md
- `border-radius` на основных UI / `box-shadow` с blur (только жёсткие offset-тени)
- Процессный мусор в репе: ворклоги, планы, хендоффы, выгрузки аудитов, stale-бэкапы,
  разовые срезы — их дом тело задачи и вики (гейт `docs-hygiene` в ci.yml)

## Браузер-совместимость (Baseline)

Браузер-таргет проекта: **Baseline Widely available** (фичи интероперабельны во всех движках ≥30 месяцев; Tauri webviews — WKWebView / WebView2 / webkitgtk — та же рамка). Новые Web API/CSS допустимы с фоллбэком или чистой деградацией на движках вне таргета (web-слои: `origa_ui` WASM, `origa_landing` SSR). Ориентир — [web.dev/baseline](https://web.dev/baseline).

## Маркетинг и SEO (`docs/marketing/`)

Вся маркетинговая/SEO-документация собрана в `docs/marketing/` (вход: `docs/marketing/README.md` — карта документов). Ключевое: спрос по 4 локалям — `docs/marketing/research/2026-09-16-keyword-research.md` (§15 — практическая валидация Wordstat/Trends/Bing API/GSC); мастер-стратегия — `docs/marketing/strategies/origa-seo.md`; исполнение контент-конвейера — issue #576. Конвенции: ресёрчи `YYYY-MM-DD-тема.md`, устаревшее не удаляется (баннер `⚠️ Superseded` + ссылка на преемника), ключи/креды в репо не хранить (ключ Bing Webmaster — в uwuwu-вики).

## Документация лендинга (`/docs/*`)

Раздел `/docs` — markdown-driven (как `content/blog/`), контент в `content/docs/{en,ru,ko,vi}/*.md`,
4 языка (EN+RU+KO+VI). Landing = единственный LLM-facing surface для Origa (GPTBot/ClaudeBot/PerplexityBot
не индексируют GitHub для японских запросов), поэтому критична актуальность и точность.

### Tone rules (наследуются от лендинга + дополнения)

- Без pricing, open source, license, BSL, без superlatives, без humor,
  прямое обращение "you"/"вы".
- **Без сравнений с конкурентами.** `/compare` уже это закрывает. docs = "как работает + как пользоваться",
  не "чем лучше".
- **Без конкретных чисел**, которые могут меняться между релизами: cards/day, FSRS-параметры, размеры
  корпусов в точных значениях, latency в мс. Качественные описания вместо цифр.
- Числа разрешены только если они стабильны: JLPT levels N5–N1, форматы файлов (`.apk`, `.deb`),
  версии моделей.

### Definition of Done (релиз)

Если в релизе меняется behavior фичи, упомянутой в `/docs/*`, контент соответствующей doc-страницы
обновляется в том же PR. Markdown-файлы коммитятся вместе с кодом.

## Git

Коммиты на английском. Ветка: `master`. Теги: `v*.*.*` для релизов.

### Релизы и CHANGELOG

- Перед пушем stable-тега `v*.*.*` заполнить секцию версии в корневом `CHANGELOG.md` (формат — в шапке файла; русский, буллеты, ≤500 символов). Секция обязательна для джобы `upload-rustore`: без неё CI-загрузка в RuStore падает до создания черновика.
- Тексты `CHANGELOG.md` всегда прогонять через `desloper --lang ru --json CHANGELOG.md` (AI-slop аудит); находки p0/p1/p2 должны быть нулевыми — реальные находки исправлять, ложные срабатывания не править под метрику.
- Если `upload-rustore` упал на теге — recovery: ручной ресабмит через RuStore Console («Что нового» правится там же). Первая E2E-проверка multiline whatsNew на API RuStore — первый stable-тег после внедрения CHANGELOG-механики.
- Google Play closed testing (#747): теги stable + prerelease автоматически заливают AAB в трек `alpha` (джоба `upload-google-play`; изолирована от `release.needs` — падение загрузки не роняет GitHub Release). VersionCode для тегов считает `.github/scripts/compute-android-versioncode.sh`: `база×100 + N` для rcN, `+99` для stable — строго монотонно внутри поезда; исторические ручные заливки использовали тауриевскую формулу (максимум 4004), при неожиданной коллизии — бамп версии. Повторный пуш уже доставленного тега невозможен (versionCode burned в Play) — recovery: бамп rc-суффикса или patch. Пустой секрет `PLAY_SERVICE_ACCOUNT_JSON` = красная джоба при зелёном релизе (ожидаемое напоминание). Prerequisites: SA с ролью Release to testing в Play Console, включённый androidpublisher API в GCP-проекте SA, трек с API-именем `alpha`.
