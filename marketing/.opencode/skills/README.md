# Скиллы маркетинг-workspace (origa)

Скиллы вендорены в workspace `marketing/` (агент — origa-marketing-bot,
автозагрузка из `.opencode/skills/`). Происхождение и лицензии — `NOTICE.md`
и `LICENSE` внутри каждого скилла:

- `motion-doctrine`, `cut-the-curve`, `captions-overlay`, `seam-craft`,
  `oversized-cursor` — вендорены дословно (без правок) из
  [heygen-com/hyperframes](https://github.com/heygen-com/hyperframes),
  путь upstream `.agents/skills/<имя>`, Apache-2.0 (копия лицензии — в
  каждом каталоге).
- `changelog-video` — из того же upstream-источника, Apache-2.0, с правками:
  описание скилла сокращено до триггера, в bootstrap добавлена пометка о
  локальных ассетах, в build-spec — пометка о шрифтах (перечень —
  `NOTICE.md`). Ассеты (`assets/fonts/`, `assets/bgm.mp3`,
  `assets/bg-pattern.mp4`) в git не носятся: шрифты остаются на машине
  workspace (лицензия раздачи не подтверждена), медиа-файлы добираются из
  upstream-репы — на машине лежат LFS-поинтеры, а не байты.
- `motion-design` — вендорен дословно из
  [LottieFiles/motion-design-skill](https://github.com/LottieFiles/motion-design-skill),
  путь upstream `skills/motion-design`, MIT © 2025 LottieFiles; снапшот
  v1.0.0 (фронтматтер), отстающий от текущего upstream HEAD.

README upstream-репы (инструкции Codex CLI для монорепы hyperframes)
не переносился — он относился к другой репе и здесь вводил бы в заблуждение.
