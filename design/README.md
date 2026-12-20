# design/ — эталоны из Stitch

Здесь лежат эталонные экраны из Stitch-проекта «origa» (DESIGN_V2, id
`12041964276445551044`): HTML по структуре VFS канваса и PNG-рендеры этого HTML.
Это слой «как планировалось» рядом со слоем «как есть» — снимками e2e-контура в
`end2end/documentation/` (ADR-067). Машинной связки «состояние инвентаря →
эталон» в этом репозитории пока нет; сравнивайте по `INDEX.md` глазами.

Всё содержимое каталога, кроме этого файла, — генераты
`scripts/sync_stitch_design.py`. Руками файлы не правьте: меняйте дизайн в Stitch
и пересинкайте.

## Запуск

Ключ API берётся из переменной окружения `STITCH_API_KEY` (Stitch → профиль →
Stitch settings → API Keys; значение в репозиторий не пишется). Запасной вариант
для интерактивной оболочки — строка `export STITCH_API_KEY=...` в `~/.bashrc`.
Запускайте из корня репозитория:

```sh
python3 scripts/sync_stitch_design.py                 # проект origa по умолчанию
python3 scripts/sync_stitch_design.py --project <id>  # другой проект
python3 scripts/sync_stitch_design.py --dry-run       # только план, без записей
python3 scripts/sync_stitch_design.py --only login    # перерендерить экраны с подстрокой в пути
python3 scripts/sync_stitch_design.py --force         # игнорировать кэш неизменности
python3 scripts/sync_stitch_design.py --no-render     # только HTML, без PNG
```

Для рендера нужен Chromium в PATH (`chromium` / `google-chrome`, иначе
`--chromium <path>` или переменная `CHROMIUM_BIN`) и сеть: экраны тянут Tailwind
CDN и Google Fonts. Скрипт запускает **один** Chromium на весь прогон и рендерит
экраны последовательно в размере их ноды канваса. Повторный запуск пропускает
экраны с неизменным HTML (хэш в `manifest.json`). Прогон без изменений контента
не переписывает `manifest.json` и `INDEX.md` — для git это no-op: прежние
`etag`/`syncedAt` сохраняются, изменившийся экран получает свежий `etag`.

## Что синкается

Скрипт зеркалит весь VFS проекта, кроме двух префиксов — `documentation/` и
`bdd/` (`DOWNLOAD_SKIP_PREFIXES`). Это наша же загрузка e2e-контура в Stitch от
2026-12-20: снимки и Gherkin-сценарии из `end2end/documentation/` и
`end2end/bdd/features/`. Источник истины этих деревьев — репозиторий, обратная
копия в `design/` не нужна.

Рендерятся только `.html`, размещённые на канвасе, — любого префикса. Файлы
`screens/*.html` и `html/*.html` без ноды канваса (старые варианты, невидимые в
UI Stitch) не скачиваются и не рендерятся. Остальные `.html` (компоненты)
зеркалятся без рендера.

## Что где лежит

- `INDEX.md` — автогенерируемая галерея: все экраны с PNG в одном файле.
  Пересобирается при содержательном изменении синка; вручную не править.
- `screens/<slug>/<Name>.html` — исходник экрана из Stitch (путь = `sourceUri`),
  рядом PNG-рендер с тем же именем.
- `components/`, `images/`, `tailwind.config.js`, `DESIGN.md` — прочее из VFS
  проекта, как отдаёт Stitch.
- `manifest.json` — проект, время синка и по каждому экрану `sourceUri`, `etag`
  ноды, размер, `htmlSha256`. Признак протухшего эталона — только `htmlSha256`:
  у неизменённого экрана `etag` сохраняется прежним.

`DESIGN.md` в этом каталоге — дизайн-система Stitch-проекта, генерат синка.
Продуктовая дизайн-система остаётся в корневом `DESIGN.md` (AGENTS.md, «Границы»).

## Тесты

Hermetic-сьют синка (FakeMcp, без сети и Chromium) —
`scripts/tests/test_sync_stitch_design.py`. Его гоняет джоба `python-tests` вместе
с остальными `scripts/tests`; локально:

```sh
uv run --project scripts pytest scripts/tests/test_sync_stitch_design.py
```

## Происхождение

Скрипт скопирован из `foilcap design/sync.py`; та копия сделана с
`uwuwu-agent design/sync.py` (uwuwu#2394; обобщение фильтра — uwuwu#2459; no-op
финализация и лечение формы манифеста — foilcap#2626). Адаптации под origa:
проект по умолчанию, исключения `documentation/` и `bdd/`, дом в `scripts/`
вместо `design/` и форматирование ruff. При правке скрипта сверяйтесь с
оригиналами (после `ruff format` на обеих копиях), а не изобретайте заново.
Опыт и ловушки транспорта — в вики-ранбуке «Stitch MCP v2 и design-синк эталонов
(DESIGN_V2, один Chromium)».
