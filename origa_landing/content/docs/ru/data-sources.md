---
title: "Источники данных Origa"
slug: /docs/data-sources
locale: ru
meta_title: "Источники данных Origa — словари, кандзи, модели"
meta_description: "Какие открытые данные и модели лежат в основе Origa: словарь JMdict, анимации KanjiVG, OCR NDLOCR-Lite, Whisper, SudachiDict и наборы слов Irodori, с указанием лицензий."
target_keywords: ["jmdict лицензия", "kanjivg лицензия", "ndlocr lite", "whisper mit японский", "sudachidict apache"]
lastmod: 2026-08-21
status: ready
---

<!-- markdownlint-disable-file MD025 — frontmatter `title` is metadata, not a rendered H1; the body has a single H1 by design. -->

# Источники данных

Origa строится на открытых данных и моделях. Ниже — что именно используется внутри приложения и на каких условиях распространяются производные материалы.

## Словарь и чтения

Словарные статьи, переводы и фуригана — [JMdict / EDRDG](https://www.edrdg.org/jmdict/edrdg_license.html) под лицензией CC BY-SA 4.0. Проект словаря ведёт Electronic Dictionary Research and Development Group.

## Счётные суффиксы

Датасет счётных суффиксов (чтения, связки с числами, уровни JLPT) ведётся файлом данных и доставляется с ассетами приложения через CDN проекта; сверяется с открытыми справочными данными [josuushi](https://github.com/naclsn/josuushi) и публичными списками счётчиков Tofugu и Wikipedia. Глоссы поддерживаются на английском, русском, корейском и вьетнамском.

## Анимации кандзи

Порядок чертей, анимации и разбор кандзи на составные части (штриховые плитки) — [KanjiVG](https://kanjivg.tagaini.es/) под лицензией CC BY-SA 3.0.

## Токенизация

Разбор текста на слова — [SudachiDict](https://github.com/WorksApplications/SudachiDict) под лицензией Apache-2.0.

## OCR

Распознавание текста на изображениях — NDLOCR-Lite от Национальной парламентской библиотеки Японии под лицензией CC BY 4.0.

## Распознавание речи

Расшифровка аудио — [Whisper](https://github.com/openai/whisper) под лицензией MIT.

## Аудио фраз

Записи фраз для тренировки listening — корпусы носителей языка, включая материалы NHK.

## Наборы слов

Готовые наборы слов для импорта — [Irodori](https://www.irodori.jpf.go.jp/) от Japan Foundation.

## Примеры предложений

Учебные примеры-предложения для популярных слов — [Tanaka Corpus / WWWJDIC](https://www.edrdg.org/wiki/Tanaka_Corpus.html) и [Tatoeba](https://tatoeba.org) под лицензией CC BY 2.0 FR. Переводы на русский, корейский и вьетнамский сгенерированы моделью и проходят контент-пайплайн проверки.

## Шрифты

- Cormorant Garamond — SIL Open Font License
- IBM Plex Mono — SIL Open Font License
- Noto Sans — SIL Open Font License
- Noto Sans KR — SIL Open Font License
- Noto Sans JP — SIL Open Font License
