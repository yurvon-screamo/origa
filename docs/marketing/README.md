# Origa — Маркетинг и SEO (карта документов)

> **Входная точка для агентов и людей.** Обновлено: 2026-12-04. Устаревшее и исполненное в репу не хранится — git-история помнит.

Рабочий воркспейс маркетинг-агента — `marketing/` в корне монорепы (территории рынков, инструменты агента); канон-ресёрчи — в приватной вики uwuwu (`bot/Маркетинг/`, например `2026-12-03-ai-visibility-december`); здесь — стратегии, плейбуки, гайды и исторические сентябрьско-октябрьские срезы.

## Быстрая навигация

| Задача | Документ |
|---|---|
| Спрос по 4 локалям (что живо/мертво, валидация Wordstat/Trends/Bing/GSC) | [`research/2026-09-16-keyword-research.md`](research/2026-09-16-keyword-research.md) — **§15** |
| Мастер-стратегия SEO | [`strategies/origa-seo.md`](strategies/origa-seo.md) |
| Наращивание авторитетности | [`strategies/seo-authority-playbook.md`](strategies/seo-authority-playbook.md) |
| Внешние площадки (куда постоваться) | [`strategies/origa-distribution-platforms.md`](strategies/origa-distribution-platforms.md) |
| Outreach-процессы и контакты | [`playbooks/outreach-contacts.md`](playbooks/outreach-contacts.md) |
| Ответы на возражения (запуск) | [`playbooks/objections-handling.md`](playbooks/objections-handling.md) |
| Reddit (карма 3 → launch-ready) | [`strategies/reddit-strategy.md`](strategies/reddit-strategy.md) |
| Конкуренты: KanaDojo / Naminori / SRS-механики | [`research/2026-09-18-*.md`](research/) |
| Позиционирование vs конкуренты | [`product-positioning.md`](product-positioning.md) |
| Правила текста лендинга (тон, запреты) | корневой `AGENTS.md`, раздел «Документация лендинга» (правила пересказаны там; контент-план исполнен, удаляется PR #1043 — класс процессного мусора, #1901) |

**Исполнение — issue [#576](https://github.com/yurvon-screamo/origa/issues/576)** (контент-конвейер, волны SEO, итоговый лист 4 локалей).

## Структура

```text
docs/marketing/
├── README.md                 ← эта карта
├── product-positioning.md    ← позиционирование vs конкуренты (свежесть не проверялась с 2026-06)
├── strategies/               ← origa-seo · seo-authority-playbook ·
│                              origa-distribution-platforms · reddit-strategy
├── research/                 ← 2026-09-16-keyword-research (главный) ·
│                              2026-09-18-{kanadojo, naminori, grammar-relearning-ghosts} ·
│                              октябрьские срезы рынков/GSC (2026-10-12…10-19)
└── playbooks/                ← objections-handling · outreach-contacts
```

## Конвенции

1. **Канон-ресёрчи — приватная вики uwuwu:** `bot/Маркетинг/YYYY-MM-DD-тема.md` (замеры, срезы, выводы). Исторические срезы 09–10.2026 остаются в `research/`, не тиражируются.
2. **Устаревшее и исполненное — удаляется** (история в git). Уникальные уроки перед удалением сжимаются в живой док-преемник.
3. **Черновики запусков в репе не хранятся** — генерируются при подготовке события.
4. **Factcheck:** `*.factcheck.json` рядом со своим документом.
5. **Пути в текстах:** repo-root-relative — для grep-находимости агентами.
6. **Ключи/креды в репо не хранить** (ключ Bing Webmaster API — в uwuwu-вики).
7. **Сырые выгрузки источников (csv/json-дампы) в git не носятся** — остаются в локальном workspace `marketing/` (перезапрашиваются у источника). Историческое исключение: `research/2026-10-17-asc-ru-ongoing-raw.json` — кандидат на снос с гейтом #1901.

## Известные дыры

- `playbooks/outreach-tracker.md` — упомянут как TODO, не создан (после HUMAN GATE)
- `koharu.md` — precedent-файл потерян ещё до чистки (упоминания помечены)
- Не измерены: Google Keyword Planner-абсолюты, Naver (нужны аккаунты) — см. keyword-research §15
