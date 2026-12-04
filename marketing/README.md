# Маркетинг Origa

Один always-on агент продвижения: бот `@origa_marketing_main_bot` в личке владельца (uwuwu-платформа, док вики `bot/Маркетинг/README`).

## Устройство

- **Деф агента** — `agents/marketing.md` (личка, uwuwu-платформа); деф эпохи хаба `.opencode/agents/marketing.md` — локальный легаси, в git не носится
- **Хаб (легаси)** — `.opencode/hub/daemon.ts`: gateway-бот для группы; systemd `origa-hub.service` выведен (disabled, inactive). Код, тесты и конфиг токенов `.opencode/hub.json` (gitignored) — история ADR-069. `tools/tg-photo` — инструмент той же эпохи («отправить фото в группу», читает `hub.json`/`hub/state.json`): живой бот отвечает в личке, скрипт не используется
- **Локальные ассеты** — в git не носятся, лежат на машине workspace: PNG-ассеты `cards/`/`templates/` (по слову владельца), шрифты и медиа `changelog-video` (шрифты — лицензия раздачи не подтверждена; медиа добираются из upstream-репы), срезы `research/`. Шаблоны `templates/ph-s*.html` ссылаются на PNG абсолютными `file:///home/yurvon/…` путями — из клона не рендерятся, только на машине workspace
- Территории контента: `ru/`, `en/`, `ko/`, `vi/`; канон-ресёрчи — в приватной вики uwuwu `bot/Маркетинг/` (карта носителя — деф агента), исторические срезы 09–10.2026 — `research/` (gitignored, read-only архив)

Носитель: монорепа `origa`, каталог `marketing/` (с 2026-12; отдельное репо origa-marketing ликвидируется — uwuwu#1897). Секреты (`keys/`, `.env`), сырые выгрузки, инструкционные файлы эпохи хаба — локальные, gitignored.

## Канон (read-only для агента)

- `~/origa/README.md` / `README.ru.md` — факты о продукте
- `~/origa/docs/marketing/product-positioning.md` — позиционирование
- `~/origa/CHANGELOG.md` — новости
- `~/origa/origa_landing/content/blog/` — SEO-статьи лендинга, 5 локалей

Наружу публикует только человек.
